use crate::{
    http::{Failure, Provider, Response},
    pages::asset,
};
use catalog::{Registration, Version, build::Part};
use std::{io::Write, sync::atomic::AtomicBool};
pub async fn ordered(
    provider: &impl Provider,
    registration: &Registration,
    version: Version,
    parts: &[Part],
    cancel: &AtomicBool,
    output: &mut (dyn Write + Send),
) -> Result<Vec<Response>, Failure> {
    let mut receipts = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        if p.index as usize != i {
            return Err(Failure::Denied);
        }
        let url = asset(registration, version, &p.asset_name)?;
        let response = provider.transfer(url, p.bytes, cancel, output).await?;
        if response.bytes != p.bytes {
            return Err(Failure::Interrupted);
        }
        receipts.push(response);
    }
    Ok(receipts)
}

#[cfg(feature = "fixtures")]
pub mod fixtures {
    use super::*;
    use reqwest::{Client, Url};
    use std::{sync::atomic::Ordering, time::Duration};
    pub struct Loopback;
    impl Provider for Loopback {
        async fn transfer(
            &self,
            url: Url,
            limit: u64,
            cancel: &AtomicBool,
            sink: &mut (dyn Write + Send),
        ) -> Result<Response, Failure> {
            let name = url
                .path_segments()
                .and_then(|mut parts| parts.next_back())
                .ok_or(Failure::Denied)?;
            if !catalog::build::safe_name(name) || !name.is_ascii() {
                return Err(Failure::Denied);
            }
            let mut r = Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(5))
                .build()
                .map_err(|_| Failure::Offline)?
                .get(format!("{}/{name}", crate::LOOPBACK))
                .send()
                .await
                .map_err(|_| Failure::Offline)?;
            if matches!(r.status().as_u16(), 429 | 403) {
                return Err(Failure::Throttled(
                    r.headers()
                        .get("Retry-After")
                        .and_then(|h| h.to_str().ok()?.parse().ok())
                        .unwrap_or(60),
                ));
            }
            if r.status() != 200 {
                return Err(Failure::Offline);
            }
            let mut bytes = 0;
            while let Some(chunk) = r.chunk().await.map_err(|_| Failure::Interrupted)? {
                if cancel.load(Ordering::Relaxed) {
                    return Err(Failure::Interrupted);
                }
                bytes += chunk.len() as u64;
                if bytes > limit {
                    return Err(Failure::TooLarge);
                }
                sink.write_all(&chunk).map_err(|_| Failure::Storage)?;
            }
            Ok(Response {
                bytes,
                status: 200,
                etag: None,
            })
        }
    }
    pub async fn root(etag: Option<&str>) -> Result<crate::pages::Fetch, Failure> {
        use crate::pages::Fetch;
        let mut req = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(5))
            .build()
            .map_err(|_| Failure::Offline)?
            .get(format!("{}/catalog-v1.json", crate::LOOPBACK));
        if let Some(tag) = etag {
            req = req.header("If-None-Match", tag);
        }
        let mut res = req.send().await.map_err(|_| Failure::Offline)?;
        match res.status().as_u16() {
            304 if etag.is_some() => return Ok(Fetch::Repeat),
            429 | 403 => {
                return Err(Failure::Throttled(
                    res.headers()
                        .get("Retry-After")
                        .and_then(|h| h.to_str().ok()?.parse().ok())
                        .unwrap_or(60),
                ));
            }
            200 => (),
            _ => return Err(Failure::Offline),
        }
        let tag = res
            .headers()
            .get("ETag")
            .and_then(|h| h.to_str().ok())
            .filter(|s| crate::resume::strong(s))
            .map(str::to_owned);
        let mut bytes = Vec::new();
        while let Some(chunk) = res.chunk().await.map_err(|_| Failure::Interrupted)? {
            if bytes.len() + chunk.len() > 23 << 20 {
                return Err(Failure::TooLarge);
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(Fetch::Fresh(bytes, tag))
    }
}

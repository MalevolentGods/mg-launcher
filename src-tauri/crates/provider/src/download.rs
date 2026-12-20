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
                .get(format!("http://127.0.0.1:1432/{name}"))
                .send()
                .await
                .map_err(|_| Failure::Offline)?;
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
    pub async fn root() -> Result<Vec<u8>, Failure> {
        let mut bytes = Vec::new();
        Loopback
            .transfer(
                Url::parse("http://127.0.0.1:1432/catalog-v1.json").unwrap(),
                23 << 20,
                &AtomicBool::new(false),
                &mut bytes,
            )
            .await?;
        Ok(bytes)
    }
}

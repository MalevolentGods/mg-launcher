use super::http::{Failure, Http, Provider};
use catalog::{HistoryRef, Registration, Version, envelope, product::Media};
use reqwest::{Url, header};
use std::{
    collections::VecDeque,
    sync::atomic::{AtomicBool, Ordering},
};
pub struct Pages {
    pub base: Url,
    pub http: Http,
}
pub enum Fetch {
    Repeat,
    Fresh(Vec<u8>, Option<String>),
}
impl Pages {
    pub fn new(base: Url) -> Result<Self, Failure> {
        if base.scheme() != "https"
            || !base.path().ends_with('/')
            || base.query().is_some()
            || base.fragment().is_some()
        {
            return Err(Failure::Denied);
        }
        let http = Http::new(base.host_str().ok_or(Failure::Denied)?)?;
        Ok(Self { base, http })
    }
    pub async fn root(
        &self,
        verified_etag: Option<&str>,
        cancel: &AtomicBool,
    ) -> Result<Fetch, Failure> {
        let mut r = self
            .http
            .conditional(
                self.base
                    .join("catalog-v1.json")
                    .map_err(|_| Failure::Denied)?,
                verified_etag,
                cancel,
            )
            .await?;
        match r.status().as_u16() {
            304 if verified_etag.is_some() => return Ok(Fetch::Repeat),
            200 => (),
            429 | 403 => return Err(Failure::Throttled(60)),
            _ => return Err(Failure::Offline),
        }
        let etag = r
            .headers()
            .get(header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let mut bytes = Vec::new();
        while let Some(chunk) = r.chunk().await.map_err(|_| Failure::Interrupted)? {
            if cancel.load(Ordering::Relaxed) {
                return Err(Failure::Interrupted);
            }
            if bytes.len() + chunk.len() > envelope::ROOT.div_ceil(3) * 4 + 4096 {
                return Err(Failure::TooLarge);
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(Fetch::Fresh(bytes, etag))
    }
    pub async fn history(
        &self,
        page: &HistoryRef,
        cancel: &AtomicBool,
    ) -> Result<Vec<u8>, Failure> {
        if page.sha256.len() != 64
            || !page.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            || page.bytes > envelope::PAGE as u64
        {
            return Err(Failure::Denied);
        }
        let url = self
            .base
            .join(&format!("history/{}.json", page.sha256))
            .map_err(|_| Failure::Denied)?;
        let mut bytes = Vec::new();
        self.http
            .transfer(url, page.bytes, cancel, &mut bytes)
            .await?;
        if bytes.len() as u64 != page.bytes || catalog::sha(&bytes) != page.sha256 {
            return Err(Failure::Denied);
        }
        Ok(bytes)
    }
}
pub fn asset(r: &Registration, v: Version, name: &str) -> Result<Url, Failure> {
    if !catalog::build::safe_name(name) {
        return Err(Failure::Denied);
    }
    let mut url = Url::parse("https://github.com").unwrap();
    url.path_segments_mut().unwrap().extend([
        &r.owner,
        &r.repo,
        "releases",
        "download",
        &format!("v{v}"),
        name,
    ]);
    Ok(url)
}
#[derive(Default)]
pub struct Artwork(VecDeque<(String, Vec<u8>)>);
impl Artwork {
    pub async fn fetch(
        &mut self,
        pages: &Pages,
        media: &Media,
        cancel: &AtomicBool,
    ) -> Result<&[u8], Failure> {
        media.validate().map_err(|_| Failure::Denied)?;
        if let Some(i) = self.0.iter().position(|(d, _)| d == &media.sha256) {
            return Ok(&self.0[i].1);
        }
        let mut data = vec![];
        pages
            .http
            .transfer(
                pages.base.join(&media.path).map_err(|_| Failure::Denied)?,
                media.bytes,
                cancel,
                &mut data,
            )
            .await?;
        if media.raster(&data).is_none() {
            return Err(Failure::Denied);
        }
        while self.0.iter().map(|(_, v)| v.len()).sum::<usize>() + data.len() > 32 << 20 {
            self.0.pop_front();
        }
        self.0.push_back((media.sha256.clone(), data));
        Ok(&self.0.back().unwrap().1)
    }
}

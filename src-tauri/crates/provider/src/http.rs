use reqwest::{Client, Url, header, redirect::Policy};
use std::{
    io::Write,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, SystemTime},
};

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Denied,
    Offline,
    Missing,
    Throttled(u64),
    Interrupted,
    TooLarge,
    Storage,
}
pub struct Response {
    pub bytes: u64,
    pub status: u16,
    pub etag: Option<String>,
}
pub trait Provider {
    fn transfer(
        &self,
        url: Url,
        limit: u64,
        cancel: &AtomicBool,
        sink: &mut (dyn Write + Send),
    ) -> impl Future<Output = Result<Response, Failure>> + Send;
}
pub fn approved(url: &Url, pages: &str) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.host_str().is_some_and(|h| {
            h == pages
                || matches!(
                    h,
                    "github.com"
                        | "release-assets.githubusercontent.com"
                        | "objects.githubusercontent.com"
                        | "github-releases.githubusercontent.com"
                )
        })
}
pub struct Http {
    pub(crate) client: Client,
    pub(crate) pages: String,
}
impl Http {
    pub fn new(pages: &str) -> Result<Self, Failure> {
        let host = pages.to_owned();
        let client = Client::builder()
            .https_only(true)
            .no_proxy()
            .referer(false)
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(30))
            .redirect(Policy::custom(move |a| {
                if a.previous().len() >= 5
                    || !approved(a.url(), &host)
                    || a.previous().first().is_some_and(|first| {
                        (first.host_str() == Some(&host)) != (a.url().host_str() == Some(&host))
                    })
                {
                    a.stop()
                } else {
                    a.follow()
                }
            }))
            .build()
            .map_err(|_| Failure::Offline)?;
        Ok(Self {
            client,
            pages: pages.into(),
        })
    }
    pub async fn get(&self, url: Url, cancel: &AtomicBool) -> Result<reqwest::Response, Failure> {
        if !approved(&url, &self.pages) {
            return Err(Failure::Denied);
        }
        for attempt in 0..3 {
            if cancel.load(Ordering::Relaxed) {
                return Err(Failure::Interrupted);
            }
            if let Ok(response) = self.client.get(url.clone()).send().await {
                match response.status().as_u16() {
                    200 | 206 | 304 => return Ok(response),
                    404 | 410 => return Err(Failure::Missing),
                    429 | 403 => {
                        let h = response.headers();
                        let now = SystemTime::now();
                        let delay = h
                            .get(header::RETRY_AFTER)
                            .and_then(|v| v.to_str().ok())
                            .and_then(|v| {
                                v.parse::<u64>().ok().or_else(|| {
                                    httpdate::parse_http_date(v)
                                        .ok()?
                                        .duration_since(now)
                                        .ok()
                                        .map(|d| d.as_secs() + 1)
                                })
                            })
                            .or_else(|| {
                                Some(
                                    h.get("x-ratelimit-reset")?
                                        .to_str()
                                        .ok()?
                                        .parse::<u64>()
                                        .ok()?
                                        .saturating_sub(
                                            now.duration_since(SystemTime::UNIX_EPOCH)
                                                .ok()?
                                                .as_secs(),
                                        ),
                                )
                            });
                        return Err(Failure::Throttled(delay.unwrap_or(60).max(1)));
                    }
                    500..=599 => {}
                    _ => return Err(Failure::Denied),
                }
            }
            if attempt < 2 {
                tokio::time::sleep(Duration::from_millis(250 << attempt)).await
            }
        }
        Err(Failure::Offline)
    }
}
impl Provider for Http {
    async fn transfer(
        &self,
        url: Url,
        limit: u64,
        cancel: &AtomicBool,
        sink: &mut (dyn Write + Send),
    ) -> Result<Response, Failure> {
        let mut r = self.get(url, cancel).await?;
        if r.status() != 200 {
            return Err(Failure::Denied);
        }
        if r.content_length().is_some_and(|n| n > limit) {
            return Err(Failure::TooLarge);
        }
        let etag = r
            .headers()
            .get(header::ETAG)
            .and_then(|t| t.to_str().ok())
            .map(str::to_owned);
        let mut bytes = 0u64;
        while let Some(chunk) = r.chunk().await.map_err(|_| Failure::Offline)? {
            if cancel.load(Ordering::Relaxed) {
                return Err(Failure::Interrupted);
            }
            bytes = bytes
                .checked_add(chunk.len() as u64)
                .filter(|n| *n <= limit)
                .ok_or(Failure::TooLarge)?;
            sink.write_all(&chunk).map_err(|_| Failure::Storage)?;
        }
        Ok(Response {
            bytes,
            status: 200,
            etag,
        })
    }
}
impl Http {
    pub async fn conditional(
        &self,
        url: Url,
        validator: Option<&str>,
        cancel: &AtomicBool,
    ) -> Result<reqwest::Response, Failure> {
        if !approved(&url, &self.pages) || url.host_str() != Some(self.pages.as_str()) {
            return Err(Failure::Denied);
        }
        let Some(etag) = validator else {
            return self.get(url, cancel).await;
        };
        if cancel.load(Ordering::Relaxed) {
            return Err(Failure::Interrupted);
        }
        self.client
            .get(url)
            .header(header::IF_NONE_MATCH, etag)
            .send()
            .await
            .map_err(|_| Failure::Offline)
    }
}

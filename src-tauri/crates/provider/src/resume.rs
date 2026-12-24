//! Resume transport validates response framing. The manager still authenticates the full result.
use crate::http::Failure;
use reqwest::{Client, Response, Url, header};
pub fn strong(value: &str) -> bool {
    value.len() >= 2
        && value.starts_with('"')
        && value.ends_with('"')
        && value[1..value.len() - 1]
            .bytes()
            .all(|b| b == 33 || (35..127).contains(&b))
}
#[derive(PartialEq, Debug)]
pub enum Mode {
    Append,
    Replace,
    Restart,
}
fn mode(
    status: u16,
    prior: Option<&str>,
    etag: Option<&str>,
    range: Option<&str>,
    offset: u64,
    total: u64,
) -> Result<Mode, Failure> {
    match status {
        200 => Ok(Mode::Replace),
        206 if offset > 0
            && offset < total
            && prior.is_some_and(strong)
            && prior == etag
            && range == Some(&format!("bytes {offset}-{}/{total}", total - 1)) =>
        {
            Ok(Mode::Append)
        }
        416 | 206 if offset > 0 => Ok(Mode::Restart),
        _ => Err(Failure::Denied),
    }
}
pub struct Stream {
    response: Response,
    pub offset: u64,
    pub etag: Option<String>,
}
impl Stream {
    pub async fn next(&mut self) -> Result<Option<Vec<u8>>, Failure> {
        self.response
            .chunk()
            .await
            .map(|c| c.map(|v| v.to_vec()))
            .map_err(|_| Failure::Interrupted)
    }
}
async fn open(
    client: &Client,
    url: Url,
    part: &catalog::build::Part,
    offset: u64,
    prior: Option<&str>,
) -> Result<Stream, Failure> {
    let mut start = if prior.is_some_and(strong) && offset < part.bytes {
        offset
    } else {
        0
    };
    let mut refreshed = false;
    // At most one refresh of an expired redirect and one clean range restart.
    for _ in 0..3 {
        let mut request = client
            .get(url.clone())
            .header(header::ACCEPT_ENCODING, "identity");
        if start != 0 {
            request = request
                .header(header::RANGE, format!("bytes={start}-"))
                .header(header::IF_RANGE, prior.ok_or(Failure::Denied)?);
        }
        let response = request.send().await.map_err(|_| Failure::Offline)?;
        let field = |key| response.headers().get(key).and_then(|h| h.to_str().ok());
        let status = response.status().as_u16();
        if !refreshed
            && response.url() != &url
            && matches!(status, 401 | 403 | 404 | 410)
            && field(header::RETRY_AFTER).is_none()
            && !response.headers().contains_key("x-ratelimit-reset")
        {
            // Rebuild the original stable GET. Never store or replay the signed redirect.
            refreshed = true;
            continue;
        }
        if matches!(status, 403 | 429) {
            return Err(Failure::Throttled(crate::http::retry_delay(
                response.headers(),
            )));
        }
        if matches!(status, 404 | 410) {
            return Err(Failure::Missing);
        }
        if status >= 500 {
            return Err(Failure::Offline);
        }
        let etag = field(header::ETAG).filter(|v| strong(v)).map(str::to_owned);
        match mode(
            response.status().as_u16(),
            prior,
            etag.as_deref(),
            field(header::CONTENT_RANGE),
            start,
            part.bytes,
        )? {
            Mode::Restart => {
                start = 0;
                continue;
            }
            Mode::Replace => start = 0,
            Mode::Append => {}
        }
        if response.content_length() != Some(part.bytes - start)
            || field(header::CONTENT_ENCODING).is_some_and(|v| v != "identity")
        {
            return Err(Failure::Denied);
        }
        return Ok(Stream {
            response,
            offset: start,
            etag,
        });
    }
    Err(Failure::Denied)
}
impl crate::http::Http {
    pub async fn release_part(
        &self,
        repo: &str,
        tag: &str,
        part: &catalog::build::Part,
        offset: u64,
        etag: Option<&str>,
    ) -> Result<Stream, Failure> {
        if repo.split('/').count() != 2
            || !catalog::build::relative(repo)
            || !catalog::build::safe_name(tag)
            || !catalog::build::safe_name(&part.asset_name)
        {
            return Err(Failure::Denied);
        }
        let mut url = Url::parse("https://github.com").map_err(|_| Failure::Denied)?;
        url.path_segments_mut()
            .map_err(|_| Failure::Denied)?
            .extend(repo.split('/'))
            .extend(["releases", "download", tag, &part.asset_name]);
        open(&self.client, url, part, offset, etag).await
    }
    pub async fn resume(
        &self,
        registration: &catalog::Registration,
        version: catalog::Version,
        part: &catalog::build::Part,
        offset: u64,
        etag: Option<&str>,
    ) -> Result<Stream, Failure> {
        let url = crate::pages::asset(registration, version, &part.asset_name)?;
        open(&self.client, url, part, offset, etag).await
    }
}
#[cfg(feature = "fixtures")]
pub async fn isolated(
    part: &catalog::build::Part,
    offset: u64,
    etag: Option<&str>,
) -> Result<Stream, Failure> {
    if !catalog::build::safe_name(&part.asset_name)
        || !part
            .asset_name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-._".contains(&c))
    {
        return Err(Failure::Denied);
    }
    let client = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(std::time::Duration::from_secs(5))
        .read_timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|_| Failure::Offline)?;
    open(
        &client,
        format!("{}/{}", crate::LOOPBACK, part.asset_name)
            .parse()
            .map_err(|_| Failure::Denied)?,
        part,
        offset,
        etag,
    )
    .await
}
#[test]
fn requires_exact_range_and_strong_identity() {
    use Mode::*;
    let tag = Some("\"abc\"");
    let range = Some("bytes 3-9/10");
    assert_eq!(mode(206, tag, tag, range, 3, 10), Ok(Append));
    assert_eq!(mode(200, tag, None, None, 3, 10), Ok(Replace));
    assert_eq!(mode(416, tag, None, None, 3, 10), Ok(Restart));
    for bad in [None, Some("W/\"abc\""), Some("\"changed\"")] {
        assert_eq!(mode(206, tag, bad, range, 3, 10), Ok(Restart))
    }
    assert_eq!(mode(206, tag, tag, range, 4, 10), Ok(Restart));
    assert_eq!(mode(206, tag, tag, range, 3, 11), Ok(Restart));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };
    #[tokio::test]
    async fn expired_redirect_restarts_at_original_anonymous_asset() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = Url::parse(&format!("http://{}/original", server.local_addr().unwrap())).unwrap();
        let worker = std::thread::spawn(move || {
            for (path, response) in [
                (
                    "/original",
                    "302 Found\r\nLocation: /expired\r\nContent-Length: 0",
                ),
                ("/expired", "403 Forbidden\r\nContent-Length: 0"),
                (
                    "/original",
                    "302 Found\r\nLocation: /fresh\r\nContent-Length: 0",
                ),
                (
                    "/fresh",
                    "206 Partial Content\r\nContent-Length: 3\r\nETag: \"tag\"\r\nContent-Range: bytes 3-5/6",
                ),
                ("/original", "404 Not Found\r\nContent-Length: 0"),
                (
                    "/original",
                    "429 Too Many Requests\r\nRetry-After: 17\r\nContent-Length: 0",
                ),
            ] {
                let (mut stream, _) = server.accept().unwrap();
                let headers = BufReader::new(&stream)
                    .lines()
                    .map(|l| l.unwrap())
                    .take_while(|line| !line.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n")
                    .to_ascii_lowercase();
                assert!(headers.starts_with(&format!("get {path} ")));
                assert!(
                    headers.contains("range: bytes=3-") && headers.contains("if-range: \"tag\"")
                );
                assert!(!headers.contains("authorization:") && !headers.contains("cookie:"));
                let body = if path == "/fresh" { "xyz" } else { "" };
                write!(
                    stream,
                    "HTTP/1.1 {response}\r\nConnection: close\r\n\r\n{body}"
                )
                .unwrap();
            }
        });
        let client = Client::builder()
            .no_proxy()
            .referer(false)
            .timeout(std::time::Duration::from_secs(3))
            .build()
            .unwrap();
        let part = catalog::build::Part {
            asset_name: "sample".into(),
            index: 0,
            bytes: 6,
            sha256: catalog::sha(b"abcxyz"),
        };
        let mut stream = open(&client, url.clone(), &part, 3, Some("\"tag\""))
            .await
            .unwrap();
        assert_eq!(stream.offset, 3);
        assert_eq!(stream.next().await.unwrap().unwrap(), b"xyz");
        for failure in [Failure::Missing, Failure::Throttled(17)] {
            let result = open(&client, url.clone(), &part, 3, Some("\"tag\"")).await;
            assert_eq!(result.err(), Some(failure));
        }
        worker.join().unwrap();
    }
}

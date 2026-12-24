use super::*;
pub(super) const GAME: &str = "dans-grove";
const DOWN: &str = "MG Connect is unavailable. You can still play locally.";
const CANCELLED: &str = "Online request cancelled.";

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    Connect {
        operation: Operation,
        ticket: String,
        #[serde(default)]
        email: String,
        #[serde(default)]
        password: String,
        #[serde(default)]
        code: String,
    },
}
#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Operation {
    Host,
    Join,
    Login,
    Register,
    Reset,
    Logout,
    Cancel,
}

#[derive(Default)]
pub(super) struct State {
    url: Option<String>,
    session: Option<String>,
    pending: Option<String>,
}
impl State {
    pub(super) fn bind(&mut self, url: Option<String>) {
        if self.url != url {
            *self = Self {
                url,
                ..Default::default()
            };
        }
    }
    fn cancel(&mut self, ticket: &str) {
        if self.pending.as_deref() == Some(ticket) {
            self.pending = None;
        }
    }
}
pub(super) fn eligible(tag: Option<&str>) -> bool {
    tag.and_then(|t| Version::parse(t.trim_start_matches('v')).ok())
        .is_some_and(|v| v >= Version::parse("0.6.0-alpha.3").unwrap())
}
fn origin(field: &Value) -> Option<String> {
    let s = field.as_str()?;
    let h = s.strip_prefix("wss://")?;
    let u = reqwest::Url::parse(s).ok()?;
    if u.domain() != Some(h)
        || h.len() > 253
        || !h.contains('.')
        || h.split('.').any(|x| {
            x.is_empty()
                || x.len() > 63
                || x.starts_with('-')
                || x.ends_with('-')
                || !x.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return None;
    }
    Some(s.to_owned())
}
pub(super) fn endpoint(c: &Catalog) -> Option<String> {
    origin(&c.game(GAME).ok()?.connect)
}
fn token(v: &Value) -> Result<String> {
    Ok(v.as_str()
        .filter(|s| {
            s.len() == 64
                && s.bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        })
        .ok_or(DOWN)?
        .to_owned())
}
async fn post(url: &str, body: Value) -> Result<Value> {
    let response = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(10))
        .build()?
        .post(format!("https://{}/account", &url[6..]))
        .header("content-type", "application/json")
        .body(body.to_string())
        .send()
        .await?;
    decode(response).await
}
async fn decode(mut response: reqwest::Response) -> Result<Value> {
    if !response.status().is_success()
        || !response
            .headers()
            .get("content-type")
            .and_then(|h| h.to_str().ok())
            .is_some_and(|v| v.split(';').next() == Some("application/json"))
    {
        return Err(DOWN.into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if bytes.len() + chunk.len() > 4096 {
            return Err(DOWN.into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(serde_json::from_slice(&bytes)?)
}
impl Library {
    pub(super) async fn connect(&self, action: Action) -> Result<Value> {
        use Operation::*;
        let Action::Connect {
            operation,
            ticket,
            email,
            password,
            code,
        } = action;
        if ticket.is_empty() || ticket.len() > 64 {
            return Err(CANCELLED.into());
        }
        if operation == Cancel {
            self.online.lock().unwrap().cancel(&ticket);
            return Ok(json!({}));
        }
        if operation == Logout {
            let old = std::mem::take(&mut *self.online.lock().unwrap());
            if let (Some(url), Some(session)) = (old.url, old.session) {
                tokio::spawn(async move {
                    let _ = post(&url, json!({"action":"logout","session":session})).await;
                });
            }
            return Ok(json!({}));
        }
        let (url, session, tag) = {
            // Register the ticket before the first await so cancellation cannot
            // be lost while an unrelated job holds the catalog database.
            let db = self.db.try_lock().map_err(|_| DOWN)?;
            let (_, catalog) = Self::cached(&db)?;
            let mut state = self.online.lock().unwrap();
            state.bind(endpoint(&catalog));
            let url = state.url.clone().ok_or(DOWN)?;
            let tag = current(&db, GAME)?;
            if !eligible(tag.as_deref()) {
                return Err("Install a compatible version of Dan’s Grove.".into());
            }
            if operation == Host && state.session.is_none() {
                return Ok(json!({"status":"login"}));
            }
            state.pending = Some(ticket.clone());
            (url, state.session.clone(), tag)
        };
        let body = match operation {
            Join => None,
            Host => Some(json!({"action":"grant","game":GAME,"session":session})),
            Register | Reset | Login => Some(
                json!({"action":if operation==Login{"login"}else if operation==Reset{"reset"}else{"register"},"email":email,"password":password,"code":code}),
            ),
            _ => unreachable!(),
        };
        let reply = if let Some(body) = body {
            post(&url, body).await.map_err(|_| DOWN)?
        } else {
            Value::Null
        };
        let _guard = self
            .barrier
            .try_read()
            .map_err(|_| "Launcher activation in progress")?;
        let db = self.db.lock().await;
        let (_, catalog) = Self::cached(&db)?;
        let mut state = self.online.lock().unwrap();
        state.bind(endpoint(&catalog));
        if state.pending.as_ref() != Some(&ticket)
            || state.session != session
            || state.url.as_ref() != Some(&url)
            || current(&db, GAME)? != tag
        {
            return Err(CANCELLED.into());
        }
        state.pending = None;
        if let Some(err) = reply.get("error") {
            if operation == Host && err == "Sign in again." {
                state.session = None;
                return Ok(json!({"status":"expired"}));
            }
            if err == "Check your email, password or verification code." {
                return Err("Check your email, password or verification code.".into());
            }
            return Err(DOWN.into());
        }
        if !matches!(operation, Host | Join) {
            if operation != Login && code.is_empty() && reply["sent"] == true {
                return Ok(json!({"status":"sent"}));
            }
            state.session = Some(token(&reply["session"])?);
            return Ok(json!({"status":"ready"}));
        }
        let grant = if operation == Host {
            Some(token(&reply["token"])?)
        } else {
            None
        };
        if db.prepare("SELECT 1 FROM mg_operations o LEFT JOIN mg_jobs j ON j.operation=o.id WHERE product=? AND phase='prepared' AND (state='replacing' OR j.operation IS NULL)")?.exists([format!("games:{GAME}")])?{
            return Err("Game replacement pending. Reopen the launcher to recover.".into())
        }
        let b = installed(&db, GAME)?.ok_or("Install the game first")?;
        let bundle = self.check(&b)?;
        let mut child = platform::launch::launch_connected(
            &bundle,
            b.entry.as_deref().ok_or("Missing executable")?,
            Some((&url, grant.as_deref())),
        )?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(json!({"status":"started"}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn service_failures_never_supply_grants() {
        use std::io::{Read, Write};
        for (status, payload) in [
            (503, "{}".to_owned()),
            (200, "{".to_owned()),
            (200, " ".repeat(4097) + "{}"),
            (200, "{}".to_owned()),
        ] {
            let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = socket.local_addr().unwrap();
            let fixture = std::thread::spawn(move || {
                let (mut stream, _) = socket.accept().unwrap();
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
                    payload.len()
                );
            });
            let response = reqwest::Client::builder()
                .no_proxy()
                .build()
                .unwrap()
                .get(format!("http://{addr}"))
                .send()
                .await
                .unwrap();
            assert!(
                decode(response)
                    .await
                    .and_then(|v| token(&v["token"]))
                    .is_err()
            );
            fixture.join().unwrap();
        }
    }
    #[test]
    fn optional_metadata_and_tokens() {
        for field in [
            json!(false),
            json!({}),
            Value::Null,
            json!("ws://a.com"),
            json!("wss://u@a.com"),
            json!("wss://a.com/"),
            json!("wss://a.com:443"),
            json!("wss://127.0.0.1"),
        ] {
            assert!(origin(&field).is_none());
        }
        assert!(origin(&json!("wss://connect.example.org")).is_some());
        for v in [
            json!(false),
            json!(""),
            Value::Null,
            json!("a".repeat(65)),
            json!("a".repeat(63) + "\0"),
        ] {
            assert!(token(&v).is_err())
        }
        assert!(token(&json!("a".repeat(64))).is_ok());
        assert!(!eligible(Some("v0.6.0-alpha.2")));
        assert!(eligible(Some("v0.6.0-alpha.3")));
    }
    #[test]
    fn cancellation_and_origin_changes() {
        let mut s = State::default();
        s.bind(Some("wss://one.example".into()));
        s.session = Some("session".into());
        s.pending = Some("request".into());
        s.cancel("request");
        assert!(s.pending.is_none());
        s.bind(None);
        assert!(s.session.is_none());
    }
}

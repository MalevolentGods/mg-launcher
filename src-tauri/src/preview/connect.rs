use super::*;
const GAME: &str = "dans-grove";
const HEAVY: &str = "heavy-ordnance";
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
        #[serde(default)]
        remember: bool,
        #[serde(default)]
        game: Option<String>,
    },
}
#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Operation {
    Host,
    Friends,
    Join,
    Login,
    Register,
    Reset,
    Logout,
    Cancel,
    Status,
}

mod store;
const SHORT: i64 = 12 * 3600 * 1000;
const LONG: i64 = 30 * 24 * 3600 * 1000;
fn now_ms() -> i64 {
    (time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64
}

#[derive(Clone, Deserialize, serde::Serialize)]
struct Session {
    url: String,
    secret: String,
    email: String,
    until: i64,
    legacy: bool,
}

impl Session {
    fn login(url: &str, email: &str, reply: &Value, started: i64, remember: bool) -> Result<Self> {
        let secret = token(&reply["session"])?;
        // The original /account accepts extra request fields and returns
        // only {session}. Never infer support from a timeout or an error.
        let legacy = reply.get("expiresAt").is_none() && reply.get("remembered").is_none();
        let until = if legacy {
            started + SHORT
        } else {
            let durable = reply["remembered"].as_bool().ok_or(DOWN)?;
            let limit = if durable && remember { LONG } else { SHORT };
            reply["expiresAt"]
                .as_i64()
                .ok_or(DOWN)?
                .min(started + limit)
        };
        if until <= started {
            return Err(DOWN.into());
        }
        Ok(Self {
            url: url.to_owned(),
            email: email.trim().to_lowercase(),
            secret,
            until,
            legacy,
        })
    }
    fn verify(&mut self, reply: &Value) -> Result<()> {
        if reply.get("error").is_some()
            || reply["remembered"] != true
            || reply["email"].as_str() != Some(self.email.as_str())
        {
            return Err(DOWN.into());
        }
        self.until = self
            .until
            .min(reply["expiresAt"].as_i64().filter(|t| *t > 0).ok_or(DOWN)?);
        Ok(())
    }
}

#[derive(Default, PartialEq, Clone, Copy, serde::Serialize)]
#[serde(rename_all = "camelCase")]
enum Phase {
    #[default]
    SignedOut,
    Checking,
    SignedIn,
    Saved,
    Unavailable,
    Expired,
}
#[derive(Default)]
pub(super) struct State {
    url: Option<String>,
    session: Option<Session>,
    phase: Phase,
    warning: Option<&'static str>,
    account: Option<String>,
    pending: Option<String>,
}
impl State {
    pub(super) fn bind(&mut self, url: Option<String>, root: &Path) {
        if self.url != url {
            if self.url.is_some() {
                let _ = store::clear(root);
            }
            let phase = if url.is_some() && store::present(root) {
                Phase::Checking
            } else {
                Phase::SignedOut
            };
            *self = Self {
                url,
                phase,
                ..Default::default()
            };
        }
    }
    pub(super) fn view(&self) -> Value {
        let mut view = json!({"status":self.phase,"warning":self.warning});
        if self.url.is_none() {
            view["status"] = json!("unconfigured");
        }
        if let Some(s) = &self.session {
            view["expiresAt"] = json!(s.until);
            view["legacy"] = json!(s.legacy);
            if matches!(self.phase, Phase::SignedIn | Phase::Saved) {
                view["email"] = json!(s.email);
            }
        }
        view
    }
    fn forget(&mut self, root: &Path, phase: Phase) -> Option<Session> {
        let session = self.session.take();
        let warning = store::clear(root).err().map(
            |_| "Could not remove the saved session. Check library permissions and retry sign-out.",
        );
        *self = Self {
            phase,
            url: self.url.take(),
            warning,
            ..Default::default()
        };
        session
    }
    fn cancel(&mut self, ticket: &str) {
        if self.pending.as_deref() == Some(ticket) {
            self.pending = None;
        }
        if self.account.as_deref() == Some(ticket) {
            self.account = None;
        }
    }
    fn owns(&self, ticket: &str, url: &str) -> bool {
        self.account.as_deref() == Some(ticket) && self.url.as_deref() == Some(url)
    }
}
pub(super) fn eligible(game: &str, tag: Option<&str>) -> bool {
    let minimum = match game {
        GAME => "0.6.0-alpha.3",
        HEAVY => "0.3.0-beta.1",
        _ => return false,
    };
    tag.and_then(|t| Version::parse(t.trim_start_matches('v')).ok())
        .is_some_and(|v| v >= Version::parse(minimum).unwrap())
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
    [GAME, HEAVY]
        .iter()
        .find_map(|id| origin(&c.game(id).ok()?.connect))
}

// Credentials belong to one account service. A mismatched card must never
// redirect the existing session or receive its host grant.
pub(super) fn configured(game: &str, field: &Value, account: Option<&str>) -> bool {
    matches!(game, GAME | HEAVY) && account.is_some() && origin(field).as_deref() == account
}

fn game_endpoint(c: &Catalog, game: &str) -> Option<String> {
    let account = endpoint(c)?;
    configured(game, &c.game(game).ok()?.connect, Some(&account)).then_some(account)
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
    let target = format!("https://{}/account", &url[6..]);
    #[cfg(test)]
    let target = match url {
        "wss://original.invalid" | "wss://updated.invalid" => {
            let name = if url == "wss://original.invalid" {
                "MG_ORIGINAL_PORT"
            } else {
                "MG_UPDATED_PORT"
            };
            let port = std::env::var(name)?.parse::<u16>()?;
            format!("http://127.0.0.1:{port}/account")
        }
        _ => target,
    };
    let response = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(10))
        .build()?
        .post(target)
        .header("content-type", "application/json")
        .body(body.to_string())
        .send()
        .await?;
    decode(response).await
}
async fn decode(mut response: reqwest::Response) -> Result<Value> {
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Ok(json!({"error":{"code":"UNAUTHORIZED"}}));
    }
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
// A cancelled or superseded ticket cannot commit a launch. Keep the state lock
// only across the final check and spawn, never across file or process scans.
fn commit_launch<T>(
    online: &std::sync::Mutex<State>,
    ticket: &str,
    spawn: impl FnOnce() -> std::io::Result<T>,
) -> Result<T> {
    let mut state = online.lock().unwrap();
    if state.pending.as_deref() != Some(ticket) {
        return Err(CANCELLED.into());
    }
    state.pending = None;
    Ok(spawn()?)
}

fn session_rejected(err: &Value) -> bool {
    matches!(
        err["code"].as_str().or_else(|| err.as_str()),
        Some("SESSION_EXPIRED" | "UNAUTHORIZED" | "Sign in again.")
    )
}

impl Library {
    pub(super) async fn connect(self: &Arc<Self>, action: Action) -> Result<Value> {
        use Operation::*;
        let Action::Connect {
            operation,
            ticket,
            email,
            password,
            code,
            remember,
            game,
        } = action;
        if ticket.is_empty() || ticket.len() > 64 {
            return Err(CANCELLED.into());
        }
        if operation == Cancel {
            self.online.lock().unwrap().cancel(&ticket);
            return Ok(json!({}));
        }
        if operation == Logout {
            let old = self
                .online
                .lock()
                .unwrap()
                .forget(&self.root, Phase::SignedOut);
            if let Some(s) = old {
                tokio::spawn(async move {
                    let _ = post(&s.url, json!({"action":"logout","session":s.secret})).await;
                });
            }
            return Ok(json!({"status":"signedOut"}));
        }
        if operation == Friends {
            let op = game.ok_or(DOWN)?;
            if !matches!(
                op.as_str(),
                "list" | "add" | "accept" | "remove" | "rename" | "invite" | "dismiss"
            ) || code.len() > 18
            {
                return Err(DOWN.into());
            }
            let session = self.online.lock().unwrap().session.clone().ok_or(DOWN)?;
            let reply = post(
                &session.url,
                json!({"action":"friends","op":op,"target":code,"session":session.secret}),
            )
            .await
            .map_err(|_| DOWN)?;
            if self
                .online
                .lock()
                .unwrap()
                .session
                .as_ref()
                .map(|s| &s.secret)
                != Some(&session.secret)
                || !reply["friends"].is_array()
            {
                return Err(
                    "Friends unavailable. Check the friend ID and your hosting status.".into(),
                );
            }
            return Ok(reply);
        }
        if matches!(operation, Host | Join) {
            let game = game.ok_or(DOWN)?;
            if !matches!(game.as_str(), GAME | HEAVY) {
                return Err(DOWN.into());
            }
            if !code.is_empty()
                && (game != GAME
                    || operation != Join
                    || code.len() != 20
                    || !code.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                return Err("Invalid invitation".into());
            }
            return self.launch_online(operation, ticket, game, code).await;
        }
        let url = {
            let mut state = self.online.lock().unwrap();
            let url = state.url.clone().ok_or(DOWN)?;
            if operation != Status && !matches!(state.phase, Phase::SignedOut | Phase::Expired) {
                return Err(CANCELLED.into());
            }
            state.account = Some(ticket.clone());
            url
        };
        if operation == Status {
            return self.restore(&url, &ticket).await;
        }
        let started = now_ms();
        let body = json!({"action":match operation {Login=>"login",Register=>"register",Reset=>"reset",_=>unreachable!()},
            "email":email,"password":password,"code":code,"remember":remember});
        let reply = post(&url, body).await.map_err(|_| DOWN)?;
        if !self.online.lock().unwrap().owns(&ticket, &url) {
            return Err(CANCELLED.into());
        }
        if let Some(err) = reply.get("error") {
            if err == "Check your email, password or verification code."
                || (operation == Login && session_rejected(err))
            {
                return Err("Check your email, password or verification code.".into());
            }
            return Err(match err.as_str() {
                Some("Use 15 to 256 characters.") => {
                    "This server still requires passwords of 15 to 256 characters."
                }
                Some("Use 8 to 256 characters, including a number and a special character.") => {
                    "Use 8 to 256 characters, including a number and a special character."
                }
                Some("Wait a minute before requesting another code.") => {
                    "Wait a minute before requesting another code."
                }
                Some("Try again in ten minutes.") => "Try again in ten minutes.",
                _ => DOWN,
            }
            .into());
        }
        if operation != Login && code.is_empty() {
            if reply["sent"] != true {
                return Err(DOWN.into());
            }
            return Ok(json!({"status":"sent"}));
        }
        let session = Session::login(&url, &email, &reply, started, remember)?;
        let prepared = if remember && (session.legacy || reply["remembered"] == true) {
            let s = session.clone();
            tokio::task::spawn_blocking(move || store::Prepared::write(&s))
                .await?
                .ok()
        } else {
            None
        };
        let mut state = self.online.lock().unwrap();
        if !state.owns(&ticket, &url) {
            return Err(CANCELLED.into());
        }
        state.account = None;
        let _ = store::clear(&self.root);
        let saved = prepared.is_some_and(|p| p.publish(&self.root).is_ok());
        state.warning = (remember && !saved)
            .then_some("Signed in for this run only. Your session couldn’t be saved.");
        state.session = Some(session);
        state.phase = Phase::SignedIn;
        Ok(json!({"status":"ready"}))
    }

    async fn restore(self: &Arc<Self>, url: &str, ticket: &str) -> Result<Value> {
        let current = self.online.lock().unwrap().session.clone();
        let root = self.root.clone();
        let loaded = if let Some(session) = current {
            Ok(Some(session))
        } else {
            tokio::task::spawn_blocking(move || store::read(&root)).await?
        };
        let mut session = {
            let mut state = self.online.lock().unwrap();
            if !state.owns(ticket, url) {
                return Err(CANCELLED.into());
            }
            let s = match loaded {
                Err(_) => {
                    state.phase = Phase::Unavailable;
                    state.warning = Some(
                        "Couldn’t read your saved session. Unlock your credential store and retry.",
                    );
                    return Ok(json!({"status":"unavailable"}));
                }
                Ok(Some(s)) if s.url == url && token(&json!(s.secret)).is_ok() => s,
                _ => {
                    state.forget(&self.root, Phase::SignedOut);
                    return Ok(json!({"status":"signedOut"}));
                }
            };
            if s.until <= now_ms() {
                state.forget(&self.root, Phase::Expired);
                return Ok(json!({"status":"expired"}));
            }
            if s.legacy {
                // Older servers can only validate a session on a real Host request.
                state.phase = Phase::Saved;
                state.session = Some(s);
                state.account = None;
                state.warning = None;
                return Ok(json!({"status":"ready"}));
            }
            state.session = Some(s.clone());
            state.phase = Phase::Checking;
            state.warning = None;
            s
        };
        let reply = post(url, json!({"action":"status","session":session.secret})).await;
        let mut state = self.online.lock().unwrap();
        if !state.owns(ticket, url) {
            return Err(CANCELLED.into());
        }
        state.account = None;
        if let Ok(reply) = reply {
            if session_rejected(&reply["error"]) {
                state.forget(&self.root, Phase::Expired);
                return Ok(json!({"status":"expired"}));
            }
            if session.verify(&reply).is_ok() {
                if session.until <= now_ms() {
                    state.forget(&self.root, Phase::Expired);
                    return Ok(json!({"status":"expired"}));
                }
                state.session = Some(session);
                state.phase = Phase::SignedIn;
                return Ok(json!({"status":"ready"}));
            }
        }
        state.phase = Phase::Unavailable;
        Ok(json!({"status":"unavailable"}))
    }

    async fn launch_online(
        self: &Arc<Self>,
        op: Operation,
        ticket: String,
        game: String,
        code: String,
    ) -> Result<Value> {
        let (url, secret, tag) = {
            let db = self.db.try_lock().map_err(|_| DOWN)?;
            let (_, catalog) = Self::cached(&db)?;
            let mut state = self.online.lock().unwrap();
            state.bind(endpoint(&catalog), &self.root);
            let url = state.url.clone().ok_or(DOWN)?;
            if game_endpoint(&catalog, &game).as_deref() != Some(url.as_str()) {
                return Err(DOWN.into());
            }
            let tag = current(&db, &game)?;
            if !eligible(&game, tag.as_deref()) {
                return Err("Install a compatible version of this game.".into());
            }
            let secret = if op == Operation::Host
                || (game == GAME
                    && matches!(state.phase, Phase::SignedIn | Phase::Saved)
                    && code.is_empty())
            {
                if !matches!(state.phase, Phase::SignedIn | Phase::Saved) {
                    return Ok(json!({"status":"login"}));
                }
                let s = state.session.as_ref().ok_or(DOWN)?;
                if s.until <= now_ms() {
                    state.forget(&self.root, Phase::Expired);
                    return Ok(json!({"status":"expired"}));
                }
                Some(s.secret.clone())
            } else {
                None
            };
            state.pending = Some(ticket.clone());
            (url, secret, tag)
        };
        let grant = if let Some(secret) = secret {
            let reply = post(&url, json!({"action":"grant","game":game,"session":secret}))
                .await
                .map_err(|_| DOWN)?;
            let mut state = self.online.lock().unwrap();
            if state.pending.as_deref() != Some(&ticket) {
                return Err(CANCELLED.into());
            }
            if session_rejected(&reply["error"]) {
                state.forget(&self.root, Phase::Expired);
                return Ok(json!({"status":"expired"}));
            }
            if reply.get("error").is_some() {
                return Err(DOWN.into());
            }
            let grant = token(&reply["token"])?;
            state.phase = Phase::SignedIn;
            Some(grant)
        } else {
            None
        };
        let library = self.clone();
        tokio::task::spawn_blocking(move || {
            library.finish_launch(
                &game,
                &ticket,
                &url,
                tag,
                grant,
                &code,
                op == Operation::Host,
            )
        })
        .await?
    }

    fn finish_launch(
        &self,
        game: &str,
        ticket: &str,
        url: &str,
        tag: Option<String>,
        grant: Option<String>,
        code: &str,
        auto_host: bool,
    ) -> Result<Value> {
        let _guard = self
            .barrier
            .try_read()
            .map_err(|_| "Launcher activation in progress")?;
        let db = self.db.blocking_lock();
        let (_, catalog) = Self::cached(&db)?;
        if game_endpoint(&catalog, game).as_deref() != Some(url)
            || !eligible(game, tag.as_deref())
            || current(&db, game)? != tag
            || self.online.lock().unwrap().pending.as_deref() != Some(ticket)
        {
            return Err(CANCELLED.into());
        }
        check_replacement(&db, game)?;
        let b = installed(&db, game)?.ok_or("Install the game first")?;
        let bundle = self.check(&b)?;
        let mut command = platform::launch::prepare_launch(
            &bundle,
            b.entry.as_deref().ok_or("Missing executable")?,
            Some((url, grant.as_deref())),
        )?;
        if game == GAME {
            if !code.is_empty() {
                command.env("MG_CONNECT_INVITE", code);
            } else if auto_host && grant.is_some() {
                command.env("MG_CONNECT_AUTOHOST", "1");
            }
        }
        let mut child = commit_launch(&self.online, ticket, || command.spawn())?;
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
        for (status, payload) in [
            (503, "{}".to_owned()),
            (200, "{".to_owned()),
            (200, " ".repeat(4097) + "{}"),
            (200, "{}".to_owned()),
        ] {
            let response = reqwest::Response::from(
                tauri::http::Response::builder()
                    .status(status as u16)
                    .header("content-type", "application/json")
                    .body(payload)
                    .unwrap(),
            );
            assert!(
                decode(response)
                    .await
                    .and_then(|v| token(&v["token"]))
                    .is_err()
            );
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
        assert!(!eligible(GAME, Some("v0.6.0-alpha.2")));
        assert!(eligible(GAME, Some("v0.6.0-alpha.3")));
    }
    #[tokio::test]
    async fn rejected_session_is_distinct_from_service_failure() {
        let unauthorized = tauri::http::Response::builder()
            .status(401)
            .body("")
            .unwrap();
        let reply = decode(unauthorized.into()).await.unwrap();
        assert!(session_rejected(&reply["error"]));
        assert!(session_rejected(&json!({"code":"SESSION_EXPIRED"})));
        assert!(session_rejected(&json!("Sign in again.")));
        assert!(!session_rejected(&json!("Service unavailable")));
    }
    #[test]
    fn cancel_during_verification_prevents_spawn_and_keeps_newer_ticket() {
        let online = std::sync::Mutex::new(State::default());
        let mut state = online.lock().unwrap();
        state.pending = Some("original".into());
        state.cancel("original");
        drop(state);
        let never = || -> std::io::Result<()> { panic!("cancelled launch reached spawn") };
        assert!(commit_launch(&online, "original", never).is_err());
        online.lock().unwrap().pending = Some("next".into());
        assert!(commit_launch(&online, "original", never).is_err());
        assert!(commit_launch(&online, "next", || Ok(())).is_ok());
        assert!(commit_launch(&online, "next", never).is_err());
    }
    const URL: &str = "wss://connect.example.org";
    const EMAIL: &str = "player@example.org";
    fn sample(legacy: bool) -> Session {
        let now = now_ms();
        let reply = if legacy {
            json!({"session":"b".repeat(64)})
        } else {
            json!({"session":"a".repeat(64),"expiresAt":now+LONG,"remembered":true})
        };
        Session::login(URL, EMAIL, &reply, now, true).unwrap()
    }

    #[test]
    fn old_and_new_sign_ins_have_fixed_limits() -> Result<()> {
        let start = 100;
        let secret = "b".repeat(64);
        let short = Session::login(URL, EMAIL, &json!({"session":secret}), start, true)?;
        assert!(short.legacy);
        assert_eq!(short.until, start + SHORT);
        for (remember, durable, limit) in [
            (true, true, LONG),
            (true, false, SHORT),
            (false, true, SHORT),
        ] {
            let mut s = Session::login(
                URL,
                EMAIL,
                &json!({"session":secret,"expiresAt":start+LONG*2,"remembered":durable}),
                start,
                remember,
            )?;
            assert!(!s.legacy);
            assert_eq!(s.until, start + limit);
            s.verify(&json!({"email":EMAIL,"expiresAt":start+LONG*3,"remembered":true}))?;
            assert_eq!(s.until, start + limit);
            assert!(
                s.verify(
                    &json!({"email":"other@example.org","expiresAt":start+1,"remembered":true})
                )
                .is_err()
            );
        }
        for reply in [
            json!({"session":secret,"remembered":true}),
            json!({"session":secret,"expiresAt":start+LONG}),
            json!({"session":secret,"remembered":true,"expiresAt":start}),
        ] {
            assert!(Session::login(URL, EMAIL, &reply, start, true).is_err());
        }
        Ok(())
    }

    #[test]
    fn heavy_card_requires_eligible_install_and_matching_origin() -> Result<()> {
        let root = tempfile::tempdir()?;
        let lib = Library::new(root.path().into())?;
        let db = lib.db.blocking_lock();
        let payload = serde_json::to_vec(&json!({"sequence":1,"games":[
            {"id":GAME,"name":"Grove","repo":"team/grove","description":"","genre":"","versions":[],"connect":URL},
            {"id":HEAVY,"name":"Heavy","repo":"team/heavy","description":"","genre":"","versions":[],"connect":URL}
        ]}))?;
        let snapshot = || lib.describe(&db, parse_catalog(&payload)?);
        db.execute("INSERT INTO installed VALUES (?, 'v0.2.1', X'')", [HEAVY])?;
        assert_eq!(snapshot()?["games"][1]["connect"], false);
        db.execute(
            "UPDATE installed SET tag='v0.3.0-beta.1' WHERE id=?",
            [HEAVY],
        )?;
        assert_eq!(snapshot()?["games"][1]["connect"], true);
        assert_eq!(
            game_endpoint(&parse_catalog(&payload)?, HEAVY).as_deref(),
            Some(URL)
        );
        assert!(!configured(HEAVY, &json!("wss://other.example"), Some(URL)));
        assert!(!configured("unknown", &json!(URL), Some(URL)));
        assert!(!configured(HEAVY, &Value::Null, Some(URL)));
        Ok(())
    }

    #[test]
    fn account_is_independent_of_installation_and_snapshot_never_exposes_secret() -> Result<()> {
        let root = tempfile::tempdir()?;
        let lib = Library::new(root.path().into())?;
        let db = lib.db.blocking_lock();
        let payload = serde_json::to_vec(&json!({"sequence":1,"games":[
            {"id":GAME,"name":"Grove","repo":"team/grove","description":"","genre":"",
             "versions":[],"connect":URL}]}))?;
        let mut state = lib.online.lock().unwrap();
        state.bind(endpoint(&parse_catalog(&payload)?), root.path());
        assert_eq!(state.view()["status"], "signedOut");
        state.session = Some(sample(false));
        state.phase = Phase::SignedIn;
        let view = state.view();
        assert_eq!(view["status"], "signedIn");
        assert!(!view.to_string().contains(&"a".repeat(64)));
        drop(state);
        let snapshot = || lib.describe(&db, parse_catalog(&payload)?);
        assert_eq!(snapshot()?["games"][0]["connect"], false);
        db.execute(
            "INSERT INTO installed VALUES (?, 'v0.6.0-alpha.3', X'')",
            [GAME],
        )?;
        let card = snapshot()?;
        assert_eq!(card["games"][0]["connect"], true);
        assert!(card["games"][0].get("connectSignedIn").is_none());
        assert!(!card.to_string().contains(EMAIL));
        Ok(())
    }

    #[tokio::test]
    async fn legacy_restore_is_local_until_host_and_does_not_extend_expiry() -> Result<()> {
        let root = tempfile::tempdir()?;
        let lib = Arc::new(Library::new(root.path().into())?);
        let mut session = sample(true);
        session.until = now_ms() + 60_000;
        {
            let mut state = lib.online.lock().unwrap();
            state.bind(Some(URL.into()), root.path());
            state.session = Some(session.clone());
            state.account = Some("restore".into());
        }
        assert_eq!(lib.restore(URL, "restore").await?["status"], "ready");
        {
            let mut state = lib.online.lock().unwrap();
            assert_eq!(state.view()["status"], "saved");
            assert_eq!(state.view()["expiresAt"], session.until);
            state.session.as_mut().unwrap().until = now_ms();
            state.account = Some("tick".into());
        }
        assert_eq!(lib.restore(URL, "tick").await?["status"], "expired");
        assert!(lib.online.lock().unwrap().session.is_none());
        Ok(())
    }

    #[test]
    fn stale_checks_cannot_replace_a_new_session_or_restore_after_sign_out() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut state = State::default();
        state.bind(Some(URL.into()), root.path());
        state.account = Some("restore".into());
        state.pending = Some("invite".into());
        state.cancel("invite");
        assert!(state.owns("restore", URL));
        state.forget(root.path(), Phase::SignedOut);
        assert!(!state.owns("restore", URL));
        state.session = Some(sample(true));
        state.account = Some("login".into());
        state.bind(Some("wss://other.example".into()), root.path());
        assert!(!state.owns("login", URL));
        assert!(state.session.is_none());
        Ok(())
    }

    // Set by tests/integration/connect-servers.mjs. Never uses the live profile.
    #[tokio::test]
    #[ignore = "requires two local test servers and a disposable native credential"]
    async fn account_server_matrix() -> Result<()> {
        for legacy in [true, false] {
            let url = if legacy {
                "wss://original.invalid"
            } else {
                "wss://updated.invalid"
            };
            let root = tempfile::tempdir()?;
            let open = || -> Result<Arc<Library>> {
                let lib = Arc::new(Library::new(root.path().to_owned())?);
                lib.online
                    .lock()
                    .unwrap()
                    .bind(Some(url.to_string()), &lib.root);
                Ok(lib)
            };
            let request = |operation, remember| Action::Connect {
                operation,
                ticket: uuid::Uuid::new_v4().to_string(),
                email: EMAIL.into(),
                password: "an isolated test account!1".into(),
                code: String::new(),
                remember,
                game: None,
            };
            let lib = open()?;
            lib.connect(request(Operation::Login, true)).await?;
            let initial = lib.online.lock().unwrap().view();
            assert!(store::present(&lib.root));
            assert_eq!(initial["legacy"], legacy);
            assert_eq!(initial["status"], "signedIn");
            let left = initial["expiresAt"].as_i64().unwrap() - now_ms();
            assert!((left - if legacy { SHORT } else { LONG }).abs() < 60_000);
            drop(lib);
            let lib = open()?;
            assert_eq!(lib.online.lock().unwrap().view()["status"], "checking");
            lib.connect(request(Operation::Status, false)).await?;
            let restored = lib.online.lock().unwrap().view();
            assert_eq!(
                restored["status"],
                if legacy { "saved" } else { "signedIn" }
            );
            assert_eq!(restored["expiresAt"], initial["expiresAt"]);
            let s = lib.online.lock().unwrap().session.clone().unwrap();
            let grant = post(
                url,
                json!({"action":"grant","session":s.secret,"game":GAME}),
            )
            .await?;
            assert!(token(&grant["token"]).is_ok());
            lib.connect(request(Operation::Logout, false)).await?;
            assert!(!store::present(&lib.root));
            lib.connect(request(Operation::Login, false)).await?;
            assert!(!store::present(&lib.root));
            drop(lib);
            assert_eq!(open()?.online.lock().unwrap().view()["status"], "signedOut");
        }
        Ok(())
    }
}

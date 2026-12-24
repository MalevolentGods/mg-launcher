//! Isolated unsigned developer channel. Paths and URLs only come from verified records.
use catalog::{
    build::Build,
    component::Role,
    envelope::{Envelope, public_key},
};
use manager::archive::{Inventory, extract};
use platform::preflight::NATIVE;
use provider::http::{Http, Provider};
use rusqlite::{Connection, OptionalExtension, params};
use semver::Version;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const HOST: &str = "malevolentgods.github.io";
const URL: &str = "https://malevolentgods.github.io/mg-catalog/preview.json";

#[derive(Deserialize)]
struct Catalog {
    sequence: u64,
    games: Vec<Game>,
}
#[derive(Deserialize)]
struct Game {
    connect: Option<String>,
    id: String,
    repo: String,
    name: String,
    description: String,
    genre: String,
    versions: Vec<Release>,
    #[serde(default, rename = "platformVersions")]
    platform_versions: Vec<Release>,
}
#[derive(Deserialize)]
struct Release {
    tag: String,
    beta: bool,
    builds: Vec<Build>,
}
impl Release {
    fn build(&self) -> Result<&Build> {
        Ok(self
            .builds
            .iter()
            .find(|b| b.target == NATIVE)
            .ok_or("No compatible package")?)
    }
    fn version(&self) -> Result<Version> {
        Ok(self.tag.strip_prefix('v').ok_or("Bad tag")?.parse()?)
    }
}
const OS_NAME: &str = if cfg!(windows) { "Windows" } else { "macOS" };

fn meets_minimum(build: &Build) -> bool {
    let mut min = [0; 3];
    for (n, part) in min.iter_mut().zip(build.min_os.split('.')) {
        *n = part.parse().unwrap_or(u32::MAX);
    }
    platform::preflight::os_version() >= min
}

fn check_targets(targets: impl Iterator<Item = catalog::Target>) -> Result<()> {
    let mut seen = std::collections::HashSet::new();
    for target in targets {
        if !seen.insert(target) {
            return Err("Duplicate platform build".into());
        }
    }
    if seen.is_empty() {
        return Err("Release has no builds".into());
    }
    Ok(())
}

fn connect_endpoint(data: &Catalog) -> Option<String> {
    let url = data
        .games
        .iter()
        .find(|g| g.id == "dans-grove")?
        .connect
        .as_deref()?;
    let host = url.strip_prefix("wss://")?;
    if !host.contains('.')
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return None;
    }
    Some(url.to_owned())
}

async fn account(url: &str, body: Value) -> Result<Value> {
    let target = format!(
        "https://{}/account",
        url.strip_prefix("wss://").ok_or("Invalid MG server")?
    );
    let response = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(10))
        .build()?
        .post(target)
        .header("content-type", "application/json")
        .body(body.to_string())
        .send()
        .await?
        .error_for_status()?;
    let value: Value = serde_json::from_slice(&response.bytes().await?)?;
    if let Some(error) = value["error"].as_str() {
        return Err(error.to_owned().into());
    }
    Ok(value)
}

fn verify(bytes: &[u8]) -> Result<Catalog> {
    let env: Envelope = serde_json::from_slice(bytes)?;
    let key = public_key(include_str!("preview.pub").trim())?;
    let payload = env.authenticate("mg.preview.catalog.v1", &key, catalog::envelope::ROOT)?;
    parse_catalog(&payload)
}

fn parse_catalog(payload: &[u8]) -> Result<Catalog> {
    let mut c: Catalog = serde_json::from_slice(payload)?;
    let mut ids = std::collections::HashSet::new();
    for g in &mut c.games {
        if !catalog::valid_id(&g.id)
            || !ids.insert(g.id.clone())
            || g.repo.split('/').count() != 2
            || !catalog::build::relative(&g.repo)
        {
            return Err("Invalid game".into());
        }
        g.versions.append(&mut g.platform_versions);
        let mut versions = std::collections::HashSet::new();
        for r in &mut g.versions {
            let v = r.version()?;
            r.beta |= !v.pre.is_empty();
            if !versions.insert(v) {
                return Err("Duplicate game version".into());
            }
            check_targets(r.builds.iter().map(|b| b.target))?;
            for b in &r.builds {
                b.validate(Role::Portable)?;
                if b.parts.len() != 1 || b.unpacked_bytes > 4 << 30 {
                    return Err("Unsupported preview size".into());
                }
            }
        }
        g.versions.retain(|r| r.build().is_ok());
        g.versions
            .sort_by_cached_key(|r| std::cmp::Reverse(r.version().unwrap()));
    }
    Ok(c)
}
impl Catalog {
    fn game(&self, id: &str) -> Result<&Game> {
        Ok(self
            .games
            .iter()
            .find(|g| g.id == id)
            .ok_or("Unknown game")?)
    }
}
impl Game {
    fn release(&self, tag: &str) -> Result<&Release> {
        Ok(self
            .versions
            .iter()
            .find(|r| r.tag == tag)
            .ok_or("Version unavailable")?)
    }
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Request {
    Account {
        operation: String,
        email: String,
        password: String,
        code: String,
    },
    Snapshot,
    Refresh,
    Opt {
        id: String,
        enabled: bool,
    },
    Install {
        id: String,
        tag: String,
        digest: String,
        consent: bool,
    },
    Play {
        id: String,
    },
    Uninstall {
        id: String,
        tag: String,
    },
}
pub struct Library {
    session: tokio::sync::Mutex<Option<(String, String)>>,
    root: PathBuf,
    db: tokio::sync::Mutex<Connection>,
    _lock: File,
}
impl Library {
    pub fn new(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root)?;
        let root = root.canonicalize()?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(root.join("library.lock"))?;
        lock.try_lock()?;
        let db = Connection::open(root.join("library.sqlite"))?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS feed (id INTEGER PRIMARY KEY, snapshot BLOB);
    CREATE TABLE IF NOT EXISTS opts (id TEXT PRIMARY KEY, beta INTEGER);
    CREATE TABLE IF NOT EXISTS installed (id TEXT PRIMARY KEY, tag TEXT, receipt BLOB);",
        )?;
        Ok(Self {
            session: tokio::sync::Mutex::new(None),
            root,
            db: tokio::sync::Mutex::new(db),
            _lock: lock,
        })
    }
    async fn handle(&self, req: Request) -> Result<Value> {
        let db = &mut *self
            .db
            .try_lock()
            .map_err(|_| "Another operation is in progress")?;
        let raw: Vec<u8> = db
            .query_row("SELECT snapshot FROM feed WHERE id=1", [], |r| r.get(0))
            .optional()?
            .unwrap_or_default();
        let mut data = if raw.is_empty() {
            Catalog {
                sequence: 0,
                games: vec![],
            }
        } else {
            verify(&raw)?
        };
        let mut session = self.session.lock().await;
        let endpoint = connect_endpoint(&data);
        let mut sent = false;
        match req {
            Request::Account {
                operation,
                email,
                password,
                code,
            } => {
                if operation == "logout" {
                    if let Some((url, token)) = session.take() {
                        let _ = account(&url, json!({"action":"logout","session":token})).await;
                    }
                } else {
                    let url = endpoint
                        .as_deref()
                        .ok_or("Refresh the MG Connect catalog")?;
                    if !matches!(operation.as_str(), "register" | "login" | "reset") {
                        return Err("Unknown account action".into());
                    }
                    let reply = account(
                        url,
                        json!({"action":operation,"email":email,"password":password,"code":code}),
                    )
                    .await?;
                    sent = reply["sent"] == true;
                    if !sent {
                        let token = reply["session"].as_str().ok_or("Sign-in failed")?;
                        *session = Some((url.to_owned(), token.to_owned()));
                    }
                }
            }
            Request::Refresh => {
                let mut buf = vec![];
                download(URL, 24 << 20, &mut buf).await?;
                let next = verify(&buf)?;
                if next.sequence < data.sequence || (next.sequence == data.sequence && raw != buf) {
                    return Err("Catalog rollback rejected".into());
                }
                db.execute("REPLACE INTO feed VALUES (1,?)", [&buf])?;
                data = next;
            }
            Request::Snapshot => {}
            Request::Opt { id, enabled } => {
                data.game(&id)?;
                db.execute("REPLACE INTO opts VALUES (?,?)", params![id, enabled])?;
            }
            Request::Install {
                id,
                tag,
                digest,
                consent,
            } => {
                let game = data.game(&id)?;
                let r = game.release(&tag)?;
                let b = r.build()?;
                if !meets_minimum(b)
                    || !consent
                    || digest != b.archive_sha256
                    || (r.beta && !enabled(db, &id)?)
                {
                    return Err("Review this build before installing".into());
                }
                let prior = installed(db, &id)?;
                let dest = self.root.join(&digest);
                if dest.try_exists()? {
                    return Err("Package folder already exists. Check the library folder.".into());
                }
                let mut file = tempfile::tempfile_in(&self.root)?;
                let url = format!(
                    "https://github.com/{}/releases/download/{}/{}",
                    game.repo, tag, b.parts[0].asset_name
                );
                download(&url, b.archive_bytes, &mut file).await?;
                if file.metadata()?.len() != b.archive_bytes || hash(&mut file)? != digest {
                    return Err("Package checksum mismatch".into());
                }
                let (stage, _) = extract(&mut file, b, &self.root)?;
                let entry = stage
                    .path()
                    .join(&b.root_name)
                    .join(b.entry.as_ref().unwrap());
                if !platform::trust::architecture(&fs::read(&entry)?) {
                    return Err("Incompatible game binary".into());
                }
                // Keep the exact signed inventory bytes for later verification.
                save_inventory(&mut file, stage.path())?;
                if let Some(old) = &prior {
                    self.check(old)?;
                }
                fs::rename(stage.path(), &dest)?;
                if let Err(e) = db.execute(
                    "REPLACE INTO installed VALUES (?,?,?)",
                    params![id, tag, raw],
                ) {
                    fs::remove_dir_all(dest)?;
                    return Err(e.into());
                }
                if let Some(old) = prior {
                    fs::remove_dir_all(self.root.join(old.archive_sha256))?;
                }
            }
            Request::Play { id } => {
                let b = installed(db, &id)?.ok_or("Install the game first")?;
                let bundle = self.check(&b)?;
                let mut grant = String::new();
                let service = endpoint.as_deref().filter(|_| id == "dans-grove");
                if let (Some(url), Some((bound, token))) = (service, session.as_ref())
                    && url == bound
                    && let Ok(reply) =
                        account(url, json!({"action":"grant","game":id,"session":token})).await
                {
                    grant = reply["token"].as_str().unwrap_or_default().to_owned();
                }
                let mut child = platform::launch::launch_connected(
                    &bundle,
                    b.entry.as_ref().unwrap(),
                    service.map(|url| (url, grant.as_str())),
                )?;
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            Request::Uninstall { id, tag } => {
                let b = installed(db, &id)?.ok_or("No installed game")?;
                if current(db, &id)?.as_deref() != Some(&tag) {
                    return Err("Installed version changed".into());
                }
                self.check(&b)?;
                fs::remove_dir_all(self.root.join(b.archive_sha256))?;
                db.execute("DELETE FROM installed WHERE id=?", [id])?;
            }
        }
        let available = connect_endpoint(&data);
        if session
            .as_ref()
            .is_some_and(|(url, _)| Some(url) != available.as_ref())
        {
            *session = None;
        }
        let mut games = vec![];
        for g in data.games {
            let mut versions = vec![];
            for r in &g.versions {
                let b = r.build()?;
                if !meets_minimum(b) {
                    continue;
                }
                versions.push(json!({"tag":r.tag,"beta":r.beta,"digest":b.archive_sha256,"size":b.archive_bytes,"disk":b.unpacked_bytes}));
            }
            games.push(
                json!({"id":g.id,"title":g.name,"description":g.description,"genre":g.genre,
       "os":OS_NAME,"installed":current(db,&g.id)?,"enabled":enabled(db,&g.id)?,"versions":versions}),
            );
        }
        Ok(
            json!({"games":games,"sequence":data.sequence,"connect":available.is_some(),"signedIn":session.is_some(),"sent":sent}),
        )
    }
    fn check(&self, b: &Build) -> Result<PathBuf> {
        let dir = self.root.join(&b.archive_sha256);
        let bundle = dir.join(&b.root_name);
        let exe = bundle.join(b.entry.as_ref().unwrap());
        platform::launch::ensure_idle(&[exe.canonicalize()?])
            .map_err(|_| "Close the running game first")?;
        let raw = fs::read(dir.join("inventory.json"))?;
        if catalog::sha(&raw) != b.inventory_sha256 || dir.canonicalize()? != dir {
            return Err("Invalid installed inventory".into());
        }
        let list: Inventory = serde_json::from_slice(&raw)?;
        let mut expected = std::collections::HashMap::new();
        expected.insert(dir.join("inventory.json"), b.inventory_sha256.clone());
        for item in list.entries {
            expected.insert(
                dir.join(item.path),
                item.sha256.ok_or("Unexpected package entry")?,
            );
        }
        let mut stack = vec![dir];
        while let Some(folder) = stack.pop() {
            for child in folder.read_dir()? {
                let path = child?.path();
                if path.canonicalize()? != path {
                    return Err("Linked files in game directory".into());
                }
                if path.is_dir() {
                    stack.push(path);
                } else if !path.is_file()
                    || expected.remove(&path) != Some(hash(&mut File::open(&path)?)?)
                {
                    return Err("Game folder contains changed or additional files. Back them up before continuing.".into());
                }
            }
        }
        if !expected.is_empty() {
            return Err("Missing game files".into());
        }
        Ok(bundle)
    }
}
fn hash(f: &mut File) -> Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Seek;
    f.rewind()?;
    let mut sum = Sha256::new();
    std::io::copy(f, &mut sum)?;
    Ok(hex::encode(sum.finalize()))
}
fn save_inventory(f: &mut File, dir: &Path) -> Result<()> {
    use std::io::Seek;
    f.rewind()?;
    let mut zip = zip::ZipArchive::new(f)?;
    let mut inv = zip.by_name("inventory.json")?;
    std::io::copy(&mut inv, &mut File::create_new(dir.join("inventory.json"))?)?;
    Ok(())
}
fn current(db: &Connection, id: &str) -> Result<Option<String>> {
    Ok(db
        .query_row("SELECT tag FROM installed WHERE id=?", [id], |r| r.get(0))
        .optional()?)
}
fn enabled(db: &Connection, id: &str) -> Result<bool> {
    Ok(db
        .query_row("SELECT beta FROM opts WHERE id=?", [id], |r| r.get(0))
        .optional()?
        .unwrap_or(false))
}
fn installed(db: &Connection, id: &str) -> Result<Option<Build>> {
    let Some(tag) = current(db, id)? else {
        return Ok(None);
    };
    let bytes: Vec<u8> = db.query_row("SELECT receipt FROM installed WHERE id=?", [id], |r| {
        r.get(0)
    })?;
    Ok(Some(
        verify(&bytes)?.game(id)?.release(&tag)?.build()?.clone(),
    ))
}
async fn download(url: &str, limit: u64, out: &mut (dyn std::io::Write + Send)) -> Result<()> {
    let net = Http::new(HOST).map_err(|_| "Network unavailable")?;
    net.transfer(url.parse()?, limit, &AtomicBool::new(false), out)
        .await
        .map_err(|e| format!("Download failed ({e:?})"))?;
    Ok(())
}
mod plugins;
mod updates;

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Message {
    Plugins(plugins::Action),
    Launcher(updates::Action),
    Games(Request),
}

#[tauri::command]
pub async fn dispatch(
    window: tauri::WebviewWindow,
    library: tauri::State<'_, Library>,
    request: Message,
) -> std::result::Result<Value, String> {
    if window.label() != "main" || !window.url().is_ok_and(|u| crate::local(&u)) {
        return Err("Access denied".into());
    }
    match request {
        Message::Plugins(action) => plugins::dispatch(&library, action).await,
        Message::Games(req) => library.handle(req).await,
        Message::Launcher(action) => updates::handle(&window, &library, action).await,
    }
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn portable(target: catalog::Target) -> Value {
        let mac = target == catalog::Target::Mac;
        let digest = "a".repeat(64);
        json!({"target":target,"minOS":"1.0","rootName":if mac {"Pilot.app"} else {"Pilot"},
            "entry":if mac {"Contents/MacOS/Pilot"} else {"Pilot.exe"},
            "archiveBytes":1,"unpackedBytes":1,"fileCount":1,"archiveSha256":digest,
            "inventorySha256":digest,"parts":[{"index":0,"assetName":"build.zip","bytes":1,"sha256":digest}]})
    }

    #[test]
    fn games_select_versions_independently_and_keep_empty_cards() -> Result<()> {
        let mac = portable(catalog::Target::Mac);
        let windows = portable(catalog::Target::Windows);
        let mut game = json!({"id":"pilot","repo":"team/pilot","name":"Pilot","description":"","genre":"",
            "versions":[{"tag":"v1.1.0","beta":false,"builds":[mac,windows]}],
            "platformVersions":[{"tag":"v1.2.0","beta":false,"builds":[windows]},
                                {"tag":"v1.3.0-beta","beta":false,"builds":[mac]}]});
        let mut empty = game.clone();
        empty["id"] = json!("empty");
        empty["versions"] = json!([]);
        empty["platformVersions"] = json!([]);
        let catalog = parse_catalog(&serde_json::to_vec(
            &json!({"sequence":1,"games":[game,empty]}),
        )?)?;
        let g = catalog.game("pilot")?;
        assert_eq!(g.versions.len(), 2);
        assert_eq!(
            g.versions[0].tag,
            if cfg!(windows) {
                "v1.2.0"
            } else {
                "v1.3.0-beta"
            }
        );
        assert_eq!(g.versions[0].beta, cfg!(target_os = "macos"));
        assert_eq!(g.versions[1].tag, "v1.1.0");
        assert!(
            g.release(if cfg!(windows) {
                "v1.3.0-beta"
            } else {
                "v1.2.0"
            })
            .is_err()
        );
        assert!(catalog.game("empty")?.versions.is_empty());
        let mut b = g.versions[0].build()?.clone();
        b.min_os = "999.0".into();
        assert!(!meets_minimum(&b));
        for builds in [json!([]), json!([mac, mac])] {
            game["platformVersions"][0]["builds"] = builds;
            assert!(
                parse_catalog(&serde_json::to_vec(&json!({"sequence":1,"games":[game]}))?).is_err()
            );
        }
        Ok(())
    }
    #[tokio::test]
    #[ignore = "downloads signed public game releases and runs their native smoke tests"]
    async fn live_lifecycle() -> Result<()> {
        use Request::*;
        let tmp = tempfile::tempdir()?;
        let mut lib = Library::new(tmp.path().to_owned())?;
        let save = tmp.path().join("test-player.save");
        fs::write(&save, b"player data")?;
        let snap = lib.handle(Refresh).await?;
        let raw: Vec<u8> = lib
            .db
            .lock()
            .await
            .query_row("SELECT snapshot FROM feed", [], |r| r.get(0))?;
        let mut forged: Envelope = serde_json::from_slice(&raw)?;
        forged.signature.replace_range(
            ..1,
            if forged.signature.starts_with('A') {
                "B"
            } else {
                "A"
            },
        );
        assert!(verify(&serde_json::to_vec(&forged)?).is_err());
        let games = snap["games"].as_array().unwrap();
        let pilots = ["heavy-ordnance", "star-smuggler", "aegean-cities"];
        for id in pilots {
            assert!(games.iter().any(|game| game["id"] == id));
        }
        for game in games {
            let id = game["id"].as_str().unwrap().to_string();
            let versions = game["versions"].as_array().unwrap();
            if !pilots.contains(&id.as_str()) || versions.is_empty() {
                continue;
            }
            for v in versions.iter().take(2).rev().chain(versions.get(1)) {
                let tag = v["tag"].as_str().unwrap().to_owned();
                let digest = v["digest"].as_str().unwrap().to_owned();
                let install = |consent| Install {
                    id: id.clone(),
                    tag: tag.clone(),
                    digest: digest.clone(),
                    consent,
                };
                assert!(lib.handle(install(false)).await.is_err());
                if v["beta"] == true && !enabled(&*lib.db.lock().await, &id)? {
                    assert!(lib.handle(install(true)).await.is_err());
                    lib.handle(Opt {
                        id: id.clone(),
                        enabled: true,
                    })
                    .await?;
                }
                println!("Installing {id} {tag}");
                lib.handle(install(true)).await?;
                drop(lib);
                lib = Library::new(tmp.path().to_owned())?;
                let reopened = lib.handle(Snapshot).await?;
                assert!(
                    reopened["games"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|g| g["id"] == id && g["installed"] == tag)
                );
                assert_eq!(fs::read(&save)?, b"player data");
                let build = installed(&*lib.db.lock().await, &id)?.unwrap();
                let extra = tmp.path().join(&build.archive_sha256).join("personal.txt");
                fs::write(&extra, b"preserve")?;
                assert!(
                    lib.handle(Uninstall {
                        id: id.clone(),
                        tag: tag.clone()
                    })
                    .await
                    .is_err()
                );
                assert_eq!(fs::read(&extra)?, b"preserve");
                fs::remove_file(extra)?;
                let bundle = lib.check(&build)?;
                let exe = bundle.join(build.entry.unwrap());
                let mut cmd = std::process::Command::new(exe);
                cmd.current_dir(tmp.path());
                let report = tmp
                    .path()
                    .join(format!("{id}-{}.json", uuid::Uuid::new_v4()));
                match id.as_str() {
                    "heavy-ordnance" => {
                        cmd.args(["--headless", "--", "--suite"]);
                    }
                    "star-smuggler" => {
                        cmd.args(["--headless", "--self-test"]).arg(&report);
                    }
                    "aegean-cities" => {
                        cmd.args(["-batchmode", "-logFile"]).arg(&report);
                        let mut player = cmd.spawn()?;
                        let mut ok = false;
                        for _ in 0..180 {
                            if player.try_wait()?.is_some() {
                                break;
                            }
                            std::thread::sleep(std::time::Duration::from_millis(250));
                            if fs::read_to_string(&report)
                                .unwrap_or_default()
                                .contains("UnloadTime:")
                            {
                                std::thread::sleep(std::time::Duration::from_secs(3));
                                let log = fs::read_to_string(&report)?;
                                ok = player.try_wait()?.is_none()
                                    && !log.contains("Exception:")
                                    && !log.contains("Error:");
                                break;
                            }
                        }
                        let _ = player.kill();
                        player.wait()?;
                        assert!(
                            ok,
                            "{id} {tag}: {}",
                            fs::read_to_string(&report).unwrap_or_default()
                        );
                        println!("Verified {id} {tag}");
                        continue;
                    }
                    _ => panic!("unrecognized pilot"),
                }
                let result = cmd.status()?;
                assert!(result.success(), "{id} {tag} failed: {result}");
                if id != "heavy-ordnance" {
                    assert!(report.is_file());
                }
                println!("Verified {id} {tag}");
            }
            let tag = current(&*lib.db.lock().await, &id)?.unwrap();
            lib.handle(Uninstall {
                id: id.clone(),
                tag,
            })
            .await?;
            assert!(current(&*lib.db.lock().await, &id)?.is_none());
            assert_eq!(fs::read(&save)?, b"player data");
        }
        drop(lib);
        let lib = Library::new(tmp.path().to_owned())?;
        assert_eq!(
            lib.handle(Snapshot).await?["games"]
                .as_array()
                .unwrap()
                .len(),
            games.len()
        );
        Ok(())
    }
}

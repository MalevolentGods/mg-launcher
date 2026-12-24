#[cfg(test)]
use manager::install;
#[path = "downloads.rs"]
mod downloads;
#[path = "updater.rs"]
mod updater;
#[path = "versions.rs"]
mod versions;
use crate::{fixtures, protocol::*};
use catalog::Snapshot as Catalog;
use manager::queue::{Queue, TRANSFER_SLOTS};
use manager::{
    authorize::{Authority, Binding},
    library::{self, Feed},
    operation::{Phase, Receipt},
    resolve,
    store::{Error, Result, Store},
};
use platform::{
    preflight::{NATIVE, Space},
    roots::Root,
};
use provider::download::fixtures::root;
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{State, WebviewWindow, ipc::Channel};
use tokio::sync::Mutex;
use uuid::Uuid;
use versions::Intent;
fn operation_name(id: &str) -> String {
    match id {
        "fixture-score" => "Score",
        "fixture-utility" => "Utility",
        "fixture-gain" => "Gain",
        other => other,
    }
    .to_owned()
}
const OWNER: &str = "development";
const FEED: Feed = Feed {
    key_id: "catalog",
    key: fixtures::KEY,
};
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn fail(code: Code) -> Failure {
    let message = match code {
        Code::Throttled => "The source requested a delay. Retry later.",
        Code::Interrupted => "Transfer interrupted. Choose Retry in Downloads.",
        Code::AccessDenied => "Choose a folder inside this test profile.",
        Code::StaleQuote => "The preview has changed. Review it again.",
        Code::Busy => "This product is already running.",
        Code::Offline => "The fixture service is offline. Start it and retry.",
        Code::InsufficientSpace => "Free space on the selected volume and retry.",
        Code::IntegrityFailure => "Verification failed. Check the source before retrying.",
        Code::Unsupported => "No compatible portable build is available.",
        _ => "The library changed or the folder is unavailable. Refresh and try again.",
    };
    Failure {
        code,
        message,
        next_action: None,
        operation_id: None,
        retry_at: None,
    }
}
impl From<Error> for Failure {
    fn from(value: Error) -> Self {
        match value {
            Error::Io(e) if e.kind() == std::io::ErrorKind::StorageFull => {
                fail(Code::InsufficientSpace)
            }
            Error::Io(e) if e.kind() == std::io::ErrorKind::ResourceBusy => fail(Code::Busy),
            _ => fail(Code::Conflict),
        }
    }
}
type Reply = std::result::Result<Value, Failure>;
pub struct Desktop {
    updater: Option<tauri_plugin_updater::Updater>,
    session: Mutex<Session>,
    refreshing: AtomicBool,
    slots: tokio::sync::Semaphore,
}
struct Session {
    #[cfg(test)]
    available_bytes: Option<u64>,
    db: Store,
    profile: PathBuf,
    manifest: Value,
    offer: Option<(Uuid, String)>,
    authority: Authority,
    intents: std::collections::HashMap<Uuid, Intent>,
    events: Events,
}
impl Desktop {
    pub(crate) fn with_updater(mut self, updater: tauri_plugin_updater::Updater) -> Self {
        self.updater = Some(updater);
        self
    }
    pub fn open(profile: PathBuf) -> Result<Self> {
        #[cfg(feature = "desktop-test")]
        let manifest_path = profile.join("manifest.json");
        #[cfg(not(feature = "desktop-test"))]
        let manifest_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../artifacts/fixtures/manifest.json");
        let manifest: Value =
            serde_json::from_slice(&fs::read(manifest_path)?).map_err(|_| Error::Conflict)?;
        if !profile.starts_with(std::env::temp_dir().canonicalize()?)
            || profile.canonicalize()? != profile
            || profile == std::env::temp_dir().canonicalize()?
        {
            return Err(Error::Conflict);
        }
        let mut db = Store::open(&profile.join("library.db"))?;
        manager::backup::import_legacy(
            &mut db,
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../artifacts/fixtures"),
            &manifest,
        )?;
        let missing: bool =
            db.conn()
                .query_row("SELECT default_root IS NULL FROM library", [], |r| r.get(0))?;
        if missing {
            for name in ["Library", "Alternate"] {
                let dir = profile.join(name);
                if !dir.try_exists()? {
                    fs::create_dir(&dir)?;
                }
                let root = Root::portable(&dir)?;
                if !root.check()?.starts_with(&profile) {
                    return Err(Error::Conflict);
                }
                db.remember_portable(&root, OWNER)?;
                if name == "Library" {
                    db.set_default_root(root.id(), OWNER)?;
                }
            }
        }
        for name in ["Library", "Alternate"] {
            let base = profile.join(name);
            if !base.canonicalize().is_ok_and(|p| p == base) {
                continue;
            }
            for sub in ["Plugins", "Content"] {
                let dir = base.join(sub);
                if !dir.try_exists()? {
                    fs::create_dir(&dir)?;
                }
                if dir.canonicalize()? != dir || !dir.is_dir() {
                    return Err(Error::Conflict);
                }
            }
        }
        db.restart_queue(&profile, versions::recover)?;
        Ok(Self {
            updater: None,
            session: Mutex::new(Session {
                #[cfg(test)]
                available_bytes: None,
                db,
                profile,
                manifest,
                offer: None,
                authority: Authority::default(),
                intents: Default::default(),
                events: Events::default(),
            }),
            refreshing: AtomicBool::new(false),
            slots: tokio::sync::Semaphore::new(TRANSFER_SLOTS as usize),
        })
    }
    async fn refresh(&self) -> Reply {
        let tag: Option<String> = {
            let s = self.session.lock().await;
            if !manager::schedule::allowed(&s.db, now() as i64, true)? {
                return Err(fail(Code::Throttled));
            }
            let tag =
                s.db.conn()
                    .query_row("SELECT etag FROM library", [], |r| r.get(0))
                    .map_err(Error::from)?;
            if self.refreshing.swap(true, Ordering::SeqCst) {
                return Ok(json!("refresh"));
            }
            tag
        };
        let input = root(tag.as_deref()).await;
        let mut s = self.session.lock().await;
        self.refreshing.store(false, Ordering::SeqCst);
        let result = match input {
            Ok(provider::pages::Fetch::Repeat) => FEED
                .repeat(&mut s.db, now() as i64)
                .map(|_| json!("refresh"))
                .map_err(|_| fail(Code::IntegrityFailure)),
            Ok(provider::pages::Fetch::Fresh(bytes, tag)) => FEED
                .promote(&mut s.db, &bytes, &[], tag.as_deref(), now() as i64)
                .map(|_| json!("refresh"))
                .map_err(|_| fail(Code::IntegrityFailure)),
            Err(provider::http::Failure::Throttled(delay)) => {
                let retry = now() + delay.clamp(1, 86400);
                s.db.conn()
                    .execute("UPDATE refresh_policy SET retry_at=?", [retry as i64])
                    .map_err(Error::from)?;
                s.db.conn()
                    .execute(
                        "UPDATE library SET status='throttled',revision=revision+1",
                        [],
                    )
                    .map_err(Error::from)?;
                Err(Failure {
                    retry_at: Some(retry as i64),
                    ..fail(Code::Throttled)
                })
            }
            Err(_) => {
                s.db.conn()
                    .execute(
                        "UPDATE library SET status='offline',revision=revision+1",
                        [],
                    )
                    .map_err(Error::from)?;
                Err(fail(Code::Offline))
            }
        };
        s.emit();
        drop(s);
        if result.is_ok() {
            self.automatic().await;
        }
        result
    }
    pub async fn handle(&self, request: Request) -> Reply {
        match request {
            Request::Refresh {} => self.refresh().await,
            Request::CheckLauncher {} => self.launcher(None).await,
            Request::ApplyLauncher { update_id } => self.launcher(Some(update_id)).await,
            Request::Control {
                operation_id,
                action,
            } => self.control(operation_id, action).await,
            Request::ChooseRoot { .. } => {
                let base = self.session.lock().await.profile.clone();
                let Some(file) = rfd::AsyncFileDialog::new()
                    .set_directory(&base)
                    .pick_folder()
                    .await
                else {
                    return Ok(Value::Null);
                };
                let mut s = self.session.lock().await;
                s.pick(file.path()).map_err(|_| fail(Code::AccessDenied))
            }
            Request::Confirm {
                quote_id,
                request_id,
            } => self.confirm(quote_id, request_id).await,
            request => {
                let mut s = self.session.lock().await;
                #[cfg(feature = "desktop-test")]
                if matches!(request, Request::Snapshot {}) {
                    crate::review::mark("snapshot");
                }
                let cached = FEED.cached(&s.db).ok().flatten();
                #[cfg(feature = "desktop-test")]
                if matches!(request, Request::Snapshot {}) {
                    crate::review::mark("catalog");
                }
                let items = library::items(&s.db, cached.as_ref(), os())?;
                match request {
                    Request::Snapshot {} | Request::CatalogSnapshot {} => {
                        #[cfg(feature = "desktop-test")]
                        crate::review::mark("items");
                        let retry_at: Option<i64> =
                            s.db.conn()
                                .query_row("SELECT retry_at FROM refresh_policy", [], |r| r.get(0))
                                .map_err(Error::from)?;
                        let (revision, status, last): (i64, String, Option<i64>) =
                            s.db.conn()
                                .query_row(
                                    "SELECT revision,status,last_success FROM library",
                                    [],
                                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                                )
                                .map_err(Error::from)?;
                        let products = items
                            .iter()
                            .map(|item| s.describe(cached.as_ref(), item))
                            .collect::<Result<Vec<_>>>()?;
                        let folder = s
                            .location(None)
                            .ok()
                            .and_then(|r| r.check().ok().and_then(|p| s.display_path(p).ok()));
                        #[cfg(feature = "desktop-test")]
                        crate::review::mark("described");
                        #[cfg(feature = "desktop-test")]
                        let last = if crate::review::capturing() {
                            Some(1735732800_i64)
                        } else {
                            last
                        };
                        let snapshot = json!({"profile":"Isolated test profile","retryAt":retry_at,"revision":revision,"status":status,"lastSuccess":last,"products":products,"folder":folder,"operations":Queue::Managed(&s.db,operation_name).snapshot()?});
                        if matches!(request, Request::CatalogSnapshot {}) {
                            let sequence = cached.as_ref().map(|s| s.root.data.sequence);
                            let release_id = |id: &str, version: &str| {
                                cached
                                    .as_ref()?
                                    .releases
                                    .iter()
                                    .find(|r| {
                                        r.descriptor.product_id == id
                                            && r.descriptor.version == version
                                    })
                                    .map(|r| r.listing.release_id)
                            };
                            Ok(json!(crate::catalog_view::fixture(
                                snapshot, sequence, release_id
                            )))
                        } else {
                            Ok(snapshot)
                        }
                    }
                    Request::Details { product_id } => Ok(s.describe(
                        cached.as_ref(),
                        items
                            .iter()
                            .find(|v| v.id == product_id.0)
                            .ok_or(Error::Conflict)?,
                    )?),
                    Request::Verify { product_id } => {
                        let id = &product_id.0;
                        let g = manager::backup::get(&s.db, id, false)?.ok_or(Error::Conflict)?;
                        let root = s.location(Some(g.root))?;
                        let report = manager::verify::generation(&s.db, &root, &g.id.to_string())?;
                        s.db.conn().execute("UPDATE installations SET health=?,revision=revision+1 WHERE product=?",params![if report.healthy(){"ready"}else{"damaged"},id]).map_err(Error::from)?;
                        s.db.conn()
                            .execute("UPDATE library SET revision=revision+1", [])
                            .map_err(Error::from)?;
                        s.emit();
                        Ok(json!(report))
                    }
                    Request::SetPreference {
                        product_id,
                        revision,
                        change,
                    } => {
                        if !items.iter().any(|p| p.id == product_id.0) {
                            return Err(fail(Code::Unsupported));
                        }
                        let pref = s.db.change(&product_id.0, revision, change)?;
                        s.emit();
                        Ok(json!(pref))
                    }
                    Request::SetDefaultRoot { root_id } => {
                        s.location(Some(root_id))?;
                        s.db.set_default_root(root_id, OWNER)?;
                        s.emit();
                        Ok(Value::Null)
                    }
                    Request::Preview {
                        product_id,
                        action,
                        selection,
                    } => s.preview(
                        cached.as_ref().ok_or(Error::Conflict)?,
                        Intent::new(product_id.0, action, selection)?,
                    ),
                    Request::OpenLibrary {} => {
                        reveal(&s.location(None)?)?;
                        Ok(Value::Null)
                    }
                    Request::OpenFolder {
                        product_id,
                        component_id,
                    } => {
                        let folder = s.component_folder(&product_id.0, &component_id.0)?;
                        reveal(&folder)?;
                        Ok(Value::Null)
                    }
                    Request::Launch {
                        product_id,
                        component_id,
                    } => {
                        if !items
                            .iter()
                            .any(|i| i.id == product_id.0 && i.health == "ready")
                        {
                            return Err(fail(Code::Conflict));
                        }
                        let mut child = s.launch(&product_id.0, &component_id.0)?;
                        std::thread::spawn(move || {
                            let _ = child.wait();
                        });
                        Ok(json!("started"))
                    }
                    _ => Err(fail(Code::Unsupported)),
                }
            }
        }
    }
}
fn reveal(folder: &Root) -> Result<()> {
    let path = folder.check()?;
    #[cfg(any(test, feature = "desktop-test"))]
    let _ = path;
    #[cfg(not(any(test, feature = "desktop-test")))]
    {
        #[cfg(target_os = "macos")]
        let mut child = std::process::Command::new("/usr/bin/open")
            .arg(path)
            .spawn()?;
        #[cfg(windows)]
        let mut child = std::process::Command::new(
            PathBuf::from(std::env::var_os("SystemRoot").ok_or(Error::Conflict)?)
                .join("explorer.exe"),
        )
        .arg(
            path.to_str()
                .ok_or(Error::Conflict)?
                .trim_start_matches(r"\\?\"),
        )
        .spawn()?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
    Ok(())
}
fn os() -> [u32; 3] {
    static VERSION: std::sync::LazyLock<[u32; 3]> =
        std::sync::LazyLock::new(platform::preflight::os_version);
    *VERSION
}
fn verify_pilot(base: &Path, entry: &str) -> Result<()> {
    if !catalog::build::relative(entry)
        || !platform::trust::architecture(&fs::read(base.join(entry))?)
    {
        return Err(Error::Conflict);
    }
    #[cfg(target_os = "macos")]
    if !std::process::Command::new("/usr/bin/codesign")
        .args(["--verify", "--strict"])
        .arg(base)
        .output()?
        .status
        .success()
    {
        return Err(Error::Conflict);
    }
    Ok(())
}
impl Session {
    fn emit(&mut self) {
        self.notify(Kind::LibraryChanged, Value::Null);
    }
    fn progress(&mut self) {
        if let Ok(items) = Queue::Managed(&self.db, operation_name).snapshot() {
            self.notify(Kind::OperationChanged, Value::Array(items));
        }
    }
    fn notify(&mut self, kind: Kind, payload: Value) {
        Self::send(&self.db, &mut self.events, kind, payload);
    }
    fn send(db: &Store, events: &mut Events, kind: Kind, payload: Value) {
        events.emit(
            || {
                db.conn()
                    .query_row("SELECT revision FROM library", [], |r| r.get::<_, i64>(0))
                    .unwrap_or_default() as u64
            },
            kind,
            payload,
        );
    }
    fn pick(&mut self, path: &Path) -> Result<Value> {
        let r = Root::portable(path)?;
        let path = r.check()?;
        if !matches!(
            path.strip_prefix(&self.profile)
                .ok()
                .and_then(|p| p.to_str()),
            Some("Library" | "Alternate")
        ) {
            return Err(Error::Conflict);
        }
        let id: String = self.db.conn().query_row(
            "SELECT id FROM roots WHERE base=?",
            [path.to_str().ok_or(Error::Conflict)?],
            |r| r.get(0),
        )?;
        self.location(Some(id.parse().map_err(|_| Error::Conflict)?))?;
        Ok(json!({"rootId":id,"path":self.display_path(path)?}))
    }
    // Never send private temporary paths or OS user names to the display.
    // Authority continues to use native root IDs and absolute paths.
    fn display_path(&self, path: &Path) -> Result<PathBuf> {
        Ok(path
            .strip_prefix(&self.profile)
            .map_err(|_| Error::Conflict)?
            .to_owned())
    }
    fn location(&self, id: Option<Uuid>) -> Result<Root> {
        let r = self.db.location(id, OWNER)?;
        if !["Library", "Alternate"]
            .iter()
            .any(|n| r.check().is_ok_and(|p| p == self.profile.join(n)))
        {
            return Err(Error::Conflict);
        }
        Ok(r)
    }
    // Only a ready, installed fixture may reveal a folder. Never open a bundle.
    fn component_folder(&self, id: &str, component: &str) -> Result<Root> {
        let expected = match (id, component) {
            ("fixture-gain", "vst3") => "Plugins/Gain.vst3",
            ("fixture-gain", "presets") => "Content/Gain-presets",
            ("fixture-gain", "docs") => "Content/Gain-docs",
            ("fixture-gain", "portable") if cfg!(windows) => "Gain-bin",
            ("fixture-gain", "portable") => "Gain.app",
            _ => return Err(Error::Conflict),
        };
        let (root,dest):(String,String)=self.db.conn().query_row(
        "SELECT c.root,c.destination FROM components c JOIN installations i ON c.generation=i.generation WHERE i.product=? AND c.component=? AND i.health='ready'",
        params![id,component],|r|Ok((r.get(0)?,r.get(1)?)))?;
        if dest != expected {
            return Err(Error::Conflict);
        }
        let root = self.location(Some(root.parse().map_err(|_| Error::Conflict)?))?;
        let component_path = root.check()?.join(expected);
        let installed = Root::portable(&component_path)?;
        if installed.check()? != component_path {
            return Err(Error::Conflict);
        }
        if matches!(component, "vst3" | "portable") {
            let parent = component_path.parent().ok_or(Error::Conflict)?;
            let folder = Root::portable(parent)?;
            if folder.check()? != parent {
                return Err(Error::Conflict);
            }
            Ok(folder)
        } else {
            Ok(installed)
        }
    }
    fn launch(&self, id: &str, component: &str) -> Result<std::process::Child> {
        let (root,dest,entry,tree,digest):(String,String,String,String,String)=self.db.conn().query_row("SELECT root,destination,entry,tree_digest,build_digest FROM components c JOIN installations i ON c.generation=i.generation WHERE i.product=? AND c.component=? AND i.health='ready'",params![id,component],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
        if !catalog::build::safe_name(&dest)
            || !self
                .manifest
                .as_object()
                .ok_or(Error::Conflict)?
                .values()
                .any(|v| v["archiveSha256"] == digest)
        {
            return Err(Error::Conflict);
        }
        let r = self.location(Some(root.parse().map_err(|_| Error::Conflict)?))?;
        let path = r.check()?.join(dest);
        if manager::transaction::observe(&path)?.as_ref() != Some(&tree)
            && !manager::verify::generation(
                &self.db,
                &r,
                &manager::backup::get(&self.db, id, false)?
                    .ok_or(Error::Conflict)?
                    .id
                    .to_string(),
            )?
            .healthy()
        {
            return Err(Error::Conflict);
        }
        verify_pilot(&path, &entry)?;
        Ok(platform::launch::launch(&path, &entry)?)
    }
}
fn caller(window: &WebviewWindow) -> std::result::Result<(), Failure> {
    if window.label() != "main" || !window.url().is_ok_and(|u| crate::local(&u)) {
        return Err(fail(Code::AccessDenied));
    }
    Ok(())
}
#[tauri::command]
pub async fn dispatch(
    window: WebviewWindow,
    desktop: State<'_, Desktop>,
    request: Request,
) -> Reply {
    caller(&window)?;
    let catalog = matches!(request, Request::CatalogSnapshot {});
    let mut response = desktop.handle(request).await?;
    if catalog {
        use tauri::Manager;
        response["launcherVersion"] = json!(window.app_handle().package_info().version.to_string());
    }
    Ok(response)
}
#[tauri::command]
pub async fn subscribe(
    window: WebviewWindow,
    desktop: State<'_, Desktop>,
    channel: Channel<Event<Value>>,
) -> std::result::Result<(), Failure> {
    caller(&window)?;
    let mut s = desktop.session.lock().await;
    s.events.subscribe(channel);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    async fn call(d: &Desktop, r: Value) -> Reply {
        d.handle(serde_json::from_value(r).unwrap()).await
    }
    #[tokio::test]
    #[ignore = "requires synthetic launcher vectors"]
    async fn updater_refuses_active_workers_and_refresh() {
        let tmp = tempfile::tempdir().unwrap();
        let d = Desktop::open(tmp.path().canonicalize().unwrap()).unwrap();
        let offer = call(&d, json!({"command":"checkLauncher"})).await.unwrap();
        let apply = json!({"command":"applyLauncher","updateId":offer["updateId"]});
        // Simulate a paused operation whose transfer worker is still draining.
        let slot = d.slots.acquire().await.unwrap();
        assert!(matches!(
            call(&d, apply.clone()).await.unwrap_err().code,
            Code::Busy
        ));
        drop(slot);
        d.refreshing.store(true, Ordering::SeqCst);
        assert!(matches!(
            call(&d, apply.clone()).await.unwrap_err().code,
            Code::Busy
        ));
        d.refreshing.store(false, Ordering::SeqCst);
        assert_eq!(call(&d, apply).await.unwrap(), "simulated");
    }
    #[tokio::test]
    #[ignore = "requires local fixture archives, no service needed"]
    async fn catalog_snapshot_from_signed_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let desktop = Desktop::open(tmp.path().canonicalize().unwrap()).unwrap();
        let read = json!({"command":"catalogSnapshot"});
        let empty = call(&desktop, read.clone()).await.unwrap();
        assert_eq!(empty["products"], json!([]));
        let raw = fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../artifacts/fixtures/catalog-3.json"),
        )
        .unwrap();
        {
            let mut s = desktop.session.lock().await;
            FEED.promote(&mut s.db, &raw, &[], None, 100).unwrap();
        }
        let pref = json!({"command":"setPreference","productId":"fixture-score","revision":0,"change":{"type":"favorite","value":true}});
        call(&desktop, pref.clone()).await.unwrap();
        assert!(call(&desktop, pref).await.is_err());
        desktop
            .session
            .lock()
            .await
            .db
            .conn()
            .execute_batch("PRAGMA query_only=ON")
            .unwrap();
        let legacy = call(&desktop, json!({"command":"snapshot"})).await.unwrap();
        let view = call(&desktop, read.clone()).await.unwrap();
        assert_eq!(view["revision"], legacy["revision"]);
        assert_eq!(view["products"].as_array().unwrap().len(), 3);
        for (i, row) in legacy["products"].as_array().unwrap().iter().enumerate() {
            assert_eq!(&view["products"][i]["details"], row);
            assert_eq!(view["products"][i]["releases"][0]["action"], "install");
        }
        assert_eq!(call(&desktop, read).await.unwrap(), view);
    }

    #[tokio::test]
    #[ignore = "run with the isolated fixture journey"]
    async fn journey() {
        let id = std::env::var("MG_JOURNEY").unwrap();
        Uuid::parse_str(id.strip_prefix("mg-journey-").unwrap()).unwrap();
        assert_eq!(std::env::var("MG_TEST_PROBE").unwrap(), "1");
        let profile = std::env::temp_dir().canonicalize().unwrap().join(id);
        let phase = std::env::var("MG_PHASE").unwrap();
        if matches!(phase.as_str(), "start" | "override" | "corrupt") {
            fs::create_dir(&profile).unwrap();
        }
        if phase != "independent" {
            let desktop = Desktop::open(profile.clone()).unwrap();
            let refresh = call(&desktop, json!({"command":"refresh"})).await;
            if phase == "start" {
                assert!(refresh.is_err());
                let snap = call(&desktop, json!({"command":"snapshot"})).await.unwrap();
                assert_eq!(snap["status"], "offline");
                assert!(snap["products"].as_array().unwrap().is_empty());
                return;
            }
            if matches!(phase.as_str(), "override" | "corrupt") {
                refresh.unwrap();
                let alternate = profile.join("Alternate");
                let id = desktop.session.lock().await.pick(&alternate).unwrap()["rootId"].clone();
                assert!(desktop.session.lock().await.pick(&profile).is_err());
                let preview=call(&desktop,json!({"command":"preview","productId":"fixture-score","action":"install","selection":{"rootId":id}})).await.unwrap();
                let result=call(&desktop,json!({"command":"confirm","quoteId":preview["quoteId"],"requestId":Uuid::new_v4()})).await;
                assert_eq!(result.is_ok(), phase == "override");
                assert_eq!(
                    alternate.read_dir().unwrap().count() - 2,
                    usize::from(phase == "override")
                );
                assert_eq!(profile.join("Library").read_dir().unwrap().count(), 2);
                println!("Checked {phase} and default library isolation");
                return;
            }
            if phase == "install" {
                refresh.unwrap();
                call(&desktop,json!({"command":"setPreference","productId":"fixture-score","revision":0,"change":{"type":"favorite","value":true}})).await.unwrap();
                for id in ["fixture-score", "fixture-utility"] {
                    let preview = call(
                    &desktop,
                    json!({"command":"preview","productId":id,"action":"install","selection":{}}),
                )
                .await
                .unwrap();
                    let request = json!({"command":"confirm","quoteId":preview["quoteId"],"requestId":Uuid::new_v4()});
                    let receipt = call(&desktop, request.clone()).await.unwrap();
                    assert_eq!(receipt, call(&desktop, request).await.unwrap());
                    println!("{id} installed in two requests");
                }
                assert!(call(&desktop,json!({"command":"preview","productId":"fixture-gain","action":"install","selection":{"scope":"system"}})).await.is_err());
                return;
            }
            if phase == "offline" {
                assert!(refresh.is_err());
                let snap = call(&desktop, json!({"command":"snapshot"})).await.unwrap();
                assert!(snap["lastSuccess"].is_number());
                assert_eq!(snap["status"], "offline");
                assert_eq!(snap["products"][0]["favorite"], true);
                let view = call(&desktop, json!({"command":"catalogSnapshot"}))
                    .await
                    .unwrap();
                assert_eq!(view["revision"], snap["revision"]);
                assert_eq!(view["feeds"][0]["status"], "offline");
                assert_eq!(
                    view["products"].as_array().unwrap().len(),
                    snap["products"].as_array().unwrap().len()
                );
                for (i, row) in snap["products"].as_array().unwrap().iter().enumerate() {
                    assert_eq!(&view["products"][i]["details"], row);
                }
                assert_eq!(
                    call(&desktop, json!({"command":"snapshot"})).await.unwrap(),
                    snap
                );
                let stale=call(&desktop,json!({"command":"setPreference","productId":"fixture-score","revision":0,"change":{"type":"favorite","value":false}})).await;
                assert!(stale.is_err());
                assert_eq!(
                    call(&desktop, json!({"command":"catalogSnapshot"}))
                        .await
                        .unwrap(),
                    view
                );
                for (id, name) in [("fixture-score", "Score"), ("fixture-utility", "Utility")] {
                    call(
                        &desktop,
                        json!({"command":"launch","productId":id,"componentId":"portable"}),
                    )
                    .await
                    .unwrap();
                    let state = profile.join("Library").join(format!(".{name}.state"));
                    for _ in 0..100 {
                        if fs::read_to_string(&state).is_ok_and(|s| s == "1") {
                            break;
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                    }
                    assert_eq!(fs::read_to_string(state).unwrap(), "1");
                }
                // The probes are still alive. An uninstall must wait without
                // terminating either child or changing the installed tree.
                let q=call(&desktop,json!({"command":"preview","action":"uninstall","productId":"fixture-score","selection":{}})).await.unwrap();
                let op = call(
                    &desktop,
                    json!({"command":"confirm","quoteId":q["quoteId"],"requestId":Uuid::new_v4()}),
                )
                .await
                .unwrap();
                let snapshot = call(&desktop, json!({"command":"snapshot"})).await.unwrap();
                assert!(
                    snapshot["operations"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|r| r["id"] == op && r["phase"] == "waiting")
                );
                call(
                    &desktop,
                    json!({"command":"control","operationId":op,"action":"cancel"}),
                )
                .await
                .unwrap();
                println!("Running Score blocked removal without terminating the probe");
                drop(desktop);
            }
        }
        if phase == "independent" {
            for name in ["Score", "Utility"] {
                let base = profile.join("Library").join(format!(".{name}.state"));
                fs::File::create_new(base.with_extension("closed")).unwrap();
                for _ in 0..100 {
                    if base.with_extension("survived").exists() {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                }
                assert!(
                    base.with_extension("survived").exists(),
                    "child did not survive launcher exit"
                );
            }
            for name in ["Score", "Utility"] {
                let binary = if cfg!(windows) {
                    format!("{name}-bin/{name}.exe")
                } else {
                    format!("{name}.app/Contents/MacOS/{name}")
                };
                let out = std::process::Command::new(profile.join("Library").join(binary))
                    .output()
                    .unwrap();
                assert!(out.status.success());
                assert_eq!(
                    String::from_utf8_lossy(&out.stdout).trim(),
                    if name == "Score" {
                        "Score 1.0.0 2"
                    } else {
                        "Utility 1.0.0 0"
                    }
                );
                println!("{name} persisted after library and independent launch");
            }
        }
    }
}

#[cfg(test)]
mod audio_tests {
    use super::*;
    #[test]
    #[ignore = "run with the isolated fixture journey"]
    fn audio_archives() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../artifacts/fixtures");
        let raw = fs::read(base.join("catalog-3.json")).unwrap();
        let snapshot = catalog::VerifiedRoot::verify(&raw, FEED.key_id, FEED.key)
            .unwrap()
            .complete(&[], None)
            .unwrap();
        let temp = tempfile::tempdir().unwrap();
        let mut count = 0;
        for r in snapshot
            .releases
            .iter()
            .filter(|r| r.descriptor.product_id == "fixture-gain")
        {
            assert_eq!(r.descriptor.components.len(), 4);
            for c in &r.descriptor.components {
                let b = c.builds.iter().find(|b| b.target == NATIVE).unwrap();
                let mut file = fs::File::open(base.join(&b.parts[0].asset_name)).unwrap();
                install::verify(&mut file, b).unwrap();
                let (stage, _) = manager::archive::extract(&mut file, b, temp.path()).unwrap();
                let path = stage.path().join(&b.root_name);
                match c.role {
                    catalog::component::Role::Vst3 => {
                        assert_eq!(
                            b.class_ids.as_ref().unwrap(),
                            &["4D47544553544741494E303030303031"]
                        );
                        let bin = if cfg!(windows) {
                            "Contents/x86_64-win/Gain.vst3"
                        } else {
                            "Contents/MacOS/Gain"
                        };
                        verify_pilot(&path, bin).unwrap();
                    }
                    catalog::component::Role::Portable => {
                        verify_pilot(&path, b.entry.as_deref().unwrap()).unwrap()
                    }
                    catalog::component::Role::Presets => {
                        let preset: Value =
                            serde_json::from_slice(&fs::read(path.join("Half.json")).unwrap())
                                .unwrap();
                        assert_eq!(preset["gain"], 0.5);
                        assert_eq!(preset["version"], r.descriptor.version);
                    }
                    catalog::component::Role::Docs => assert!(
                        fs::read_to_string(path.join("Guide.txt"))
                            .unwrap()
                            .contains(&r.descriptor.version)
                    ),
                }
                count += 1;
            }
        }
        assert_eq!(count, 12);
        assert_eq!(temp.path().read_dir().unwrap().count(), 0);
        println!("Verified 12 isolated audio archives, no host installation");
    }
}

#[cfg(test)]
impl Desktop {
    pub(super) async fn limit_space(&self, bytes: Option<u64>) {
        self.session.lock().await.available_bytes = bytes;
    }
}

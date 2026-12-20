use crate::{fixtures, protocol::*};
use catalog::{Registration, Release, Snapshot as Catalog, build::Build};
use manager::{
    authorize::{Authority, Binding},
    install,
    library::{self, Feed},
    operation::{Phase, Receipt},
    resolve,
    store::{Error, Result, Store},
};
use platform::{
    preflight::{NATIVE, Space},
    roots::Root,
};
use provider::download::fixtures::{Loopback, root};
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
    session: Mutex<Session>,
    refreshing: AtomicBool,
}
struct Session {
    db: Store,
    profile: PathBuf,
    manifest: Value,
    authority: Authority,
    sequence: u64,
    channel: Option<Channel<Event<()>>>,
}
impl Desktop {
    pub fn open(profile: PathBuf) -> Result<Self> {
        let manifest: Value = serde_json::from_slice(&fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../artifacts/fixtures/manifest.json"),
        )?)
        .map_err(|_| Error::Conflict)?;
        let mut db = Store::open(&profile.join("library.db"))?;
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
        let pending=db.conn().prepare("SELECT id FROM operations WHERE phase IN ('prepared','replacing','checking','committed','recovering')")?.query_map([],|r|r.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        for op in pending {
            let _ = manager::recovery::reconcile(&mut db, &op, OWNER, || Ok(()));
        }
        db.conn().execute("UPDATE operations SET phase='failed',error='interrupted' WHERE phase IN ('queued','downloading','verifying','staging')",[])?;
        Ok(Self {
            session: Mutex::new(Session {
                db,
                profile,
                manifest,
                authority: Authority::default(),
                sequence: 0,
                channel: None,
            }),
            refreshing: AtomicBool::new(false),
        })
    }
    async fn refresh(&self) -> Reply {
        if self.refreshing.swap(true, Ordering::SeqCst) {
            return Ok(json!("refresh"));
        }
        let input = root().await;
        self.refreshing.store(false, Ordering::SeqCst);
        let mut s = self.session.lock().await;
        let result = match input {
            Ok(bytes) => FEED
                .promote(&mut s.db, &bytes, &[], None, now() as i64)
                .map(|_| json!("refresh"))
                .map_err(|_| fail(Code::IntegrityFailure)),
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
        result
    }
    pub async fn handle(&self, request: Request) -> Reply {
        match request {
            Request::Refresh {} => self.refresh().await,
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
                let cached = FEED.cached(&s.db).ok().flatten();
                let items = library::items(&s.db, cached.as_ref(), os())?;
                match request {
                    Request::Snapshot {} => {
                        let (revision, status, last): (i64, String, Option<i64>) =
                            s.db.conn()
                                .query_row(
                                    "SELECT revision,status,last_success FROM library",
                                    [],
                                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                                )
                                .map_err(Error::from)?;
                        let folder = s
                            .location(None)
                            .ok()
                            .and_then(|r| r.check().ok().map(|p| p.to_owned()));
                        Ok(
                            json!({"profile":"Isolated test profile","revision":revision,"status":status,"lastSuccess":last,"products":items,"folder":folder,"operations":[]}),
                        )
                    }
                    Request::Details { product_id } => Ok(json!(
                        items
                            .iter()
                            .find(|p| p.id == product_id.0)
                            .ok_or(Error::Conflict)?
                    )),
                    Request::SetPreference {
                        product_id,
                        revision,
                        change: manager::preferences::Change::Favorite(value),
                    } => {
                        if !items.iter().any(|p| p.id == product_id.0) {
                            return Err(fail(Code::Unsupported));
                        }
                        let pref = s.db.change(
                            &product_id.0,
                            revision,
                            manager::preferences::Change::Favorite(value),
                        )?;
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
                        action: Action::Install,
                        selection,
                    } => {
                        if selection.components.is_some()
                            || selection.scope.is_some()
                            || selection.release_id.is_some()
                        {
                            return Err(fail(Code::Unsupported));
                        }
                        let catalog = cached.as_ref().ok_or(Error::Conflict)?;
                        let (binding, _, build, _) =
                            s.plan(catalog, &product_id.0, selection.root_id)?;
                        let quote = s
                            .authority
                            .preview("main", &binding, now())
                            .map_err(|_| fail(Code::StaleQuote))?;
                        Ok(
                            json!({"quoteId":quote,"bytes":build.archive_bytes,"peak":resolve::peak(build),"destination":binding.destinations[0],"components":binding.closure,"elevation":false}),
                        )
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
    async fn confirm(&self, quote: Uuid, request: Uuid) -> Reply {
        let mut s = self.session.lock().await;
        if let Some((q, op)) =
            s.db.conn()
                .query_row(
                    "SELECT quote,id FROM operations WHERE request=?",
                    [request.to_string()],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                )
                .optional()
                .map_err(Error::from)?
        {
            return if q == quote.to_string() {
                Ok(json!(op))
            } else {
                Err(fail(Code::StaleQuote))
            };
        }
        let old = s
            .authority
            .binding(quote)
            .cloned()
            .ok_or_else(|| fail(Code::StaleQuote))?;
        let catalog = FEED.cached(&s.db)?.ok_or(Error::Conflict)?;
        let (binding, release, build, root) = s.plan(&catalog, &old.product, Some(old.roots[0]))?;
        let op = s
            .authority
            .confirm("main", quote, request, &binding, now(), true)
            .map_err(|_| fail(Code::StaleQuote))?;
        let result = s.db.enqueue(&Receipt {
            request,
            quote,
            operation: op,
            product: &old.product,
            action: "install",
            source: None,
            target: None,
            selection: "[\"portable\"]",
            automatic: false,
            policy_revision: old.policy,
            sequence: old.sequence as i64,
            retry_of: None,
        });
        if let Err(e) = result {
            s.authority.finish(op);
            return Err(e.into());
        }
        s.db.advance(&op.to_string(), Phase::Queued, Phase::Downloading)?;
        drop(s);
        let registration = Registration::from_product(
            catalog
                .root
                .data
                .products
                .iter()
                .find(|p| p.id == old.product)
                .ok_or(Error::Conflict)?,
        )
        .map_err(|_| fail(Code::IntegrityFailure))?;
        let download = install::download(&Loopback, &registration, release, build, &root).await;
        let mut s = self.session.lock().await;
        let result = (|| -> Result<()> {
            let mut file = download?;
            let latest = FEED.cached(&s.db)?.ok_or(Error::Conflict)?;
            if s.plan(&latest, &old.product, Some(old.roots[0]))?.0 != binding {
                return Err(Error::Conflict);
            }
            let job = install::Portable {
                snapshot: &latest,
                release,
                build,
                root: &root,
                operation: op,
                owner: OWNER,
            };
            job.commit(&mut s.db, &mut file, verify_pilot)
        })();
        s.authority.finish(op);
        if result.is_err() {
            s.db.conn().execute("UPDATE operations SET phase='failed',error='verification' WHERE id=? AND phase IN ('queued','downloading','verifying','staging')",[op.to_string()]).map_err(Error::from)?;
        }
        s.emit();
        result
            .map(|_| json!(op))
            .map_err(|_| fail(Code::IntegrityFailure))
    }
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
        if let Some(channel) = &self.channel {
            self.sequence += 1;
            let revision = self
                .db
                .conn()
                .query_row("SELECT revision FROM library", [], |r| r.get::<_, i64>(0))
                .unwrap_or_default() as u64;
            let _ = channel.send(Event {
                sequence: self.sequence,
                revision,
                kind: Kind::LibraryChanged,
                payload: (),
            });
        }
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
        Ok(json!({"rootId":id,"path":path}))
    }
    fn location(&self, id: Option<Uuid>) -> Result<Root> {
        let r = self.db.location(id, OWNER)?;
        if !r.check()?.starts_with(&self.profile) {
            return Err(Error::Conflict);
        }
        Ok(r)
    }
    fn plan<'a>(
        &self,
        catalog: &'a Catalog,
        id: &str,
        location: Option<Uuid>,
    ) -> Result<(Binding, &'a Release, &'a Build, Root)> {
        if self
            .db
            .conn()
            .prepare("SELECT 1 FROM installations WHERE product=?")?
            .exists([id])?
        {
            return Err(Error::Conflict);
        }
        let root = self.location(location)?;
        let release = catalog
            .releases
            .iter()
            .find(|r| {
                r.descriptor.product_id == id
                    && !catalog.root.denied.blocks(id, r.version, NATIVE)
                    && resolve::resolve(r, None, NATIVE, os()).is_ok()
            })
            .ok_or(Error::Conflict)?;
        let parts = resolve::resolve(release, None, NATIVE, os()).map_err(|_| Error::Conflict)?;
        let [(component, b)] = parts.as_slice() else {
            return Err(Error::Conflict);
        };
        if component.role != catalog::component::Role::Portable
            || b.parts.len() != 1
            || self.manifest[&b.parts[0].asset_name]["archiveSha256"].as_str()
                != Some(&b.archive_sha256)
        {
            return Err(Error::Conflict);
        }
        let dest = root.check()?.join(&b.root_name);
        if dest.try_exists()? {
            return Err(Error::Conflict);
        }
        tempfile::tempfile_in(root.check()?)?;
        let mut space = Space::default();
        space.add(
            root.identity().0,
            [resolve::peak(b).ok_or(Error::Conflict)?, 0, 0, 0, 0],
        )?;
        space.check(&root)?;
        let binding = Binding {
            product: id.into(),
            action: "install".into(),
            source: None,
            release: release.listing.release_id,
            closure: vec![component.id.clone()],
            digests: vec![release.digest.clone(), b.archive_sha256.clone()],
            roots: vec![root.id()],
            destinations: vec![dest],
            policy: self.db.preference(id)?.revision,
            sequence: catalog.root.data.sequence,
        };
        Ok((binding, release, b, root))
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
        if manager::transaction::observe(&path)?.as_ref() != Some(&tree) {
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
    desktop.handle(request).await
}
#[tauri::command]
pub async fn subscribe(
    window: WebviewWindow,
    desktop: State<'_, Desktop>,
    channel: Channel<Event<()>>,
) -> std::result::Result<(), Failure> {
    caller(&window)?;
    let mut s = desktop.session.lock().await;
    s.sequence = 0;
    s.channel = Some(channel);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    async fn call(d: &Desktop, r: Value) -> Reply {
        d.handle(serde_json::from_value(r).unwrap()).await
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
                    alternate.read_dir().unwrap().count(),
                    usize::from(phase == "override")
                );
                assert_eq!(profile.join("Library").read_dir().unwrap().count(), 0);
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
                assert!(call(&desktop,json!({"command":"preview","productId":"fixture-gain","action":"install","selection":{}})).await.is_err());
                return;
            }
            if phase == "offline" {
                assert!(refresh.is_err());
                let snap = call(&desktop, json!({"command":"snapshot"})).await.unwrap();
                assert!(snap["lastSuccess"].is_number());
                assert_eq!(snap["status"], "offline");
                assert_eq!(snap["products"][0]["favorite"], true);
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

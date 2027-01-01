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
// Both portable categories share the signed games feed and stable storage IDs.
#[derive(Default, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
enum PortableCategory {
    #[default]
    Game,
    Application,
}
#[derive(Deserialize)]
struct Game {
    #[serde(default)]
    category: PortableCategory,
    #[serde(default)]
    connect: Value,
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
            return Err("Invalid portable product".into());
        }
        if matches!(g.category, PortableCategory::Application) {
            g.connect = Value::Null;
        }
        g.versions.append(&mut g.platform_versions);
        let mut versions = std::collections::HashSet::new();
        for r in &mut g.versions {
            let v = r.version()?;
            r.beta |= !v.pre.is_empty();
            if !versions.insert(v) {
                return Err("Duplicate release version".into());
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
            .ok_or("Unknown portable product")?)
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
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum Request {
    Refresh {},
    GameSetting {
        id: String,
        setting: GameSetting,
        enabled: bool,
    },
    Opt {
        id: String,
        enabled: bool,
    },
    Play {
        id: String,
    },
    Uninstall {
        id: String,
        tag: String,
    },
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GameSetting {
    Auto,
    Pin,
}
mod connect;
mod games;
mod jobs;
mod maintenance;
use std::sync::{Arc, Weak};
use tokio::sync::{Mutex, RwLock, Semaphore};
mod storage;
pub struct Library {
    online: std::sync::Mutex<connect::State>,
    #[cfg(test)]
    rehearsal: Option<jobs::Rehearsal>,
    plugin_cache: Mutex<Option<(String, Value)>>,
    plugin_epoch: std::sync::atomic::AtomicU64,
    activation: Mutex<()>,
    barrier: RwLock<()>,
    slots: Semaphore,
    writers: Mutex<std::collections::HashMap<String, Weak<Mutex<()>>>>,
    root: PathBuf,
    db: tokio::sync::Mutex<Connection>,
    _lock: storage::Lock,
    changes: tokio::sync::Mutex<Changes>,
}
impl Library {
    pub fn new(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root)?;
        let root = root.canonicalize()?;
        let (db, lock) = storage::open(&root)?;
        jobs::restart(&db, &root)?;
        let library = Self {
            online: Default::default(),
            #[cfg(test)]
            rehearsal: None,
            plugin_cache: Default::default(),
            plugin_epoch: Default::default(),
            activation: Default::default(),
            barrier: Default::default(),
            slots: Semaphore::new(manager::queue::TRANSFER_SLOTS as usize),
            writers: Default::default(),
            root,
            db: tokio::sync::Mutex::new(db),
            _lock: lock,
            changes: Default::default(),
        };
        {
            let db = library.db.try_lock()?;
            let pending = db
                .prepare("SELECT product FROM mg_game_cleanup")?
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for id in pending {
                // Keep blocked journals intact and unrelated products usable.
                let _ = library.recover_game(&db, &id);
            }
        }
        Ok(library)
    }
    async fn handle(&self, req: Request) -> Result<Value> {
        let mut buf = vec![];
        if matches!(req, Request::Refresh {}) {
            download(URL, 24 << 20, &mut buf).await?;
        }
        let guard = self.db.lock().await;
        let db = &*guard;
        if let Request::Uninstall { id, .. }
        | Request::Play { id }
        | Request::GameSetting { id, .. }
        | Request::Opt { id, .. } = &req
        {
            check_replacement(db, id)?;
        }
        let (raw, mut data) = Self::cached(db)?;
        match req {
            Request::Refresh {} => {
                let next = verify(&buf)?;
                if next.sequence < data.sequence || (next.sequence == data.sequence && raw != buf) {
                    return Err("Catalog rollback rejected".into());
                }
                let tx = db.unchecked_transaction()?;
                tx.execute("REPLACE INTO feed VALUES (1,?)", [&buf])?;
                maintenance::refreshed(&tx, 1)?;
                tx.commit()?;
                self.online
                    .lock()
                    .unwrap()
                    .bind(connect::endpoint(&next), &self.root);
                data = next;
            }
            Request::GameSetting {
                id,
                setting,
                enabled,
            } => {
                games::set_policy(db, &id, setting, enabled)?;
                jobs::collect(db, &self.root)?;
                self.changes.lock().await.game_notes.remove(&id);
            }
            Request::Opt { id, enabled } => {
                data.game(&id)?;
                db.execute("REPLACE INTO opts VALUES (?,?)", params![id, enabled])?;
            }
            Request::Play { id } => {
                let b = installed(db, &id)?.ok_or("Install the product first")?;
                let bundle = self.check(&b)?;
                let mut child = platform::launch::launch(&bundle, b.entry.as_ref().unwrap())?;
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            Request::Uninstall { id, tag } => {
                self.recover_game(db, &id)?;
                let b = installed(db, &id)?.ok_or("Product not installed")?;
                if current(db, &id)?.as_deref() != Some(&tag) {
                    return Err("Installed version changed".into());
                }
                Self::check_outgoing(&self.root, &b)?;
                self.remove_game(db, &id, &b)?;
                self.changes.lock().await.game_notes.remove(&id);
            }
        }
        self.describe(&guard, data)
    }
    fn cached(db: &Connection) -> Result<(Vec<u8>, Catalog)> {
        let raw: Vec<u8> = db
            .query_row("SELECT snapshot FROM feed WHERE id=1", [], |r| r.get(0))
            .optional()?
            .unwrap_or_default();
        let data = if raw.is_empty() {
            Catalog {
                sequence: 0,
                games: vec![],
            }
        } else {
            verify(&raw)?
        };
        Ok((raw, data))
    }
    fn describe(&self, db: &Connection, mut data: Catalog) -> Result<Value> {
        let online = connect::endpoint(&data);
        let mut games = vec![];
        let mut q = db.prepare("SELECT id,receipt FROM installed")?;
        for row in q.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
        })? {
            let (id, receipt) = row?;
            if !data.games.iter().any(|g| g.id == id)
                && let Some(mut game) = verify(&receipt)?.games.into_iter().find(|g| g.id == id)
            {
                game.versions.clear();
                game.connect = Value::Null;
                data.games.push(game);
            }
        }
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
                json!({"id":g.id,"category":g.category,"title":g.name,"description":g.description,"genre":g.genre,
       "connect":connect::configured(&g.id, &g.connect, online.as_deref()) && connect::eligible(&g.id,current(db,&g.id)?.as_deref()),
       "os":OS_NAME,"policy":games::policy(db,&g.id)?,"installed":current(db,&g.id)?,"enabled":enabled(db,&g.id)?,"versions":versions}),
            );
        }
        Ok(json!({"games":games,"sequence":data.sequence}))
    }
    fn check(&self, b: &Build) -> Result<PathBuf> {
        Self::check_game(&self.root, b)
    }
    fn check_game(root: &Path, b: &Build) -> Result<PathBuf> {
        Ok(Self::check_game_at(root.join(&b.archive_sha256), b)?.0)
    }
    fn check_outgoing(root: &Path, b: &Build) -> Result<()> {
        let (_, tree) = Self::check_game_at(root.join(&b.archive_sha256), b)?;
        if let Some(path) = tree.extra {
            return Err(format!(
                "Unexpected installation folder at {}. Move it outside the installation and retry.",
                path.display()
            )
            .into());
        }
        Ok(())
    }
    fn check_game_at(dir: PathBuf, b: &Build) -> Result<(PathBuf, VerifiedTree)> {
        let bundle = dir.join(&b.root_name);
        let exe = bundle.join(b.entry.as_ref().unwrap());
        platform::launch::ensure_idle(&[exe.canonicalize()?])
            .map_err(|_| "Close the running program first")?;
        let raw = fs::read(dir.join("inventory.json"))?;
        if catalog::sha(&raw) != b.inventory_sha256 || dir.canonicalize()? != dir {
            return Err("Invalid installed inventory".into());
        }
        let tree = Self::verify_tree(&dir, b, &raw, false)?;
        Ok((bundle, tree))
    }
    fn verify_tree(dir: &Path, b: &Build, raw: &[u8], partial: bool) -> Result<VerifiedTree> {
        if catalog::sha(raw) != b.inventory_sha256 {
            return Err("Invalid cleanup inventory".into());
        }
        let list: Inventory = serde_json::from_slice(raw)?;
        let mut expected = std::collections::HashMap::new();
        expected.insert(dir.join("inventory.json"), b.inventory_sha256.clone());
        for item in list.entries {
            expected.insert(
                dir.join(item.path),
                item.sha256.ok_or("Unexpected package entry")?,
            );
        }
        let parents: std::collections::HashSet<_> = expected
            .keys()
            .flat_map(|p| p.ancestors().skip(1))
            .map(Path::to_owned)
            .collect();
        let mut tree = VerifiedTree::default();
        let mut stack = vec![dir.to_owned()];
        while let Some(folder) = stack.pop() {
            tree.folders.push(folder.clone());
            for child in folder.read_dir()? {
                let path = child?.path();
                if path.symlink_metadata()?.is_symlink() || path.canonicalize()? != path {
                    return Err(format!(
                        "Unexpected link at {}. Move it outside the installation and retry.",
                        path.display()
                    )
                    .into());
                }
                if path.is_dir() {
                    if tree.extra.is_none() && !parents.contains(&path) {
                        // Still walk the subtree. Only empty extra folders are benign.
                        tree.extra = Some(path.clone());
                    }
                    stack.push(path);
                } else if !path.is_file()
                    || expected.remove(&path) != Some(hash(&mut File::open(&path)?)?)
                {
                    return Err(format!(
                        "Changed or additional installed file at {}. Back it up before continuing.",
                        path.display()
                    )
                    .into());
                } else {
                    tree.files.push(path);
                }
            }
        }
        if !partial && !expected.is_empty() {
            return Err("Missing installed files".into());
        }
        Ok(tree)
    }
}

#[derive(Default)]
struct VerifiedTree {
    files: Vec<PathBuf>,
    folders: Vec<PathBuf>,
    extra: Option<PathBuf>,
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
fn check_replacement(db: &Connection, id: &str) -> Result<()> {
    if db
        .prepare(
            "SELECT 1 FROM mg_operations o LEFT JOIN mg_jobs j ON j.operation=o.id
         WHERE product=? AND phase='prepared' AND (state='replacing' OR j.operation IS NULL)",
        )?
        .exists([format!("games:{id}")])?
    {
        return Err("Replacement pending. Reopen the launcher to recover.".into());
    }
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
fn installed_game(db: &Connection, id: &str) -> Result<Option<(Version, Build)>> {
    let Some((tag, bytes)) = db
        .query_row("SELECT tag,receipt FROM installed WHERE id=?", [id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
        })
        .optional()?
    else {
        return Ok(None);
    };
    let receipt = verify(&bytes)?;
    let release = receipt.game(id)?.release(&tag)?;
    Ok(Some((release.version()?, release.build()?.clone())))
}
fn installed(db: &Connection, id: &str) -> Result<Option<Build>> {
    Ok(installed_game(db, id)?.map(|(_, build)| build))
}
#[derive(Debug)]
struct DownloadError(provider::http::Failure);
impl std::fmt::Display for DownloadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Download failed ({:?})", self.0)
    }
}
impl std::error::Error for DownloadError {}

fn refresh_failed(
    db: &Connection,
    id: i64,
    error: &(dyn std::error::Error + 'static),
) -> Result<()> {
    let server = match error.downcast_ref::<DownloadError>() {
        Some(DownloadError(provider::http::Failure::Throttled(seconds))) => *seconds,
        _ => 0,
    };
    let failures: u32 = db
        .query_row("SELECT failures FROM mg_feeds WHERE id=?", [id], |r| {
            r.get(0)
        })
        .optional()?
        .unwrap_or_default();
    let delay = (60u64 << failures.min(9)).min(6 * 3600).max(server);
    let retry = jobs::now().saturating_add(delay.min(i64::MAX as u64) as i64);
    db.execute("INSERT INTO mg_feeds(id,retry,failures) VALUES(?,?,1) ON CONFLICT(id) DO UPDATE SET retry=max(coalesce(retry,0),excluded.retry),failures=min(9,failures+1)",params![id,retry])?;
    Ok(())
}

async fn download(url: &str, limit: u64, out: &mut (dyn std::io::Write + Send)) -> Result<()> {
    let net = Http::new(HOST).map_err(|_| "Network unavailable")?;
    net.transfer(url.parse()?, limit, &AtomicBool::new(false), out)
        .await
        .map_err(DownloadError)?;
    Ok(())
}
mod plugins;
mod updates;

use crate::protocol::{Event, Events, Kind};
use tauri::ipc::Channel;

#[derive(Default)]
struct Changes {
    revision: u64,
    events: Events,
    game_warning: Option<String>,
    plugin_warning: Option<String>,
    batch_ids: Vec<String>,
    game_notes: std::collections::HashMap<String, String>,
    plugin_notes: std::collections::HashMap<String, String>,
}

impl Changes {
    fn invalidate(&mut self) {
        self.revision += 1;
        self.events
            .emit(|| self.revision, Kind::LibraryChanged, Value::Null);
    }
}

impl Library {
    async fn control(&self, id: String, action: &str) -> Result<Option<jobs::Attempt>> {
        let db = self.db.lock().await;
        if action == "retry"
            && let Some(row) = manager::queue::Queue::Live(&db)
                .snapshot()?
                .into_iter()
                .find(|r| r["id"] == id && r["phase"] == "recovering")
        {
            let product = row["productId"]
                .as_str()
                .ok_or("Missing recovery product")?;
            self.recover_product(&db, product)?;
            return Ok(None);
        }
        jobs::control(&db, &self.root, id, action)
    }

    pub(super) fn recover_product(&self, db: &Connection, product: &str) -> Result<()> {
        if let Some(id) = product.strip_prefix("games:") {
            self.recover_game(db, id)?;
        } else if let Some(id) = product.strip_prefix("plugins:") {
            self.invalidate_plugins();
            plugins::retry_recovery(db, &self.root, id)?;
        } else {
            return Err("Unknown recovery product".into());
        }
        jobs::collect(db, &self.root)
    }

    async fn catalog_snapshot(&self) -> Value {
        let (db, mut plugins) = self.plugin_snapshot().await;
        let cached = Self::cached(&db);
        let account = {
            let mut state = self.online.lock().unwrap();
            state.bind(
                cached
                    .as_ref()
                    .ok()
                    .and_then(|(_, data)| connect::endpoint(data)),
                &self.root,
            );
            state.view()
        };
        let mut games = cached
            .and_then(|(_, data)| self.describe(&db, data))
            .map_err(|e| e.to_string());
        let changes = self.changes.lock().await;
        for (source, result, notes) in [
            ("games", &mut games, &changes.game_notes),
            ("plugins", &mut plugins, &changes.plugin_notes),
        ] {
            let Ok(data) = result else { continue };
            let Some(rows) = data[source].as_array_mut() else {
                continue;
            };
            for row in rows {
                if let Some(note) = row["id"].as_str().and_then(|id| notes.get(id)) {
                    row["note"] = json!(note);
                }
            }
        }
        let mut view = crate::catalog_view::live(changes.revision, games, plugins);
        match manager::queue::Queue::Live(&db).snapshot() {
            Ok(items) => view.operations = items,
            Err(_) => view.feeds[0].warning = Some("Operation history unavailable".into()),
        }
        for feed in &mut view.feeds {
            if let Ok((last, retry)) = db.query_row(
                "SELECT success,retry FROM mg_feeds WHERE id=?",
                [if feed.source == "games" { 1 } else { 2 }],
                |r| Ok((r.get(0)?, r.get(1)?)),
            ) {
                feed.last_success = last;
                feed.retry_at = retry;
            }
            if feed.warning.is_none() {
                feed.warning = if feed.source == "games" {
                    changes.game_warning.clone()
                } else {
                    changes.plugin_warning.clone()
                };
            }
        }
        let mut snapshot = json!(view);
        snapshot["account"] = account;
        // Batch receipts must outlive the ten-entry Downloads history.
        if !changes.batch_ids.is_empty() {
            let mut outcomes = serde_json::Map::new();
            if let Ok(mut q) = db.prepare("SELECT phase FROM mg_operations WHERE id=?") {
                for id in &changes.batch_ids {
                    if let Ok(phase) = q.query_row([id], |r| r.get::<_, String>(0)) {
                        outcomes.insert(id.clone(), json!(phase));
                    }
                }
            }
            snapshot["batchOutcomes"] = Value::Object(outcomes);
        }
        if let Some(products) = snapshot["products"].as_array_mut() {
            for p in products {
                if let Some(id) = p["id"].as_str()
                    && let Ok(review) = jobs::review(&db, id)
                {
                    p["review"] = json!(review);
                    if let Err(e) = maintenance::decorate(&db, p) {
                        p["reason"] = json!(e.to_string());
                    }
                }
            }
        }
        snapshot
    }
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "camelCase", deny_unknown_fields)]
pub enum Read {
    CatalogSnapshot {},
    Maintain {
        product: String,
        action: maintenance::Action,
        digest: String,
        review: String,
    },
    Batch {
        entries: Vec<jobs::BatchEntry>,
    },
    #[serde(rename_all = "camelCase")]
    Enqueue {
        request_id: uuid::Uuid,
        product: String,
        tag: String,
        digest: String,
        review: String,
        consent: bool,
    },
    #[serde(rename_all = "camelCase")]
    Control {
        operation_id: uuid::Uuid,
        action: String,
    },
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Message {
    Connect(connect::Action),
    Read(Read),
    Plugins(plugins::Action),
    Launcher(updates::Action),
    Games(Request),
}

fn caller(window: &tauri::WebviewWindow) -> std::result::Result<(), String> {
    if window.label() != "main" || !window.url().is_ok_and(|u| crate::local(&u)) {
        return Err("Access denied".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn subscribe(
    window: tauri::WebviewWindow,
    library: tauri::State<'_, Arc<Library>>,
    channel: Channel<Event<Value>>,
) -> std::result::Result<(), String> {
    caller(&window)?;
    let mut changes = library.changes.lock().await;
    changes.events.subscribe(channel);
    Ok(())
}

#[tauri::command]
pub async fn dispatch(
    window: tauri::WebviewWindow,
    library: tauri::State<'_, Arc<Library>>,
    request: Message,
) -> std::result::Result<Value, String> {
    caller(&window)?;
    if let Message::Connect(action) = request {
        let reply = library.connect(action).await.map_err(|e| e.to_string())?;
        if matches!(
            reply["status"].as_str(),
            Some("ready" | "expired" | "signedOut" | "unavailable" | "started")
        ) {
            library.changed().await;
        }
        return Ok(reply);
    }
    if let Message::Launcher(action) = request {
        return updates::handle(&window, &library, action)
            .await
            .map_err(|e| e.to_string());
    }
    if matches!(request, Message::Read(Read::CatalogSnapshot {})) {
        use tauri::Manager;
        let mut response = library.catalog_snapshot().await;
        response["launcherVersion"] = json!(window.app_handle().package_info().version.to_string());
        return Ok(response);
    }
    let _guard = library
        .barrier
        .try_read()
        .map_err(|_| "Launcher activation in progress")?;
    let game_refresh = matches!(request, Message::Games(Request::Refresh {}));
    let plugin_refresh = matches!(request, Message::Plugins(plugins::Action::Refresh {}));
    let changed = !matches!(request, Message::Games(Request::Play { .. }));
    let result = match request {
        Message::Read(Read::CatalogSnapshot {}) => unreachable!(),
        Message::Read(Read::Maintain {
            product,
            action,
            digest,
            review,
        }) => library.maintain(product, action, digest, review).await,
        Message::Read(Read::Batch { entries }) => jobs::batch(&library, entries).await,
        Message::Plugins(action) => plugins::dispatch(&library, action).await,
        Message::Games(req) => {
            let result = library.handle(req).await;
            if game_refresh && result.is_ok() {
                library.schedule_game_updates().await.and(result)
            } else {
                result
            }
        }
        Message::Launcher(_) | Message::Connect(_) => unreachable!(),
        Message::Read(Read::Control {
            operation_id,
            action,
        }) => {
            let job = library
                .control(operation_id.to_string(), &action)
                .await
                .map_err(|e| e.to_string())?;
            if let Some(job) = job {
                library.schedule(job);
            }
            Ok(json!({"operationId":operation_id}))
        }
        Message::Read(Read::Enqueue {
            request_id,
            product,
            tag,
            digest,
            review,
            consent,
        }) => {
            if !consent {
                return Err("Review the release before installing".into());
            }
            let selection = jobs::Selection {
                product,
                tag,
                digest,
                automatic: false,
                batch: false,
            };
            let (id, job) = jobs::confirm(&library, request_id, &selection, &review)
                .await
                .map_err(|e| e.to_string())?;
            if let Some(job) = job {
                library.schedule(job);
            }
            Ok(json!({"operationId":id}))
        }
    };
    if (game_refresh || plugin_refresh)
        && let Err(error) = &result
    {
        refresh_failed(
            &*library.db.lock().await,
            if game_refresh { 1 } else { 2 },
            error.as_ref(),
        )
        .map_err(|e| e.to_string())?;
    }
    let result = result.map_err(|e| e.to_string());
    if changed {
        let mut changes = library.changes.lock().await;
        if game_refresh {
            changes.game_warning = result.as_ref().err().cloned();
        }
        if plugin_refresh {
            changes.plugin_warning = match &result {
                Ok(data) => data["warning"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned),
                Err(e) => Some(e.clone()),
            };
        }
        if let Ok(data) = &result
            && let Some(rows) = data["plugins"].as_array()
        {
            changes.plugin_notes = rows
                .iter()
                .filter_map(|row| {
                    let note = row["note"].as_str().filter(|s| !s.is_empty())?;
                    Some((row["id"].as_str()?.to_owned(), note.to_owned()))
                })
                .collect();
        }
        changes.invalidate();
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retries_back_off_independently_and_reset_on_success() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let lib = Library::new(tmp.path().into())?;
        let db = lib.db.try_lock()?;
        let retry = |id: i64| {
            db.query_row("SELECT retry FROM mg_feeds WHERE id=?", [id], |r| {
                r.get::<_, Option<i64>>(0)
            })
        };
        let offline = DownloadError(provider::http::Failure::Offline);
        let start = jobs::now();
        refresh_failed(&db, 1, &offline)?;
        assert!(retry(1)?.unwrap() >= start + 60);
        refresh_failed(&db, 1, &offline)?;
        assert!(retry(1)?.unwrap() >= start + 120);
        for _ in 0..15 {
            refresh_failed(&db, 1, &offline)?;
        }
        assert!((start + 21600..=jobs::now() + 21600).contains(&retry(1)?.unwrap()));
        refresh_failed(
            &db,
            2,
            &DownloadError(provider::http::Failure::Throttled(86400)),
        )?;
        refresh_failed(&db, 2, &offline)?;
        assert!(retry(2)?.unwrap() >= start + 86400);
        let tx = db.unchecked_transaction()?;
        maintenance::refreshed(&tx, 1)?;
        tx.commit()?;
        assert_eq!(retry(1)?, None);
        refresh_failed(&db, 1, &offline)?;
        assert!(retry(1)?.unwrap() <= jobs::now() + 60);
        Ok(())
    }
    #[test]
    fn live_commands_require_the_reviewed_queue_for_installs() {
        for request in [
            json!({"action":"snapshot"}),
            json!({"action":"install","id":"pilot","tag":"v1","digest":"x","consent":true}),
        ] {
            assert!(serde_json::from_value::<Message>(request).is_err());
        }
        for request in [
            json!({"action":"refresh"}),
            json!({"action":"pluginSnapshot"}),
            json!({"action":"pluginRefresh"}),
            json!({"action":"pluginChange","id":"gain","operation":"adopt","digest":"x"}),
            json!({"action":"pluginSetting","id":"gain","setting":"pin","enabled":true}),
            json!({"action":"checkLauncher"}),
            json!({"command":"enqueue","product":"games:pilot","tag":"v1","digest":"x","requestId":uuid::Uuid::new_v4(),"review":"r","consent":true}),
        ] {
            assert!(
                serde_json::from_value::<Message>(request.clone()).is_ok(),
                "{request}"
            );
        }
    }

    #[tokio::test]
    async fn catalog_reads_never_initialize_or_recover_plugins() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let lib = Library::new(
            tmp.path()
                .join("Library/Application Support/app/developer-v1"),
        )?;
        let db = lib.db.lock().await;
        db.execute_batch("PRAGMA query_only=ON;")?;
        drop(db);
        let empty = lib.catalog_snapshot().await;
        assert_eq!(empty["products"], json!([]));
        assert_eq!(empty["feeds"][1]["status"], "unchecked");
        let db = lib.db.lock().await;
        db.execute_batch(
            "PRAGMA query_only=OFF;
            CREATE TABLE vst_state(id TEXT PRIMARY KEY,data TEXT);
            CREATE TABLE vst_pending(id TEXT PRIMARY KEY,target TEXT);",
        )?;
        let signed = include_bytes!("../../tests/fixtures/plugins-signed.json");
        db.execute("INSERT INTO feed VALUES (2,?)", [signed.as_slice()])?;
        db.execute("INSERT INTO feed VALUES (1,x'00')", [])?;
        // Mark every plugin pending so even status checks avoid the host's DAW paths.
        let env: Envelope = serde_json::from_slice(signed)?;
        let data: Value = serde_json::from_slice(&env.authenticate(
            "mg.preview.plugins.v1",
            &public_key(include_str!("preview.pub").trim())?,
            catalog::envelope::ROOT,
        )?)?;
        for p in data["plugins"].as_array().unwrap() {
            db.execute(
                "INSERT INTO vst_pending VALUES (?, 'pending')",
                [p["id"].as_str().unwrap()],
            )?;
        }
        db.execute_batch("PRAGMA query_only=ON;")?;
        let changes = db.total_changes();
        drop(db);
        let (view, ()) = tokio::join!(biased;lib.catalog_snapshot(), async {
            assert!(lib.db.try_lock().is_ok(),"plugin verification must release the database");
        });
        assert_eq!(view["feeds"][0]["status"], "error");
        assert_eq!(view["feeds"][1]["status"], "cached");
        let rows = view["products"].as_array().unwrap();
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|p| {
            p["reason"] == "Recovery pending"
                && p["releases"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|r| r["action"].is_null())
        }));
        assert_eq!(lib.catalog_snapshot().await, view);
        assert_eq!(lib.db.lock().await.total_changes(), changes);
        Ok(())
    }

    pub(super) fn portable(target: catalog::Target) -> Value {
        let mac = target == catalog::Target::Mac;
        let digest = "a".repeat(64);
        json!({"target":target,"minOS":"1.0","rootName":if mac {"Pilot.app"} else {"Pilot"},
            "entry":if mac {"Contents/MacOS/Pilot"} else {"Pilot.exe"},
            "archiveBytes":1,"unpackedBytes":1,"fileCount":1,"archiveSha256":digest,
            "inventorySha256":digest,"parts":[{"index":0,"assetName":"build.zip","bytes":1,"sha256":digest}]})
    }

    #[test]
    fn application_uses_portable_actions_without_connect() -> Result<()> {
        let root = tempfile::tempdir()?;
        let lib = Library::new(root.path().into())?;
        let db = lib.db.blocking_lock();
        let mut app = json!({"id":"studio","category":"application","repo":"team/studio",
            "name":"Studio","description":"","genre":"Audio","connect":"https://example.org",
            "versions":[{"tag":"v1.0.0","beta":false,"builds":[portable(NATIVE)]}]});
        let parse =
            |row: &Value| parse_catalog(&serde_json::to_vec(&json!({"sequence":1,"games":[row]}))?);
        let catalog = parse(&app)?;
        assert!(catalog.game("studio")?.connect.is_null());
        let snapshot = lib.describe(&db, catalog)?;
        let view = crate::catalog_view::live(1, Ok(snapshot), Err("offline".into()));
        let row = &serde_json::to_value(view)?["products"][0];
        assert_eq!(row["category"], "application");
        assert_eq!(row["id"], "games:studio");
        assert_eq!(row["releases"][0]["action"], "install");
        db.execute("INSERT INTO installed VALUES ('studio', 'v1.0.0', X'')", [])?;
        let snapshot = lib.describe(&db, parse(&app)?)?;
        let view = crate::catalog_view::live(2, Ok(snapshot), Err("offline".into()));
        let installed = &serde_json::to_value(view)?["products"][0];
        for action in ["launch", "automatic", "pin", "uninstall"] {
            assert!(
                installed["actions"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(action))
            );
        }
        app["category"] = json!("plugin");
        assert!(parse(&app).is_err());
        Ok(())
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
        empty["connect"] = json!(false);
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
        let snap = lib.handle(Refresh {}).await?;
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
        let view = lib.catalog_snapshot().await;
        let games = snap["games"].as_array().unwrap();
        assert_eq!(view["products"].as_array().unwrap().len(), games.len());
        for (i, game) in games.iter().enumerate() {
            assert_eq!(&view["products"][i]["details"], game);
        }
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
                let selection = jobs::Selection {
                    product: format!("games:{id}"),
                    tag: tag.clone(),
                    digest,
                    automatic: false,
                    batch: false,
                };
                if v["beta"] == true && !enabled(&*lib.db.lock().await, &id)? {
                    assert!(selection.plan(&*lib.db.lock().await, &lib.root).is_err());
                    lib.handle(Opt {
                        id: id.clone(),
                        enabled: true,
                    })
                    .await?;
                }
                println!("Installing {id} {tag}");
                let reviewed = jobs::review(&*lib.db.lock().await, &selection.product)?;
                let (_, job) =
                    jobs::confirm(&lib, uuid::Uuid::new_v4(), &selection, &reviewed).await?;
                lib.run_job(job.unwrap()).await?;
                drop(lib);
                lib = Library::new(tmp.path().to_owned())?;
                let reopened = lib.catalog_snapshot().await;
                assert!(
                    reopened["products"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|g| g["id"] == selection.product && g["installed"] == tag)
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
            lib.catalog_snapshot().await["products"]
                .as_array()
                .unwrap()
                .len(),
            games.len()
        );
        Ok(())
    }
}

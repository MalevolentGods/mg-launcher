//! The webview names products and signed offers. It never supplies paths or URLs.
use super::*;
use platform::roots::{Root, move_exclusive, unique_file};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
const FEED: &str = "https://malevolentgods.github.io/mg-catalog/plugins.json";
const HOST_NAME: &str = if cfg!(windows) {
    "Ableton Live"
} else {
    "OpenStudio"
};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    #[serde(rename = "pluginSnapshot")]
    Snapshot {},
    #[serde(rename = "pluginRefresh")]
    Refresh {},
    #[serde(rename = "pluginChange")]
    Change {
        id: String,
        operation: String,
        digest: String,
    },
    #[serde(rename = "pluginSetting")]
    Setting {
        id: String,
        setting: String,
        enabled: bool,
    },
}
#[derive(Default, Deserialize)]
struct Feed {
    sequence: u64,
    plugins: Vec<Plugin>,
    #[serde(default, rename = "additionalPlugins")]
    additional_plugins: Vec<Plugin>,
}
#[derive(Deserialize)]
struct Plugin {
    id: String,
    repo: String,
    name: String,
    description: String,
    genre: String,
    versions: Vec<ReleaseInfo>,
    #[serde(default, rename = "platformVersions")]
    platform_versions: Vec<ReleaseInfo>,
    // Signed historical records may verify local files, never authorize a download.
    #[serde(skip)]
    receipts: Vec<ReleaseInfo>,
}
#[derive(Deserialize)]
struct ReleaseInfo {
    tag: String,
    beta: bool,
    builds: Vec<Artifact>,
}
#[derive(Deserialize)]
struct Artifact {
    package: Build,
    inventory: String,
    results: Vec<Value>,
    #[serde(default)]
    hold: String,
}
impl ReleaseInfo {
    fn version(&self) -> Version {
        Version::parse(self.tag.trim_start_matches('v')).expect("validated version")
    }
    fn native(&self) -> &Artifact {
        self.builds
            .iter()
            .find(|a| a.package.target == NATIVE)
            .expect("validated target")
    }
    fn digest(&self) -> &str {
        &self.native().package.archive_sha256
    }
    fn compatible(&self) -> bool {
        self.native().hold.is_empty() && meets_minimum(&self.native().package)
    }
    fn approved(&self) -> bool {
        !self.beta
            && self.native().results.iter().any(|r| {
                r["host"] == HOST_NAME
                    && r["scope"] == "full"
                    && r["outcome"] == "pass"
                    && r["archiveSha256"] == self.digest()
                    && r["target"] == json!(NATIVE)
                    && r["tag"] == self.tag
                    && ["reference", "reviewer", "os", "hostVersion"]
                        .iter()
                        .all(|k| r[*k].as_str().is_some_and(|s| !s.is_empty()))
            })
    }
    fn modules(&self) -> Result<Inventory> {
        let a = self.native();
        let inv: Inventory = serde_json::from_str(&a.inventory)?;
        manager::archive::validate_paths(
            &inv.entries,
            &a.package.root_name,
            cfg!(target_os = "macos"),
        )?;
        if inv.entries.len() as u64 != a.package.file_count
            || inv.entries.iter().any(|e| e.kind != "file")
        {
            return Err("Invalid VST3 inventory".into());
        }
        Ok(inv)
    }
    fn binary(&self, root: &Path) -> PathBuf {
        if cfg!(windows) {
            if self.native().package.file_count == 1
                && self
                    .modules()
                    .is_ok_and(|i| i.entries[0].path == self.native().package.root_name)
            {
                return root.to_owned();
            }
            root.join("Contents/x86_64-win")
                .join(&self.native().package.root_name)
        } else {
            root.join("Contents/MacOS")
                .join(self.native().package.root_name.trim_end_matches(".vst3"))
        }
    }
}
impl Plugin {
    fn lookup(&self, digest: &str) -> Result<&ReleaseInfo> {
        self.versions
            .iter()
            .find(|r| r.digest() == digest)
            .ok_or_else(|| "Plugin release unavailable or withdrawn".into())
    }
    fn local(&self, digest: &str) -> Result<&ReleaseInfo> {
        self.versions
            .iter()
            .chain(&self.receipts)
            .find(|r| r.digest() == digest)
            .ok_or_else(|| "Cannot verify this installation. Your files are untouched.".into())
    }
    fn name_on_disk(&self) -> String {
        format!("{}.vst3", self.name)
    }
}
fn verify_feed(raw: &[u8]) -> Result<Feed> {
    let env: Envelope = serde_json::from_slice(raw)?;
    let key = public_key(include_str!("../preview.pub").trim())?;
    let payload = env.authenticate("mg.preview.plugins.v1", &key, catalog::envelope::ROOT)?;
    parse_feed(&payload)
}

fn parse_feed(payload: &[u8]) -> Result<Feed> {
    let mut data: Feed = serde_json::from_slice(payload)?;
    data.plugins.append(&mut data.additional_plugins);
    let mut ids = HashSet::new();
    let mut roots = HashSet::new();
    for p in &mut data.plugins {
        if !catalog::valid_id(&p.id)
            || !ids.insert(p.id.clone())
            || p.repo != format!("MalevolentGods/{}-vst", p.id)
            || !catalog::build::safe_name(&p.name)
            || !roots.insert(p.name.to_lowercase())
        {
            return Err("Invalid plugin registration".into());
        }
        p.versions.append(&mut p.platform_versions);
        let mut versions = HashSet::new();
        for r in &mut p.versions {
            let v = Version::parse(r.tag.strip_prefix('v').unwrap_or(&r.tag))?;
            r.beta |= !v.pre.is_empty();
            if !versions.insert(v) {
                return Err("Ambiguous plugin version".into());
            }
            check_targets(r.builds.iter().map(|a| a.package.target))?;
            for a in &r.builds {
                let b = &a.package;
                b.validate(Role::Vst3)?;
                if b.root_name != format!("{}.vst3", p.name)
                    || b.parts.len() != 1
                    || b.archive_bytes > 128 << 20
                    || b.unpacked_bytes > 512 << 20
                    || catalog::sha(a.inventory.as_bytes()) != b.inventory_sha256
                    || a.results.iter().any(|x| x["id"] != p.id)
                {
                    return Err("Invalid plugin package".into());
                }
            }
            if r.builds.iter().any(|a| a.package.target == NATIVE) {
                r.modules()?;
            }
        }
        p.versions
            .retain(|r| r.builds.iter().any(|a| a.package.target == NATIVE));
        p.versions
            .sort_by_cached_key(|r| std::cmp::Reverse(r.version()));
    }
    Ok(data)
}

#[derive(Default, Serialize, Deserialize, Clone)]
struct State {
    active: String,
    backup: String,
    beta: bool,
    auto: bool,
    pin: bool,
}
fn state(db: &Connection, id: &str) -> Result<State> {
    let row: Option<String> = db
        .query_row("SELECT data FROM vst_state WHERE id=?", [id], |r| r.get(0))
        .optional()?;
    Ok(match row {
        Some(s) => serde_json::from_str(&s)?,
        None => State::default(),
    })
}
fn save(db: &Connection, id: &str, s: &State) -> Result<()> {
    db.execute(
        "REPLACE INTO vst_state VALUES (?,?)",
        params![id, serde_json::to_string(s)?],
    )?;
    Ok(())
}
fn pending_target(db: &Connection, id: &str) -> Result<String> {
    Ok(db
        .query_row("SELECT target FROM vst_pending WHERE id=?", [id], |r| {
            r.get(0)
        })
        .optional()?
        .unwrap_or_default())
}
// Like game receipts, retain the signed snapshot rather than trusting a
// serialized local path or inventory. Keep the pending target until recovery finishes.
fn remember(db: &Connection, p: &Plugin, s: &State) -> Result<()> {
    let target = pending_target(db, &p.id)?;
    db.execute(
        "DELETE FROM vst_receipts WHERE id=? AND digest NOT IN (?,?,?)",
        params![p.id, s.active, s.backup, target],
    )?;
    for digest in [&s.active, &s.backup, &target] {
        if !digest.is_empty() && p.lookup(digest).is_ok() {
            db.execute(
                "INSERT OR IGNORE INTO vst_receipts SELECT ?,?,snapshot FROM feed WHERE id=2",
                params![p.id, digest],
            )?;
        }
    }
    Ok(())
}

fn load_receipts(db: &Connection, p: &mut Plugin, s: &State) -> Result<()> {
    if !db
        .prepare("SELECT 1 FROM sqlite_schema WHERE name='vst_receipts'")?
        .exists([])?
    {
        return Ok(());
    }
    for digest in [&s.active, &s.backup, &pending_target(db, &p.id)?] {
        if digest.is_empty() || p.lookup(digest).is_ok() {
            continue;
        }
        let raw: Option<Vec<u8>> = db
            .query_row(
                "SELECT snapshot FROM vst_receipts WHERE id=? AND digest=?",
                params![p.id, digest],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(raw) = raw
            && let Ok(feed) = verify_feed(&raw)
            && let Some(old) = feed
                .plugins
                .into_iter()
                .find(|old| old.id == p.id && old.name == p.name)
            && let Some(release) = old.versions.into_iter().find(|r| r.digest() == digest)
        {
            p.receipts.push(release);
        }
    }
    Ok(())
}

fn exists(p: &Path) -> Result<bool> {
    match p.symlink_metadata() {
        Ok(m) if m.is_symlink() => Err("Linked plugin path".into()),
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
fn checked_dir(p: &Path) -> Result<Root> {
    if !exists(p)? {
        let parent = checked_dir(p.parent().ok_or("Invalid plugin directory")?)?;
        parent.check()?;
        fs::create_dir(p)?;
    }
    if p.canonicalize()? != p {
        return Err("Redirected plugin directory".into());
    }
    Ok(Root::portable(p)?)
}
fn inventory(path: &Path, name: &str) -> Result<HashMap<String, String>> {
    let mut files = HashMap::new();
    let mut stack = vec![(path.to_owned(), name.to_string())];
    while let Some((file, rel)) = stack.pop() {
        let meta = file.symlink_metadata()?;
        if meta.is_symlink()
            || file.canonicalize()? != file
            || rel.len() > 1024
            || files.len() + stack.len() > 1024
        {
            return Err("Unmanaged plugin path".into());
        }
        if meta.is_dir() {
            for item in file.read_dir()? {
                let entry = item?;
                stack.push((
                    entry.path(),
                    format!(
                        "{rel}/{}",
                        entry
                            .file_name()
                            .into_string()
                            .map_err(|_| "Invalid filename")?
                    ),
                ));
            }
        } else if meta.is_file() && meta.len() <= 512 << 20 {
            let mut f = File::open(file)?;
            unique_file(&f)?;
            files.insert(rel, hash(&mut f)?);
        } else {
            return Err("Unexpected plugin content".into());
        }
    }
    Ok(files)
}
fn matches(files: &HashMap<String, String>, r: &ReleaseInfo) -> Result<bool> {
    let inv = r.modules()?;
    Ok(files.len() == inv.entries.len()
        && inv
            .entries
            .iter()
            .all(|e| files.get(&e.path) == e.sha256.as_ref()))
}
fn check(path: &Path, r: &ReleaseInfo) -> Result<()> {
    if !matches(&inventory(path, &r.native().package.root_name)?, r)? {
        return Err("Plugin files changed. Preserve the local build before retrying.".into());
    }
    let bin = r.binary(path);
    if !platform::vst3::architecture(&fs::read(&bin)?) {
        return Err("Wrong VST3 architecture".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if bin.metadata()?.permissions().mode() & 0o111 == 0 {
            return Err("Plugin is not executable".into());
        }
    }
    Ok(())
}
#[cfg(test)]
thread_local! {pub(super) static HOST_BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };}

fn idle(path: Option<&Path>) -> Result<()> {
    #[cfg(test)]
    if HOST_BUSY.get() {
        return Err("Close your DAW and plugin scanners, then retry.".into());
    }
    platform::vst3::idle(path).map_err(|_| {
        "Close your DAW and plugin scanners, then retry. The plugin may be in use.".into()
    })
}

struct Paths {
    user: PathBuf,
    system: PathBuf,
    store: PathBuf,
}
impl Paths {
    fn new(root: &Path) -> Result<Self> {
        let base = root
            .parent()
            .and_then(Path::parent)
            .ok_or("Missing profile path")?;
        #[cfg(windows)]
        let (user, system) = (
            base.join("Programs/Common/VST3"),
            PathBuf::from(std::env::var_os("CommonProgramFiles").ok_or("Missing common folder")?)
                .join("VST3"),
        );
        #[cfg(target_os = "macos")]
        let (user, system) = (
            base.parent()
                .ok_or("Missing Library")?
                .join("Audio/Plug-Ins/VST3"),
            PathBuf::from("/Library/Audio/Plug-Ins/VST3"),
        );
        Ok(Self {
            user,
            system,
            store: root.join("vst-backups"),
        })
    }
    fn dest(&self, p: &Plugin) -> PathBuf {
        self.user.join(p.name_on_disk())
    }
    fn backup(&self, r: &ReleaseInfo) -> PathBuf {
        self.store.join(r.digest())
    }
    fn conflicts(&self, p: &Plugin) -> Result<()> {
        let target = self.dest(p);
        let Some(release) = p.versions.first().or_else(|| p.receipts.first()) else {
            return Ok(());
        };
        let class = release.native().package.class_ids.as_ref().unwrap()[0].to_ascii_uppercase();
        for dir in [&self.user, &self.system] {
            if !exists(dir)? {
                continue;
            }
            let mut pending = vec![dir.clone()];
            while let Some(dir) = pending.pop() {
                for item in dir.read_dir()? {
                    let e = item?;
                    let path = e.path();
                    if path == target {
                        continue;
                    }
                    let name = e.file_name().to_string_lossy().to_lowercase();
                    if name.ends_with(".vst3") {
                        let info = path.join("Contents/Resources/moduleinfo.json");
                        let duplicate = name == p.name_on_disk().to_lowercase()
                            || (p.id == "marbls" && name == "malevolentmucs.vst3")
                            || (info.is_file()
                                && fs::read_to_string(info)?
                                    .to_ascii_uppercase()
                                    .contains(&class));
                        if duplicate {
                            return Err(format!(
                                "Conflicting plugin at {}. Leave only one copy in scan folders.",
                                path.display()
                            )
                            .into());
                        }
                    } else if e.file_type()?.is_dir() {
                        pending.push(path)
                    }
                }
            }
        }
        Ok(())
    }
}

/// Save the intended move before touching a DAW folder. An interrupted
/// replacement rolls back on the next safe check. Unknown files never move.
fn reversed(db: &Connection, id: &str) -> Result<()> {
    let tx = db.unchecked_transaction()?;
    tx.execute("DELETE FROM vst_pending WHERE id=?", [id])?;
    let pending: Option<String> = tx
        .query_row(
            "SELECT id FROM mg_operations WHERE product=? AND phase='prepared'",
            [format!("plugins:{id}")],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(op) = pending {
        manager::queue::finish(&tx, &op, false)?;
    }
    tx.commit()?;
    Ok(())
}
fn recover(db: &Connection, paths: &Paths, p: &Plugin, s: &State) -> Result<()> {
    let Some(next) = db
        .query_row("SELECT target FROM vst_pending WHERE id=?", [&p.id], |r| {
            r.get::<_, String>(0)
        })
        .optional()?
    else {
        return Ok(());
    };
    let dest = paths.dest(p);
    paths.conflicts(p)?;
    let user = checked_dir(&paths.user)?;
    let store = checked_dir(&paths.store)?;
    let old = if s.active.is_empty() {
        None
    } else {
        Some(p.local(&s.active)?)
    };
    if exists(&dest)? {
        if let Some(r) = old
            && check(&dest, r).is_ok()
        {
            return reversed(db, &p.id);
        }
        let r = p.local(&next)?;
        check(&dest, r)?;
        idle(Some(&r.binary(&dest)))?;
        user.check()?;
        store.check()?;
        move_exclusive(&dest, &paths.backup(r))?;
    }
    if let Some(r) = old {
        let backup = paths.backup(r);
        check(&backup, r)?;
        idle(None)?;
        user.check()?;
        store.check()?;
        move_exclusive(&backup, &dest)?;
    }
    reversed(db, &p.id)
}
fn discard(paths: &Paths, r: &ReleaseInfo) -> Result<()> {
    let path = paths.backup(r);
    if exists(&path)? {
        check(&path, r)?;
        if path.is_dir() {
            fs::remove_dir_all(path)?
        } else {
            fs::remove_file(path)?
        }
    }
    Ok(())
}
fn commit_change(
    db: &Connection,
    paths: &Paths,
    p: &Plugin,
    s: &mut State,
    op: &str,
    digest: &str,
    transfer: Option<(&str, Option<&Path>)>,
) -> Result<()> {
    let dest = paths.dest(p);
    paths.conflicts(p)?;
    let user = checked_dir(&paths.user)?;
    let store = checked_dir(&paths.store)?;
    let old = if s.active.is_empty() {
        None
    } else {
        Some(p.local(&s.active)?)
    };
    let previous = s.backup.clone();
    let mut updated = s.clone();
    let next = if op == "remove" {
        if s.active != digest || old.is_none() {
            return Err("Installed version changed".into());
        }
        updated.active.clear();
        updated.backup.clear();
        updated.auto = false;
        updated.pin = false;
        None
    } else {
        let r = if op == "restore" {
            p.local(digest)?
        } else {
            p.lookup(digest)?
        };
        if !r.compatible() || (r.beta && !s.beta && op != "restore") || digest == s.active {
            return Err("Ineligible plugin version".into());
        }
        updated.active = digest.to_owned();
        if op == "auto" && automatic(p, s).map(ReleaseInfo::digest) != Some(digest) {
            return Err("Automatic update is not authorized".into());
        }
        if op == "adopt" {
            if old.is_some() {
                return Err("Already managed".into());
            }
            check(&dest, r)?;
            paths.conflicts(p)?;
            idle(Some(&r.binary(&dest)))?;
            let tx = db.unchecked_transaction()?;
            let job = manager::queue::begin(&tx, &format!("plugins:{}", p.id), &p.name, op)?;
            remember(&tx, p, &updated)?;
            save(&tx, &p.id, &updated)?;
            manager::queue::finish(&tx, &job, true)?;
            tx.commit()?;
            *s = updated;
            return Ok(());
        }
        if op == "restore" {
            if s.backup != digest {
                return Err("Backup changed".into());
            }
        } else if !matches!(op, "install" | "auto") || s.pin {
            return Err("Unpin the installed version first".into());
        }
        updated.pin = op == "restore" || old.is_some_and(|v| v.version() > r.version());
        updated.backup = s.active.clone();
        Some(r)
    };
    if let Some(r) = old {
        check(&dest, r)?;
        idle(Some(&r.binary(&dest)))?;
    } else if exists(&dest)? {
        return Err("Unmanaged copy found. Verify and adopt it first.".into());
    } else {
        idle(None)?
    }
    if let Some(r) = next {
        let slot = paths.backup(r);
        if !exists(&slot)? {
            if op == "restore" {
                return Err("Missing local backup".into());
            }
            let b = &r.native().package;
            let stage = transfer
                .and_then(|(_, stage)| stage)
                .ok_or("Missing verified package")?;
            let src = stage.join(&b.root_name);
            store.check()?;
            check(&src, r)?;
            move_exclusive(&src, &slot)?;
        }
        check(&slot, r)?;
    }
    paths.conflicts(p)?;
    if let Some(r) = old {
        check(&dest, r)?
    }
    idle(old.map(|r| r.binary(&dest)).as_deref())?;
    let tx = db.unchecked_transaction()?;
    let job = if let Some((id, _)) = transfer {
        jobs::replacing(&tx, id)?;
        id.to_owned()
    } else {
        manager::queue::begin(&tx, &format!("plugins:{}", p.id), &p.name, op)?
    };
    tx.execute(
        "INSERT INTO vst_pending VALUES (?,?)",
        params![p.id, updated.active],
    )?;
    remember(&tx, p, s)?;
    tx.commit()?;
    let result = (|| -> Result<()> {
        user.check()?;
        store.check()?;
        if let Some(r) = old {
            move_exclusive(&dest, &paths.backup(r))?;
            check(&paths.backup(r), r)?;
        }
        if let Some(r) = next {
            idle(None)?;
            user.check()?;
            store.check()?;
            move_exclusive(&paths.backup(r), &dest)?;
            check(&dest, r)?;
        }
        let tx = db.unchecked_transaction()?;
        remember(&tx, p, &updated)?;
        save(&tx, &p.id, &updated)?;
        tx.execute("DELETE FROM vst_pending WHERE id=?", [&p.id])?;
        let product = format!("plugins:{}", p.id);
        if let Some(r) = next {
            if transfer.is_some() {
                let raw: Vec<u8> =
                    tx.query_row("SELECT snapshot FROM feed WHERE id=2", [], |row| row.get(0))?;
                maintenance::retain(
                    &tx,
                    &product,
                    r.digest(),
                    Some(&s.active),
                    &r.tag,
                    &raw,
                    &job,
                )?;
            }
        } else {
            tx.execute("DELETE FROM mg_saved WHERE product=?", [product])?;
        }
        manager::queue::finish(&tx, &job, true)?;
        tx.commit()?;
        Ok(())
    })();
    if let Err(e) = result {
        recover(db, paths, p, s)?;
        return Err(e);
    }
    *s = updated;
    if next.is_none()
        && let Some(r) = old
    {
        discard(paths, r)?
    }
    if previous != s.active
        && let Ok(r) = p.local(&previous)
    {
        discard(paths, r)?
    }
    Ok(())
}

fn status(paths: &Paths, p: &Plugin, s: &State) -> Result<Option<String>> {
    paths.conflicts(p)?;
    let dest = paths.dest(p);
    if !s.active.is_empty() {
        check(&dest, p.local(&s.active)?)?;
        return Ok(None);
    }
    if !exists(&dest)? {
        return Ok(None);
    }
    let files = inventory(&dest, &p.name_on_disk())?;
    for r in &p.versions {
        if matches(&files, r)? {
            return Ok(Some(r.digest().to_owned()));
        }
    }
    Err("Existing copy differs from published versions. Your files are untouched.".into())
}

fn automatic<'a>(p: &'a Plugin, s: &State) -> Option<&'a ReleaseInfo> {
    if !s.auto || s.pin {
        return None;
    }
    let current = p.lookup(&s.active).ok()?;
    p.versions
        .iter()
        .find(|r| r.version() > current.version() && r.compatible() && r.approved())
}
pub(super) async fn fetch_feed() -> Result<Vec<u8>> {
    let mut bytes = vec![];
    download(FEED, 24 << 20, &mut bytes).await?;
    Ok(bytes)
}
fn refresh(db: &Connection, old: &[u8], bytes: Vec<u8>) -> Result<Feed> {
    let new = verify_feed(&bytes)?;
    let tx = db.unchecked_transaction()?;
    if !old.is_empty() {
        let previous = verify_feed(old)?;
        if new.sequence < previous.sequence || (new.sequence == previous.sequence && old != bytes) {
            return Err("Rejected older plugin feed".into());
        }
        // Migrate existing installs before the last matching catalog is replaced.
        for p in &previous.plugins {
            remember(&tx, p, &state(&tx, &p.id)?)?;
        }
    }
    tx.execute("REPLACE INTO feed VALUES (2,?)", [bytes])?;
    maintenance::refreshed(&tx, 2)?;
    tx.commit()?;
    Ok(new)
}
fn apply(
    db: &Connection,
    paths: &Paths,
    action: Action,
    fetched: Option<Result<Vec<u8>>>,
    automatic_jobs: &mut Vec<jobs::Selection>,
) -> Result<Value> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS vst_state(id TEXT PRIMARY KEY,data TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS vst_receipts(id TEXT, digest TEXT, snapshot BLOB NOT NULL, PRIMARY KEY(id,digest));
 CREATE TABLE IF NOT EXISTS vst_pending(id TEXT PRIMARY KEY,target TEXT NOT NULL);",
    )?;
    let raw: Vec<u8> = db
        .query_row("SELECT snapshot FROM feed WHERE id=2", [], |r| r.get(0))
        .optional()?
        .unwrap_or_default();
    let mut warning = String::new();
    let mut fresh = false;
    let data = if let Some(result) = fetched {
        match result.and_then(|bytes| refresh(db, &raw, bytes)) {
            Ok(d) => {
                fresh = matches!(action, Action::Refresh {});
                Some(d)
            }
            Err(e) => {
                if matches!(action, Action::Change { .. }) {
                    return Err(format!("Refresh required before installing. {e}").into());
                }
                refresh_failed(db, 2, e.as_ref())?;
                warning = format!("Plugin refresh failed. Showing cached builds. {e}");
                None
            }
        }
    } else {
        None
    };
    let mut data = match data {
        Some(d) => d,
        None if raw.is_empty() => Feed::default(),
        None => verify_feed(&raw)?,
    };
    include_local(db, &mut data)?;
    if let Action::Change { id, .. } | Action::Setting { id, .. } = &action
        && !data.plugins.iter().any(|p| p.id == *id)
    {
        return Err("Plugin unavailable. Refresh the catalog.".into());
    }
    let mut rows = vec![];
    for p in &mut data.plugins {
        let mut s = state(db, &p.id)?;
        load_receipts(db, p, &s)?;
        let recovery = recover(db, paths, p, &s);
        if matches!(&action,Action::Change{id,..}|Action::Setting{id,..} if *id==p.id)
            && let Err(e) = &recovery
        {
            return Err(e.to_string().into());
        }
        if matches!(&action,Action::Setting{id,..}|Action::Change{id,..} if *id==p.id)
            && db.prepare("SELECT 1 FROM mg_operations WHERE product=? AND phase='prepared' AND action IN ('verify','repair')")?.exists([format!("plugins:{}",p.id)])? {
            return Err("Finish plugin maintenance first.".into())
        }
        if recovery.is_ok() {
            match &action {
                Action::Setting {
                    id,
                    setting,
                    enabled,
                } if *id == p.id => {
                    match setting.as_str() {
                        "beta" => s.beta = *enabled,
                        "auto" if !s.active.is_empty() => s.auto = *enabled,
                        "pin" if !s.active.is_empty() => s.pin = *enabled,
                        _ => return Err("Unknown preference".into()),
                    }
                    save(db, id, &s)?;
                }
                Action::Change {
                    id,
                    operation,
                    digest,
                } if *id == p.id => {
                    if !matches!(operation.as_str(), "remove" | "restore" | "adopt") {
                        return Err("Invalid action".into());
                    }
                    commit_change(db, paths, p, &mut s, operation, digest, None)?;
                }
                _ if fresh => {
                    if let Some(r) = automatic(p, &s) {
                        automatic_jobs.push(jobs::Selection {
                            product: format!("plugins:{}", p.id),
                            tag: r.tag.clone(),
                            digest: r.digest().into(),
                            automatic: true,
                            batch: false,
                        });
                    }
                }
                _ => {}
            }
        }
        // The UI reads verified rows via plugin_snapshot outside the database lock.
        rows.push(json!({"id":p.id,"note":""}));
    }
    Ok(json!({"plugins":rows,"warning":warning,"sequence":data.sequence}))
}
fn describe(paths: &Paths, p: &Plugin, s: &State, recovery: Result<()>, note: &str) -> Value {
    let (adopt, conflict) = match recovery.and_then(|_| {
        if s.active.is_empty() && p.versions.is_empty() {
            Ok(None)
        } else {
            status(paths, p, s)
        }
    }) {
        Ok(a) => (a, String::new()),
        Err(e) => (None, e.to_string()),
    };
    let versions: Vec<_> = p
        .versions
        .iter()
        .map(|r| {
            let a = r.native();
            json!({"tag":r.tag,"digest":r.digest(),"beta":r.beta,"size":a.package.archive_bytes,
        "disk":a.package.unpacked_bytes,"minimum":a.package.min_os,"compatible":r.compatible(),
        "hold":a.hold,"approved":r.approved(),"results":a.results})
        })
        .collect();
    let installed = p.local(&s.active).ok().map(|r| &r.tag);
    json!({"os":OS_NAME,"installed":installed,"id":p.id,"title":p.name,"genre":p.genre,"description":p.description,"repo":p.repo,"path":paths.dest(p),
        "offlineBackup":p.local(&s.backup).ok().map(|r|json!({"digest":r.digest(),"tag":r.tag,"compatible":r.compatible()})),
        "state":s,"versions":versions,"adopt":adopt,"conflict":conflict,"note":note,"host":HOST_NAME})
}

struct Projection {
    sequence: u64,
    rows: Vec<(Plugin, State, bool)>,
}
impl Projection {
    fn render(self, paths: &Paths) -> Value {
        let rows: Vec<_> = self
            .rows
            .into_iter()
            .map(|(p, s, pending)| {
                let readiness = if pending {
                    Err("Recovery pending".into())
                } else {
                    Ok(())
                };
                describe(paths, &p, &s, readiness, "")
            })
            .collect();
        json!({"plugins":rows,"sequence":self.sequence})
    }
}

#[cfg(test)]
pub(super) fn read_catalog(db: &Connection, root: &Path) -> Result<Value> {
    Ok(projection(db)?.render(&Paths::new(root)?))
}

// Snapshot only database inputs here. Verification of installed files can take seconds.
fn projection(db: &Connection) -> Result<Projection> {
    let raw: Option<Vec<u8>> = db
        .query_row("SELECT snapshot FROM feed WHERE id=2", [], |r| r.get(0))
        .optional()?;
    let mut data = match raw {
        Some(bytes) => verify_feed(&bytes)?,
        None => Feed::default(),
    };
    include_local(db, &mut data)?;
    let mut rows = vec![];
    for mut p in data.plugins {
        let s = state(db, &p.id)?;
        load_receipts(db, &mut p, &s)?;
        let pending = db
            .prepare("SELECT 1 FROM vst_pending WHERE id=?")?
            .exists([&p.id])?;
        rows.push((p, s, pending));
    }
    Ok(Projection {
        rows,
        sequence: data.sequence,
    })
}

impl Library {
    // Called under the database lock for local plugin changes. Feed changes
    // also invalidate the cache, including refreshes from batch confirmation.
    pub(super) fn invalidate_plugins(&self) {
        self.plugin_epoch
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    fn plugin_key(&self, db: &Connection) -> Result<String> {
        let feed: Option<Vec<u8>> = db
            .query_row("SELECT snapshot FROM feed WHERE id=2", [], |r| r.get(0))
            .optional()?;
        Ok(format!(
            "{}:{}",
            self.plugin_epoch.load(std::sync::atomic::Ordering::Relaxed),
            catalog::sha(feed.as_deref().unwrap_or_default())
        ))
    }
    pub(super) async fn plugin_snapshot(
        &self,
    ) -> (
        tokio::sync::MutexGuard<'_, Connection>,
        std::result::Result<Value, String>,
    ) {
        // Serialize cache fills only. Queue checkpoints never take this lock.
        let mut cache = self.plugin_cache.lock().await;
        loop {
            let db = self.db.lock().await;
            let key = match self.plugin_key(&db) {
                Ok(k) => k,
                Err(e) => return (db, Err(e.to_string())),
            };
            if let Some((saved, value)) = &*cache
                && saved == &key
            {
                return (db, Ok(value.clone()));
            }
            let input = match projection(&db) {
                Ok(v) => v,
                Err(e) => return (db, Err(e.to_string())),
            };
            drop(db);
            let root = self.root.clone();
            let rendered = tokio::task::spawn_blocking(move || {
                Paths::new(&root).map(|paths| input.render(&paths))
            })
            .await;
            let db = self.db.lock().await;
            if self.plugin_key(&db).ok().as_ref() != Some(&key) {
                continue;
            }
            match rendered {
                Ok(Ok(value)) => {
                    *cache = Some((key, value.clone()));
                    return (db, Ok(value));
                }
                Ok(Err(e)) => return (db, Err(e.to_string())),
                Err(e) => return (db, Err(e.to_string())),
            }
        }
    }
}

fn product(db: &Connection, id: &str) -> Result<(Plugin, State)> {
    let raw: Option<Vec<u8>> = db
        .query_row("SELECT snapshot FROM feed WHERE id=2", [], |r| r.get(0))
        .optional()?;
    let mut data = match raw {
        Some(bytes) => verify_feed(&bytes)?,
        None => Feed::default(),
    };
    include_local(db, &mut data)?;
    let mut p = data
        .plugins
        .into_iter()
        .find(|p| p.id == id)
        .ok_or("Unknown plugin")?;
    let s = state(db, id)?;
    load_receipts(db, &mut p, &s)?;
    Ok((p, s))
}
pub(super) fn plan(
    db: &Connection,
    root: &Path,
    id: &str,
    selection: &jobs::Selection,
) -> Result<jobs::Plan> {
    let paths = Paths::new(root)?;
    let (p, s) = product(db, id)?;
    let r = p.lookup(&selection.digest)?;
    if selection.batch
        && (r.beta
            || !r.approved()
            || p.versions
                .iter()
                .find(|v| !v.beta && v.compatible() && v.approved())
                .is_none_or(|v| v.digest() != r.digest()))
    {
        return Err("Review this plugin separately.".into());
    }
    if r.tag != selection.tag
        || !r.compatible()
        || s.pin
        || (r.beta && !s.beta)
        || s.active == selection.digest
        || (selection.automatic
            && automatic(&p, &s).map(ReleaseInfo::digest) != Some(selection.digest.as_str()))
        || db
            .prepare("SELECT 1 FROM vst_pending WHERE id=?")?
            .exists([id])?
    {
        return Err("Plugin eligibility changed. Review the current release.".into());
    }
    let local = exists(&paths.backup(r))?;
    if local {
        check(&paths.backup(r), r)?;
    }
    Ok(jobs::Plan {
        name: p.name.clone(),
        action: if selection.automatic {
            "auto"
        } else if s.active.is_empty() {
            "install"
        } else if let Ok(old) = p.lookup(&s.active) {
            if old.version() > r.version() {
                "rollback"
            } else {
                "update"
            }
        } else {
            "switch"
        }
        .into(),
        repo: p.repo.clone(),
        tag: r.tag.clone(),
        build: r.native().package.clone(),
        destination: paths.dest(&p),
        local,
    })
}
pub(super) fn activate(
    db: &Connection,
    root: &Path,
    selection: &jobs::Selection,
    job: &str,
    stage: Option<&Path>,
) -> Result<()> {
    let id = selection
        .product
        .strip_prefix("plugins:")
        .ok_or("Unknown plugin")?;
    let (p, mut s) = product(db, id)?;
    let op = if selection.automatic {
        "auto"
    } else {
        "install"
    };
    commit_change(
        db,
        &Paths::new(root)?,
        &p,
        &mut s,
        op,
        &selection.digest,
        Some((job, stage)),
    )
}
pub(super) fn update_feed(db: &Connection, bytes: Vec<u8>) -> Result<()> {
    let old: Vec<u8> = db
        .query_row("SELECT snapshot FROM feed WHERE id=2", [], |r| r.get(0))
        .optional()?
        .unwrap_or_default();
    refresh(db, &old, bytes)?;
    Ok(())
}
pub async fn dispatch(library: &std::sync::Arc<Library>, action: Action) -> Result<Value> {
    let paths = Paths::new(&library.root)?;
    let fetched = if matches!(action, Action::Refresh {})
        || matches!(&action,Action::Change{operation,..} if operation=="adopt")
    {
        Some(fetch_feed().await)
    } else {
        None
    };
    let mut automatic_jobs = vec![];
    let db = library.db.lock().await;
    library.invalidate_plugins();
    let mut result = apply(&db, &paths, action, fetched, &mut automatic_jobs)?;
    jobs::collect(&db, &library.root)?;
    for s in automatic_jobs {
        match jobs::enqueue(&db, &library.root, uuid::Uuid::new_v4(), &s, None) {
            Ok((_, Some(job))) => library.schedule(job),
            Err(e) => {
                if let Some(row) = result["plugins"].as_array_mut().and_then(|rows| {
                    rows.iter_mut()
                        .find(|row| row["id"] == s.product.trim_start_matches("plugins:"))
                }) {
                    row["note"] = json!(format!("Update deferred. {e}"));
                }
            }
            _ => {}
        }
    }
    Ok(result)
}

fn include_local(db: &Connection, feed: &mut Feed) -> Result<()> {
    if !db
        .prepare("SELECT 1 FROM sqlite_schema WHERE name='vst_receipts'")?
        .exists([])?
    {
        return Ok(());
    }
    let mut q = db.prepare("SELECT id,digest,snapshot FROM vst_receipts")?;
    let mut rows = q.query([])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        if feed.plugins.iter().any(|p| p.id == id) {
            continue;
        }
        let s = state(db, &id)?;
        let digest = row.get::<_, String>(1)?;
        if digest != s.active && digest != pending_target(db, &id)? {
            continue;
        }
        if let Some(mut p) = verify_feed(&row.get::<_, Vec<u8>>(2)?)?
            .plugins
            .into_iter()
            .find(|p| p.id == id && p.lookup(&digest).is_ok())
        {
            p.versions.clear();
            feed.plugins.push(p);
        }
    }
    Ok(())
}

pub(super) fn retry_recovery(db: &Connection, root: &Path, id: &str) -> Result<()> {
    let (p, s) = product(db, id)?;
    recover(db, &Paths::new(root)?, &p, &s)
}

pub(super) fn maintenance_work(
    db: &Connection,
    root: &Path,
    id: &str,
    action: &maintenance::Action,
    digest: &str,
) -> Result<(String, maintenance::Work)> {
    let paths = Paths::new(root)?;
    let (p, s) = product(db, id)?;
    if digest != s.active
        || digest.is_empty()
        || db
            .prepare("SELECT 1 FROM vst_pending WHERE id=?")?
            .exists([id])?
    {
        return Err("Plugin changed or recovery pending".into());
    }
    let r = p.local(digest)?;
    let dest = paths.dest(&p);
    let show = matches!(action, maintenance::Action::Reveal);
    let repair = matches!(action, maintenance::Action::Repair);
    if !repair && !show && !matches!(action, maintenance::Action::Verify) {
        return Err("Use the plugin restore review".into());
    }
    let archive = repair
        .then(|| maintenance::archive_path(db, root, &format!("plugins:{id}"), &r.native().package))
        .transpose()?;
    let root = root.to_owned();
    Ok((
        p.name.clone(),
        Box::new(move || {
            let r = p.local(&s.active)?;
            let binary = r.binary(&dest);
            if show {
                maintenance::reveal(if binary == dest { &paths.user } else { &dest })?;
                return Ok(None);
            }
            paths.conflicts(&p)?;
            if let Some(path) = archive {
                if !r.compatible() {
                    return Err("Plugin build on hold or incompatible".into());
                }
                let b = &r.native().package;
                let mut f = maintenance::archive(&path, b)?;
                let (stage, _) = extract(&mut f, b, &root)?;
                let src = stage.path().join(&b.root_name);
                check(&src, r)?;
                let user = checked_dir(&paths.user)?;
                paths.conflicts(&p)?;
                idle(exists(&binary)?.then_some(binary.as_path()))?;
                user.check()?;
                maintenance::fill_missing(&dest, &src)?;
            }
            check(&dest, r)?;
            Ok(None)
        }),
    ))
}

pub(super) fn check_batch(db: &Connection, root: &Path, id: &str) -> Result<()> {
    let (p, s) = product(db, id)?;
    let paths = Paths::new(root)?;
    paths.conflicts(&p)?;
    let old = p.local(&s.active)?;
    check(&paths.dest(&p), old)?;
    idle(Some(&old.binary(&paths.dest(&p))))
}

#[cfg(test)]
mod tests {
    use super::*;
    async fn handle(db: &Connection, paths: &Paths, action: Action) -> Result<Value> {
        let fetched = if matches!(action, Action::Refresh {}) {
            Some(fetch_feed().await)
        } else {
            None
        };
        let result = apply(db, paths, action, fetched, &mut vec![])?;
        let mut snapshot = projection(db)?.render(paths);
        snapshot["warning"] = result["warning"].clone();
        Ok(snapshot)
    }
    async fn change(
        db: &Connection,
        paths: &Paths,
        p: &Plugin,
        s: &mut State,
        op: &str,
        digest: &str,
    ) -> Result<()> {
        if op == "install" {
            let r = p.lookup(digest)?;
            if !r.compatible() {
                return Err("Blocked".into());
            }
            if !exists(&paths.backup(r))? {
                let b = &r.native().package;
                let mut file = tempfile::tempfile_in(checked_dir(&paths.store)?.check()?)?;
                download(
                    &format!(
                        "https://github.com/{}/releases/download/{}/{}",
                        p.repo, r.tag, b.parts[0].asset_name
                    ),
                    b.archive_bytes,
                    &mut file,
                )
                .await?;
                if hash(&mut file)? != digest {
                    return Err("Invalid download".into());
                }
                let (stage, _) = extract(&mut file, b, &paths.store)?;
                let src = stage.path().join(&b.root_name);
                check(&src, r)?;
                move_exclusive(&src, &paths.backup(r))?;
            }
        }
        commit_change(db, paths, p, s, op, digest, None)
    }
    const SIGNED: &[u8] = include_bytes!("../../../tests/fixtures/plugins-signed.json");

    #[test]
    fn missing_plugin_targets_are_not_missing_catalogs() -> Result<()> {
        let env: Envelope = serde_json::from_slice(SIGNED)?;
        let mut feed: Value = serde_json::from_slice(&env.authenticate(
            "mg.preview.plugins.v1",
            &public_key(include_str!("../preview.pub").trim())?,
            catalog::envelope::ROOT,
        )?)?;
        let mut only = feed["plugins"].as_array_mut().unwrap().remove(0);
        let mut rows = only["versions"].take();
        let first = &mut rows[0];
        first["builds"]
            .as_array_mut()
            .unwrap()
            .retain(|b| b["package"]["target"] != json!(NATIVE));
        only["platformVersions"] = json!([first]);
        only["versions"] = json!([]);
        feed["additionalPlugins"] = json!([only]);
        let data = parse_feed(&serde_json::to_vec(&feed)?)?;
        assert_eq!(data.plugins.len(), 4);
        assert!(data.plugins.last().unwrap().versions.is_empty());
        assert!(!data.plugins[0].versions.is_empty());
        feed["additionalPlugins"][0]["versions"] = json!([rows[1]]);
        let mixed = parse_feed(&serde_json::to_vec(&feed)?)?;
        let p = mixed.plugins.last().unwrap();
        assert_eq!(p.versions.len(), 1);
        assert_eq!(p.versions[0].tag, rows[1]["tag"]);
        feed["additionalPlugins"][0]["platformVersions"] = json!([rows[1]]);
        assert!(parse_feed(&serde_json::to_vec(&feed)?).is_err());
        Ok(())
    }

    #[test]
    fn pending_target_survives_whole_product_withdrawal() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let lib = Library::new(tmp.path().join("profile"))?;
        let db = lib.db.try_lock()?;
        apply(
            &db,
            &Paths::new(&lib.root)?,
            Action::Snapshot {},
            None,
            &mut vec![],
        )?;
        db.execute("INSERT INTO feed VALUES(2,?)", [SIGNED])?;
        let p = verify_feed(SIGNED)?.plugins.remove(0);
        let digest = p.versions[0].digest();
        let tx = db.unchecked_transaction()?;
        tx.execute("INSERT INTO vst_pending VALUES(?,?)", params![p.id, digest])?;
        remember(&tx, &p, &State::default())?;
        tx.commit()?;
        db.execute("DELETE FROM feed", [])?;
        let (local, _) = product(&db, &p.id)?;
        assert_eq!(local.local(digest)?.digest(), digest);
        assert!(local.lookup(digest).is_err());
        db.execute("UPDATE vst_receipts SET snapshot=x'00'", [])?;
        assert!(product(&db, &p.id).is_err());
        Ok(())
    }

    #[tokio::test]
    async fn withdrawn_receipts_are_local_only_and_must_authenticate() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let lib = Library::new(tmp.path().join("profile"))?;
        let paths = Paths {
            user: tmp.path().join("user"),
            system: tmp.path().join("system"),
            store: tmp.path().join("backup"),
        };
        let db = &mut *lib.db.lock().await;
        handle(db, &paths, Action::Snapshot {}).await?;
        db.execute("INSERT INTO feed VALUES(2,?)", [SIGNED])?;
        let mut p = verify_feed(SIGNED)?.plugins.remove(0);
        let s = State {
            active: p.versions[0].digest().into(),
            auto: true,
            ..Default::default()
        };
        remember(db, &p, &s)?;
        db.execute("DELETE FROM feed", [])?;
        p.versions.clear();
        assert!(p.local(&s.active).is_err());
        load_receipts(db, &mut p, &s)?;
        assert_eq!(p.local(&s.active)?.digest(), s.active);
        assert!(p.lookup(&s.active).is_err());
        assert!(automatic(&p, &s).is_none());
        db.execute("UPDATE vst_receipts SET snapshot=x'00'", [])?;
        p.receipts.clear();
        load_receipts(db, &mut p, &s)?;
        assert!(p.local(&s.active).is_err());
        remember(db, &p, &State::default())?;
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM vst_receipts", [], |r| r
                .get::<_, u32>(0))?,
            0
        );
        Ok(())
    }
    #[test]
    fn host_approval_is_build_specific() -> Result<()> {
        let raw = include_bytes!("../../../tests/fixtures/plugins-signed.json");
        let mut feed = verify_feed(raw)?;
        let p = feed.plugins.iter_mut().find(|p| p.id == "lattice").unwrap();
        let mut s = State {
            active: p.versions.last().unwrap().digest().into(),
            auto: true,
            ..Default::default()
        };
        assert!(automatic(p, &s).is_none());
        let r = &mut p.versions[0];
        let proof = json!({"id":p.id,"tag":r.tag,"archiveSha256":r.digest(),"target":NATIVE,"host":HOST_NAME,"scope":"full","outcome":"pass","reviewer":"unit test","reference":"local","os":"test","hostVersion":"test"});
        for (k, v) in [
            ("outcome", "fail"),
            ("host", "REAPER"),
            ("scope", "smoke"),
            ("archiveSha256", "old"),
            ("target", "wrong"),
            ("reviewer", ""),
        ] {
            let mut other = proof.clone();
            other[k] = json!(v);
            r.builds
                .iter_mut()
                .find(|b| b.package.target == NATIVE)
                .unwrap()
                .results = vec![other];
            assert!(!r.approved());
        }
        r.builds
            .iter_mut()
            .find(|b| b.package.target == NATIVE)
            .unwrap()
            .results = vec![proof];
        assert!(r.approved());
        r.beta = true;
        assert!(!r.approved());
        r.beta = false;
        let compatible = r.compatible();
        assert_eq!(automatic(p, &s).is_some(), compatible);
        s.pin = true;
        assert!(automatic(p, &s).is_none());
        s.pin = false;
        s.auto = false;
        assert!(automatic(p, &s).is_none());
        Ok(())
    }
    #[tokio::test]
    #[ignore = "downloads published VST3 archives into a temporary profile"]
    async fn live_plugins() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().canonicalize()?;
        let lib = Library::new(root.join("Library/Application Support/test/developer-v1"))?;
        let mut paths = Paths::new(&lib.root)?;
        assert!(paths.user.starts_with(&root));
        paths.system = root.join("system");
        fs::create_dir(&paths.system)?;
        let db = &mut *lib.db.lock().await;
        let snapshot = handle(db, &paths, Action::Refresh {}).await?;
        assert_eq!(snapshot["warning"], "");
        let mut raw: Vec<u8> =
            db.query_row("SELECT snapshot FROM feed WHERE id=2", [], |r| r.get(0))?;
        let data = verify_feed(&raw)?;
        raw[50] ^= 1;
        assert!(verify_feed(&raw).is_err());
        for id in ["lattice", "cumulus", "marbls", "polyhedra"] {
            assert!(data.plugins.iter().any(|p| p.id == id));
        }
        for p in &data.plugins {
            let mut s = State::default();
            for r in p.versions.iter().rev() {
                if !r.compatible() {
                    assert!(
                        change(db, &paths, p, &mut s, "install", r.digest())
                            .await
                            .is_err()
                    );
                    eprintln!("Blocked {} {}", p.name, r.tag);
                    continue;
                }
                eprintln!("Installing {} {}", p.name, r.tag);
                change(db, &paths, p, &mut s, "install", r.digest()).await?;
                let dest = paths.dest(p);
                check(&dest, r)?;
                let unmanaged = State::default();
                assert_eq!(status(&paths, p, &unmanaged)?.as_deref(), Some(r.digest()));
                if s.backup.is_empty() {
                    s = unmanaged.clone();
                    change(db, &paths, p, &mut s, "adopt", r.digest()).await?;
                }
                let bin = r.binary(&dest);
                let bytes = fs::read(&bin)?;
                fs::write(&bin, b"local work")?;
                assert!(status(&paths, p, &unmanaged).is_err());
                assert!(
                    change(db, &paths, p, &mut s, "remove", r.digest())
                        .await
                        .is_err()
                );
                assert_eq!(fs::read(&bin)?, b"local work");
                fs::write(&bin, bytes)?;
                status(&paths, p, &s)?;
            }
            if s.active.is_empty() {
                continue;
            }
            let duplicate = paths.system.join(p.name_on_disk());
            fs::write(&duplicate, b"system copy")?;
            assert!(status(&paths, p, &s).is_err());
            assert_eq!(fs::read(&duplicate)?, b"system copy");
            fs::remove_file(duplicate)?;
            if p.id == "lattice" {
                for tag in ["v0.1.5", "v0.2.0"] {
                    let Some(r) = p.versions.iter().find(|v| v.tag == tag) else {
                        continue;
                    };
                    if r.compatible() && r.digest() != s.active {
                        s.pin = false;
                        change(db, &paths, p, &mut s, "install", r.digest()).await?;
                        eprintln!("Direct switch to {tag}");
                    }
                }
            }
            if !s.backup.is_empty() {
                for _ in 0..2 {
                    let back = s.backup.clone();
                    change(db, &paths, p, &mut s, "restore", &back).await?;
                    assert!(s.pin && s.active == back);
                    let saved = state(db, &p.id)?;
                    assert!(saved.pin && saved.active == back);
                    eprintln!("Restored {} offline and pinned", p.lookup(&back)?.tag);
                }
            }
            let digest = s.active.clone();
            db.execute("INSERT INTO vst_pending VALUES (?, '')", [&p.id])?;
            move_exclusive(&paths.dest(p), &paths.backup(p.lookup(&digest)?))?;
            recover(db, &paths, p, &s)?;
            change(db, &paths, p, &mut s, "remove", &digest).await?;
            assert!(!paths.dest(p).exists());
            eprintln!("{} passed", p.name);
        }
        Ok(())
    }
}

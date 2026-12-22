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
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Action {
    PluginSnapshot,
    PluginRefresh,
    PluginChange {
        id: String,
        operation: String,
        digest: String,
    },
    PluginSetting {
        id: String,
        setting: String,
        enabled: bool,
    },
}
#[derive(Default, Deserialize)]
struct Feed {
    sequence: u64,
    plugins: Vec<Plugin>,
}
#[derive(Deserialize)]
struct Plugin {
    id: String,
    repo: String,
    name: String,
    description: String,
    genre: String,
    versions: Vec<ReleaseInfo>,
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
        let mut min = [0; 3];
        for (n, s) in min.iter_mut().zip(self.native().package.min_os.split('.')) {
            *n = s.parse().unwrap_or(u32::MAX);
        }
        self.native().hold.is_empty() && platform::preflight::os_version() >= min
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
    fn name_on_disk(&self) -> String {
        format!("{}.vst3", self.name)
    }
}
fn verify_feed(raw: &[u8]) -> Result<Feed> {
    let env: Envelope = serde_json::from_slice(raw)?;
    let key = public_key(include_str!("../preview.pub").trim())?;
    let mut data: Feed = serde_json::from_slice(&env.authenticate(
        "mg.preview.plugins.v1",
        &key,
        catalog::envelope::ROOT,
    )?)?;
    let mut ids = HashSet::new();
    let mut roots = HashSet::new();
    for p in &mut data.plugins {
        if !catalog::valid_id(&p.id)
            || !ids.insert(p.id.clone())
            || p.repo != format!("MalevolentGods/{}-vst", p.id)
            || !catalog::build::safe_name(&p.name)
            || !roots.insert(p.name.to_lowercase())
            || p.versions.is_empty()
        {
            return Err("Invalid plugin registration".into());
        }
        let mut versions = HashSet::new();
        for r in &mut p.versions {
            let v = Version::parse(r.tag.strip_prefix('v').unwrap_or(&r.tag))?;
            r.beta |= !v.pre.is_empty();
            if !versions.insert(v)
                || r.builds
                    .iter()
                    .filter(|a| a.package.target == NATIVE)
                    .count()
                    != 1
            {
                return Err("Ambiguous plugin version".into());
            }
            let a = r.native();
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
            r.modules()?;
        }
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
fn idle(path: Option<&Path>) -> Result<()> {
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
        let class =
            p.versions[0].native().package.class_ids.as_ref().unwrap()[0].to_ascii_uppercase();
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
        Some(p.lookup(&s.active)?)
    };
    if exists(&dest)? {
        if let Some(r) = old
            && check(&dest, r).is_ok()
        {
            db.execute("DELETE FROM vst_pending WHERE id=?", [&p.id])?;
            return Ok(());
        }
        let r = p.lookup(&next)?;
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
    db.execute("DELETE FROM vst_pending WHERE id=?", [&p.id])?;
    Ok(())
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
async fn change(
    db: &mut Connection,
    paths: &Paths,
    p: &Plugin,
    s: &mut State,
    op: &str,
    digest: &str,
) -> Result<()> {
    let dest = paths.dest(p);
    paths.conflicts(p)?;
    let user = checked_dir(&paths.user)?;
    let store = checked_dir(&paths.store)?;
    let old = if s.active.is_empty() {
        None
    } else {
        Some(p.lookup(&s.active)?)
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
        let r = p.lookup(digest)?;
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
            save(db, &p.id, &updated)?;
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
            let url = format!(
                "https://github.com/{}/releases/download/{}/{}",
                p.repo, r.tag, b.parts[0].asset_name
            );
            let mut f = tempfile::tempfile_in(store.check()?)?;
            download(&url, b.archive_bytes, &mut f).await?;
            if f.metadata()?.len() != b.archive_bytes || hash(&mut f)? != digest {
                return Err("Plugin checksum mismatch".into());
            }
            let (tmp, _) = extract(&mut f, b, store.check()?)?;
            let src = tmp.path().join(&b.root_name);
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
    db.execute(
        "INSERT INTO vst_pending VALUES (?,?)",
        params![p.id, updated.active],
    )?;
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
        save(&tx, &p.id, &updated)?;
        tx.execute("DELETE FROM vst_pending WHERE id=?", [&p.id])?;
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
        && let Ok(r) = p.lookup(&previous)
    {
        discard(paths, r)?
    }
    Ok(())
}

fn status(paths: &Paths, p: &Plugin, s: &State) -> Result<Option<String>> {
    paths.conflicts(p)?;
    let dest = paths.dest(p);
    if !s.active.is_empty() {
        check(&dest, p.lookup(&s.active)?)?;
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
async fn refresh(db: &mut Connection, old: &[u8]) -> Result<Feed> {
    let mut bytes = vec![];
    download(FEED, 24 << 20, &mut bytes).await?;
    let new = verify_feed(&bytes)?;
    if !old.is_empty() {
        let previous = verify_feed(old)?;
        if new.sequence < previous.sequence || (new.sequence == previous.sequence && old != bytes) {
            return Err("Rejected older plugin feed".into());
        }
    }
    db.execute("REPLACE INTO feed VALUES (2,?)", [bytes])?;
    Ok(new)
}
async fn handle(db: &mut Connection, paths: &Paths, action: Action) -> Result<Value> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS vst_state(id TEXT PRIMARY KEY,data TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS vst_pending(id TEXT PRIMARY KEY,target TEXT NOT NULL);",
    )?;
    let raw: Vec<u8> = db
        .query_row("SELECT snapshot FROM feed WHERE id=2", [], |r| r.get(0))
        .optional()?
        .unwrap_or_default();
    let mut warning = String::new();
    let mut fresh = false;
    let data = if matches!(action, Action::PluginRefresh)
        || matches!(&action,Action::PluginChange{operation,..} if operation=="install"||operation=="adopt")
    {
        match refresh(db, &raw).await {
            Ok(d) => {
                fresh = matches!(action, Action::PluginRefresh);
                Some(d)
            }
            Err(e) => {
                if matches!(action, Action::PluginChange { .. }) {
                    return Err(format!("Refresh required before installing. {e}").into());
                }
                warning = format!("Plugin refresh failed. Showing cached builds. {e}");
                None
            }
        }
    } else {
        None
    };
    let data = match data {
        Some(d) => d,
        None if raw.is_empty() => Feed::default(),
        None => verify_feed(&raw)?,
    };
    if let Action::PluginChange { id, .. } | Action::PluginSetting { id, .. } = &action
        && !data.plugins.iter().any(|p| p.id == *id)
    {
        return Err("Plugin unavailable. Refresh the catalog.".into());
    }
    let mut rows = vec![];
    for p in &data.plugins {
        let mut s = state(db, &p.id)?;
        let recovery = recover(db, paths, p, &s);
        let mut note = String::new();
        if recovery.is_ok() {
            match &action {
                Action::PluginSetting {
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
                Action::PluginChange {
                    id,
                    operation,
                    digest,
                } if *id == p.id => {
                    if !matches!(
                        operation.as_str(),
                        "remove" | "install" | "restore" | "adopt"
                    ) {
                        return Err("Invalid action".into());
                    }
                    change(db, paths, p, &mut s, operation, digest).await?;
                }
                _ if fresh => {
                    if let Some(r) = automatic(p, &s)
                        && let Err(e) = change(db, paths, p, &mut s, "auto", r.digest()).await
                    {
                        note = format!("Update deferred. {e}")
                    }
                }
                _ => {}
            }
        }
        let (adopt, conflict) = match recovery.and_then(|_| status(paths, p, &s)) {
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
        rows.push(json!({"id":p.id,"title":p.name,"genre":p.genre,"description":p.description,"repo":p.repo,"path":paths.dest(p),
        "state":s,"versions":versions,"adopt":adopt,"conflict":conflict,"note":note,"host":HOST_NAME}));
    }
    Ok(json!({"plugins":rows,"warning":warning,"sequence":data.sequence}))
}
pub async fn dispatch(library: &Library, action: Action) -> Result<Value> {
    let mut db = library.db.lock().await;
    handle(&mut db, &Paths::new(&library.root)?, action).await
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let snapshot = handle(db, &paths, Action::PluginRefresh).await?;
        assert_eq!(snapshot["warning"], "");
        let mut raw: Vec<u8> =
            db.query_row("SELECT snapshot FROM feed WHERE id=2", [], |r| r.get(0))?;
        let data = verify_feed(&raw)?;
        raw[50] ^= 1;
        assert!(verify_feed(&raw).is_err());
        assert_eq!(data.plugins.len(), 4);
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
                    let r = p.versions.iter().find(|v| v.tag == tag).unwrap();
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

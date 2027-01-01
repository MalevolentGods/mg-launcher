//! Local actions resolve only native IDs and previously authenticated receipts.
use super::*;
use manager::queue;
use platform::roots::{Root, move_exclusive, read_unique};
use rusqlite::Transaction;

pub(super) fn retain(
    tx: &Transaction<'_>,
    product: &str,
    digest: &str,
    prior: Option<&str>,
    tag: &str,
    raw: &[u8],
    op: &str,
) -> Result<()> {
    tx.execute(
        "DELETE FROM mg_saved WHERE product=? AND digest NOT IN (?,?)",
        params![product, digest, prior.unwrap_or("")],
    )?;
    tx.execute("INSERT OR REPLACE INTO mg_saved SELECT ?,?,?,operation,? FROM mg_jobs WHERE operation=? AND token IS NOT NULL",params![product,digest,tag,raw,op])?;
    Ok(())
}
pub(super) fn declined(db: &Connection, product: &str, digest: &str) -> Result<bool> {
    Ok(db
        .prepare("SELECT 1 FROM mg_preferences WHERE product=? AND declined=?")?
        .exists([product, digest])?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Verify,
    Repair,
    Restore,
    Reveal,
    Favorite,
    Decline,
    Reapprove,
    Recover,
}

pub(super) fn decorate(db: &Connection, row: &mut Value) -> Result<()> {
    let product = row["id"].as_str().ok_or("Missing product")?.to_owned();
    let (favorite, decline): (bool, Option<String>) = db
        .query_row(
            "SELECT favorite,declined FROM mg_preferences WHERE product=?",
            [&product],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .unwrap_or_default();
    row["favorite"] = json!(favorite);
    row["declined"] = json!(decline);
    let active = if let Some(id) = product.strip_prefix("games:") {
        installed(db, id)?.map(|b| b.archive_sha256)
    } else {
        row["details"]["state"]["active"]
            .as_str()
            .map(str::to_owned)
    };
    if let Some(active) = active.filter(|v| !v.is_empty()) {
        row["activeDigest"] = json!(active);
        row["repairable"] = json!(
            db.prepare("SELECT 1 FROM mg_saved WHERE product=? AND digest=?")?
                .exists([&product, &active])?
        );
        if product.starts_with("games:") {
            row["localBackup"] = db
                .query_row(
                    "SELECT tag,digest FROM mg_saved WHERE product=? AND digest<>?",
                    [&product, &active],
                    |r| Ok(json!({"tag":r.get::<_,String>(0)?,"digest":r.get::<_,String>(1)?})),
                )
                .optional()?
                .unwrap_or(Value::Null);
        }
    }
    Ok(())
}

pub(super) fn archive_path(
    db: &Connection,
    root: &Path,
    product: &str,
    b: &Build,
) -> Result<PathBuf> {
    let token: String = db.query_row(
        "SELECT token FROM mg_saved JOIN mg_jobs USING(operation) WHERE product=? AND digest=?",
        [product, &b.archive_sha256],
        |r| r.get(0),
    )?;
    Ok(jobs::path(root, token.parse()?))
}
pub(super) fn archive(path: &Path, b: &Build) -> Result<File> {
    let mut f = read_unique(path)?;
    if f.metadata()?.len() != b.archive_bytes || hash(&mut f)? != b.archive_sha256 {
        return Err("The saved package failed verification.".into());
    }
    Ok(f)
}

// Repair is additive and repeatable. Validate the whole existing tree before
// filling any missing file. Never overwrite changed files or follow links.
pub(super) fn fill_missing(base: &Path, stage: &Path) -> Result<()> {
    let parent = base.parent().ok_or("Invalid repair path")?;
    let root = Root::portable(parent)?;
    if root.check()? != parent {
        return Err("Redirected repair path".into());
    }
    // A missing file or whole package is published in one exclusive rename.
    // Never interpret a dangling link as an absent path.
    let existing = match base.symlink_metadata() {
        Ok(m) if m.is_dir() => Some(Root::portable(base)?),
        Ok(_) => None,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let mut missing = vec![];
    let mut dirs = vec![PathBuf::new()];
    while let Some(rel) = dirs.pop() {
        // Joining an empty path adds a slash and follows directory symlinks.
        let (src, dst) = if rel.as_os_str().is_empty() {
            (stage.to_owned(), base.to_owned())
        } else {
            (stage.join(&rel), base.join(&rel))
        };
        let kind = src.symlink_metadata()?.file_type();
        if !kind.is_dir() && !kind.is_file() {
            return Err("Unexpected repair source".into());
        }
        let meta = match dst.symlink_metadata() {
            Ok(m) => Some(m),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        if let Some(meta) = meta {
            if meta.is_symlink() || dst.canonicalize()? != dst || meta.is_dir() != src.is_dir() {
                return Err("Unexpected installation path".into());
            }
            if meta.is_dir() {
                for entry in dst.read_dir()? {
                    if !src.join(entry?.file_name()).try_exists()? {
                        return Err("Extra files found. Back them up before repair.".into());
                    }
                }
            } else if hash(&mut read_unique(&dst)?)? != hash(&mut read_unique(&src)?)? {
                return Err("Changed files found. Preserve them before repair.".into());
            }
        } else {
            missing.push(rel.clone());
        }
        if src.is_dir() {
            for entry in src.read_dir()? {
                dirs.push(rel.join(entry?.file_name()));
            }
        }
    }
    for rel in missing {
        root.check()?;
        if rel.as_os_str().is_empty() {
            move_exclusive(stage, base)?;
            return Ok(());
        }
        let dst = existing
            .as_ref()
            .ok_or("Missing repair directory")?
            .check()?
            .join(&rel);
        let parent = dst.parent().ok_or("Invalid repair path")?;
        if parent.canonicalize()? != parent {
            return Err("Redirected repair path".into());
        }
        let src = stage.join(rel);
        if src.is_dir() {
            fs::create_dir(dst)?;
        } else {
            move_exclusive(&src, &dst)?;
        }
    }
    Ok(())
}
pub(super) fn reveal(dir: &Path) -> Result<()> {
    let root = Root::portable(dir)?;
    let path = root.check()?;
    if path != dir {
        return Err("Redirected installation path".into());
    }
    #[cfg(not(test))]
    {
        #[cfg(target_os = "macos")]
        let mut child = std::process::Command::new("/usr/bin/open")
            .arg(path)
            .spawn()?;
        #[cfg(windows)]
        let mut child = std::process::Command::new(
            PathBuf::from(std::env::var_os("SystemRoot").ok_or("Missing system folder")?)
                .join("explorer.exe"),
        )
        .arg(
            path.to_str()
                .ok_or("Invalid folder")?
                .trim_start_matches(r"\\?\"),
        )
        .spawn()?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
    Ok(())
}

impl Library {
    pub(super) async fn maintain(
        &self,
        product: String,
        action: Action,
        digest: String,
        review: String,
    ) -> Result<Value> {
        let db = self.db.lock().await;
        let (source, id) = product.split_once(':').ok_or("Unknown product")?;
        if !matches!(source, "games" | "plugins") || !catalog::valid_id(id) {
            return Err("Invalid product".into());
        }
        if matches!(action, Action::Recover) {
            if db.prepare("SELECT 1 FROM mg_operations WHERE product=? AND phase='prepared' AND guidance IS NULL")?.exists([&product])?{return Err("Operation is running.".into())}
            self.recover_product(&db, &product)?;
            return Ok(json!(true));
        }
        if jobs::review(&db, &product)? != review {
            return Err("Product changed. Review again.".into());
        }
        match action {
            Action::Favorite => {
                db.execute("INSERT INTO mg_preferences(product,favorite) VALUES(?,1) ON CONFLICT(product) DO UPDATE SET favorite=1-favorite",[product])?;
                return Ok(json!(true));
            }
            Action::Decline | Action::Reapprove => {
                if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err("Invalid build".into());
                }
                if matches!(action, Action::Reapprove) && !declined(&db, &product, &digest)? {
                    return Err("Skipped build changed. Review again.".into());
                }
                db.execute("INSERT INTO mg_preferences(product,declined) VALUES(?,?) ON CONFLICT(product) DO UPDATE SET declined=excluded.declined",params![product,matches!(action,Action::Decline).then_some(digest)])?;
                if source == "games" {
                    self.changes.lock().await.game_notes.remove(id);
                }
                return Ok(json!(true));
            }
            _ => {}
        }
        if db
            .prepare("SELECT 1 FROM mg_operations WHERE product=? AND phase='prepared'")?
            .exists([&product])?
        {
            return Err("Finish the current operation first.".into());
        }
        let restore = matches!(action, Action::Restore);
        let (name, work) = if source == "plugins" {
            plugins::maintenance_work(&db, &self.root, id, &action, &digest)
                .inspect_err(|_| self.invalidate_plugins())?
        } else {
            game_work(&db, &self.root, id, &action, &digest)?
        };
        if matches!(action, Action::Reveal) {
            drop(db);
            tokio::task::spawn_blocking(work).await??;
            return Ok(json!(true));
        }
        let op = {
            let tx = db.unchecked_transaction()?;
            let op = queue::begin(
                &tx,
                &product,
                &name,
                match action {
                    Action::Repair => "repair",
                    Action::Restore => "restore",
                    _ => "verify",
                },
            )?;
            tx.execute("UPDATE mg_operations SET guidance=NULL WHERE id=?", [&op])?;
            tx.commit()?;
            op
        };
        drop(db);
        self.changed().await;
        let result = async {
            let prepared = tokio::task::spawn_blocking(work).await;
            let db = self.db.lock().await;
            // A failed verify can discover external changes and a failed
            // repair can have restored some files before it stopped.
            if source == "plugins" {
                self.invalidate_plugins();
            }
            let prepared = prepared??;
            // Review covers the signed feed, installed digest/receipt and policy.
            if jobs::review(&db, &product)? != review {
                return Err("Product changed during maintenance.".into());
            }
            if let Some((stage, raw, tag)) = prepared {
                let data = verify(&raw)?;
                let game = data.game(id)?;
                let rescued = self
                    .publish_game(
                        db,
                        game,
                        &tag,
                        &raw,
                        stage.path(),
                        games::Publication::Restore(&op, &review),
                    )
                    .await?;
                return Ok(json!({"preserved":rescued}));
            }
            let tx = db.unchecked_transaction()?;
            queue::finish(&tx, &op, true)?;
            tx.commit()?;
            Ok(json!(true))
        }
        .await;
        if result.is_err() {
            let db = self.db.lock().await;
            // A failed publication retains its journal for explicit recovery.
            if restore
                && db
                    .prepare("SELECT 1 FROM mg_game_cleanup WHERE operation=?")?
                    .exists([&op])?
            {
                db.execute("UPDATE mg_operations SET guidance='Retry recovery after closing the program.' WHERE id=?",[&op])?;
            } else {
                db.execute(
                    "UPDATE mg_operations SET phase='cancelled' WHERE id=? AND phase='prepared'",
                    [&op],
                )?;
            }
        }
        result
    }
}

type StagedGame = (tempfile::TempDir, Vec<u8>, String);
pub(super) type Work = Box<dyn FnOnce() -> Result<Option<StagedGame>> + Send>;
fn game_work(
    db: &Connection,
    root: &Path,
    id: &str,
    action: &Action,
    digest: &str,
) -> Result<(String, Work)> {
    let active = installed(db, id)?.ok_or("Product not installed")?;
    let product = format!("games:{id}");
    let root = root.to_owned();
    if matches!(action, Action::Restore) {
        let (raw, tag): (Vec<u8>, String) = db.query_row(
            "SELECT receipt,tag FROM mg_saved WHERE product=? AND digest=?",
            [&product, digest],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let data = verify(&raw)?;
        let game = data.game(id)?;
        let build = game.release(&tag)?.build()?.clone();
        if build.archive_sha256 != digest
            || !meets_minimum(&build)
            || digest == active.archive_sha256
        {
            return Err("Backup changed".into());
        }
        let path = archive_path(db, &root, &product, &build)?;
        return Ok((
            game.name.clone(),
            Box::new(move || {
                let mut file = archive(&path, &build)?;
                let (stage, _) = extract(&mut file, &build, &root)?;
                save_inventory(&mut file, stage.path())?;
                check_architecture(&stage.path().join(&build.root_name), &build)?;
                Ok(Some((stage, raw, tag)))
            }),
        ));
    }
    if active.archive_sha256 != digest {
        return Err("Installation changed".into());
    }
    let dir = root.join(digest);
    let name = verify(
        &db.query_row("SELECT receipt FROM installed WHERE id=?", [id], |r| {
            r.get::<_, Vec<u8>>(0)
        })?,
    )?
    .game(id)?
    .name
    .clone();
    let path = matches!(action, Action::Repair)
        .then(|| archive_path(db, &root, &product, &active))
        .transpose()?;
    let show = matches!(action, Action::Reveal);
    Ok((
        name,
        Box::new(move || {
            if show {
                reveal(&dir)?;
                return Ok(None);
            }
            if let Some(path) = path {
                let mut file = archive(&path, &active)?;
                let (stage, _) = extract(&mut file, &active, &root)?;
                save_inventory(&mut file, stage.path())?;
                check_architecture(&stage.path().join(&active.root_name), &active)?;
                game_idle(&root, &active)?;
                fill_missing(&dir, stage.path())?;
            }
            let bundle = Library::check_game(&root, &active)?;
            check_architecture(&bundle, &active)?;
            Ok(None)
        }),
    ))
}

pub(super) fn game_idle(root: &Path, b: &Build) -> Result<()> {
    let exe = root
        .join(&b.archive_sha256)
        .join(&b.root_name)
        .join(b.entry.as_ref().ok_or("Missing entry")?);
    platform::launch::ensure_idle(&[exe]).map_err(|_| "Close the running program first".into())
}
fn check_architecture(bundle: &Path, b: &Build) -> Result<()> {
    if !platform::trust::architecture(&fs::read(
        bundle.join(b.entry.as_ref().ok_or("Missing entry")?),
    )?) {
        return Err("Incompatible executable".into());
    }
    Ok(())
}

pub(super) fn refreshed(tx: &Transaction<'_>, id: i64) -> Result<()> {
    tx.execute("INSERT INTO mg_feeds(id,success,retry) VALUES(?,?,NULL) ON CONFLICT(id) DO UPDATE SET success=excluded.success,retry=NULL,failures=0",[id,jobs::now()])?;
    Ok(())
}

#[cfg(test)]
#[test]
fn repair_preflights_before_restoring_any_files() -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let base = scratch.path().canonicalize()?.join("installed");
    let stage = scratch.path().join("stage");
    fs::create_dir(&base)?;
    fs::create_dir(&stage)?;
    fs::write(stage.join("missing"), "restore")?;
    fs::write(stage.join("existing"), "original")?;
    fs::write(base.join("existing"), "changed")?;
    assert!(fill_missing(&base, &stage).is_err());
    assert!(!base.join("missing").exists());
    assert_eq!(fs::read(base.join("existing"))?, b"changed");
    fs::write(base.join("existing"), "original")?;
    fs::write(base.join("save"), "personal")?;
    assert!(fill_missing(&base, &stage).is_err());
    assert!(!base.join("missing").exists());
    assert_eq!(fs::read(base.join("save"))?, b"personal");
    Ok(())
}

#[test]
fn repair_handles_absent_tree_and_single_module() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().canonicalize()?;
    let src = root.join("source");
    let dst = root.join("module.vst3");
    fs::write(&src, b"module")?;
    fill_missing(&dst, &src)?;
    assert_eq!(fs::read(&dst)?, b"module");
    fs::write(&src, b"other")?;
    assert!(fill_missing(&dst, &src).is_err());
    assert_eq!(fs::read(&dst)?, b"module");
    let stage = root.join("tree");
    fs::create_dir(&stage)?;
    fs::write(stage.join("file"), "contents")?;
    let dest = root.join("game");
    fill_missing(&dest, &stage)?;
    assert_eq!(fs::read(dest.join("file"))?, b"contents");
    Ok(())
}

#[cfg(unix)]
#[test]
fn dangling_link_stops_repair_before_any_writes() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().canonicalize()?;
    let src = root.join("src");
    let dst = root.join("dst");
    fs::create_dir(&src)?;
    fs::create_dir(&dst)?;
    fs::write(src.join("missing"), "new")?;
    fs::write(src.join("linked"), "file")?;
    std::os::unix::fs::symlink("absent", dst.join("linked"))?;
    assert!(fill_missing(&dst, &src).is_err());
    assert!(!dst.join("missing").exists());
    assert!(dst.join("linked").is_symlink());
    Ok(())
}

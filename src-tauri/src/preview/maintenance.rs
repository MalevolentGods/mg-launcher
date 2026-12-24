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

pub(super) fn archive(db: &Connection, root: &Path, product: &str, b: &Build) -> Result<File> {
    let token: String = db.query_row(
        "SELECT token FROM mg_saved JOIN mg_jobs USING(operation) WHERE product=? AND digest=?",
        [product, &b.archive_sha256],
        |r| r.get(0),
    )?;
    let mut f = read_unique(&jobs::path(root, token.parse()?))?;
    if f.metadata()?.len() != b.archive_bytes || hash(&mut f)? != b.archive_sha256 {
        return Err("The saved package failed verification.".into());
    }
    Ok(f)
}

// Repair is additive and repeatable. Validate the whole existing tree before
// filling any missing file. Never overwrite changed files or follow links.
pub(super) fn fill_missing(base: &Path, stage: &Path) -> Result<()> {
    let root = Root::portable(base)?;
    let mut missing = vec![];
    let mut dirs = vec![PathBuf::new()];
    while let Some(rel) = dirs.pop() {
        let src = stage.join(&rel);
        let dst = base.join(&rel);
        let kind = src.symlink_metadata()?.file_type();
        if !kind.is_dir() && !kind.is_file() {
            return Err("Unexpected repair source".into());
        }
        if dst.try_exists()? {
            let meta = dst.symlink_metadata()?;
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
        let dst = root.check()?.join(&rel);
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
fn reveal(dir: &Path) -> Result<()> {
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
            if db.prepare("SELECT 1 FROM mg_operations o JOIN mg_jobs j ON j.operation=o.id WHERE product=? AND phase='prepared' AND state='replacing' AND guidance IS NULL")?.exists([&product])?{return Err("Replacement is running.".into())}
            if source == "games" {
                self.recover_game(&db, id)?;
            } else {
                plugins::retry_recovery(&db, &self.root, id)?;
            }
            jobs::collect(&db, &self.root)?;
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
        if source == "plugins" {
            let dir = plugins::maintain(&db, &self.root, id, &action, &digest)?;
            if matches!(action, Action::Reveal) {
                reveal(&dir)?;
            }
            return Ok(json!(true));
        }
        let active = installed(&db, id)?.ok_or("Game not installed")?;
        if matches!(action, Action::Restore) {
            self.check(&active)?;
            let (raw, tag): (Vec<u8>, String) = db.query_row(
                "SELECT receipt,tag FROM mg_saved WHERE product=? AND digest=?",
                [&product, &digest],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let data = verify(&raw)?;
            let game = data.game(id)?;
            let build = game.release(&tag)?.build()?;
            if build.archive_sha256 != digest
                || !meets_minimum(build)
                || digest == active.archive_sha256
            {
                return Err("Backup changed".into());
            }
            let mut file = archive(&db, &self.root, &product, build)?;
            let (stage, _) = extract(&mut file, build, &self.root)?;
            save_inventory(&mut file, stage.path())?;
            if !platform::trust::architecture(&fs::read(
                stage
                    .path()
                    .join(&build.root_name)
                    .join(build.entry.as_ref().ok_or("Missing entry")?),
            )?) {
                return Err("Incompatible backup".into());
            }
            self.publish_game(db, game, &tag, &raw, stage.path(), None)
                .await?;
            return Ok(json!(true));
        }
        if active.archive_sha256 != digest {
            return Err("Installation changed".into());
        }
        let dir = self.root.join(&digest);
        if matches!(action, Action::Reveal) {
            reveal(&dir)?;
            return Ok(json!(true));
        }
        let tx = db.unchecked_transaction()?;
        let repair = matches!(action, Action::Repair);
        let name = verify(&tx.query_row(
            "SELECT receipt FROM installed WHERE id=?",
            [id],
            |r| r.get::<_, Vec<u8>>(0),
        )?)?
        .game(id)?
        .name
        .clone();
        let op = queue::begin(
            &tx,
            &product,
            &name,
            if repair { "repair" } else { "verify" },
        )?;
        if repair {
            let mut file = archive(&tx, &self.root, &product, &active)?;
            let (stage, _) = extract(&mut file, &active, &self.root)?;
            save_inventory(&mut file, stage.path())?;
            let exe = dir
                .join(&active.root_name)
                .join(active.entry.as_ref().ok_or("Missing entry")?);
            platform::launch::ensure_idle(&[exe]).map_err(|_| "Close the running game first")?;
            fill_missing(&dir, stage.path())?;
        }
        let bundle = self.check(&active)?;
        let exe = bundle.join(active.entry.as_ref().ok_or("Missing entry")?);
        if !platform::trust::architecture(&fs::read(exe)?) {
            return Err("Incompatible game executable".into());
        }
        queue::finish(&tx, &op, true)?;
        tx.commit()?;
        Ok(json!(true))
    }
}

pub(super) fn refreshed(tx: &Transaction<'_>, id: i64) -> Result<()> {
    tx.execute("INSERT INTO mg_feeds(id,success,retry) VALUES(?,?,NULL) ON CONFLICT(id) DO UPDATE SET success=excluded.success,retry=NULL",[id,jobs::now()])?;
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

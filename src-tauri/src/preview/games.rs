//! Until the receipt transaction commits, the outgoing tree remains in place.
//! The journal points at the incoming tree before commit and the outgoing
//! tree afterwards. Recovery therefore only ever removes an unreferenced tree.
use super::*;
use manager::queue;
use platform::roots::{Root, move_exclusive};
use rusqlite::Transaction;

#[derive(Default, serde::Serialize)]
pub(super) struct Policy {
    pub auto: bool,
    pub pin: bool,
}
pub(super) fn policy(db: &Connection, id: &str) -> Result<Policy> {
    Ok(db
        .query_row(
            "SELECT automatic,pinned FROM mg_game_policy WHERE id=?",
            [id],
            |r| {
                Ok(Policy {
                    auto: r.get(0)?,
                    pin: r.get(1)?,
                })
            },
        )
        .optional()?
        .unwrap_or_default())
}
pub(super) fn set_policy(
    db: &Connection,
    id: &str,
    setting: GameSetting,
    enabled: bool,
) -> Result<()> {
    let tx = db.unchecked_transaction()?;
    installed(&tx, id)?.ok_or("Install the product first")?;
    let mut p = policy(&tx, id)?;
    match setting {
        GameSetting::Auto => p.auto = enabled,
        GameSetting::Pin => p.pin = enabled,
    }
    tx.execute(
        "REPLACE INTO mg_game_policy VALUES(?,?,?)",
        params![id, p.auto, p.pin],
    )?;
    let product = format!("games:{id}");
    let pending: Option<(String, String, String)> = tx
        .query_row(
            "SELECT operation,selection,state FROM mg_jobs JOIN mg_operations ON operation=id
         WHERE product=? AND phase='prepared'",
            [&product],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    if let Some((op, raw, state)) = pending {
        if state == "replacing" {
            return Err("Replacement in progress".into());
        }
        if p.pin || (!p.auto && serde_json::from_str::<jobs::Selection>(&raw)?.automatic) {
            queue::finish(&tx, &op, false)?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub(super) fn automatic(db: &Connection, game: &Game) -> Result<Option<jobs::Selection>> {
    let p = policy(db, &game.id)?;
    if !p.auto || p.pin {
        return Ok(None);
    }
    // The current catalog authorizes the target. It may no longer list
    // the installed version, which is authenticated by its own receipt.
    let Some((old, _)) = installed_game(db, &game.id)? else {
        return Ok(None);
    };
    for r in &game.versions {
        let build = r.build()?;
        if !r.beta && meets_minimum(build) && r.version()? > old {
            return Ok(Some(jobs::Selection {
                product: format!("games:{}", game.id),
                tag: r.tag.clone(),
                digest: build.archive_sha256.clone(),
                automatic: true,
                batch: false,
            }));
        }
    }
    Ok(None)
}

fn enqueue_automatic(db: &Connection, root: &Path, game: &Game) -> Result<Option<jobs::Attempt>> {
    let Some(selection) = automatic(db, game)? else {
        return Ok(None);
    };
    // Declines and existing operations are normal reasons to skip a check.
    if maintenance::declined(db, &selection.product, &selection.digest)?
        || db
            .prepare("SELECT 1 FROM mg_operations WHERE product=? AND phase='prepared'")?
            .exists([&selection.product])?
    {
        return Ok(None);
    }
    Ok(jobs::enqueue(db, root, uuid::Uuid::new_v4(), &selection, None)?.1)
}

impl Library {
    pub(super) async fn schedule_game_updates(self: &Arc<Self>) -> Result<()> {
        let db = self.db.lock().await;
        let mut notes = std::collections::HashMap::new();
        for game in Self::cached(&db)?.1.games {
            match enqueue_automatic(&db, &self.root, &game) {
                Ok(Some(job)) => self.schedule(job),
                Ok(None) => {}
                Err(e) => {
                    notes.insert(game.id, format!("Automatic update deferred. {e}"));
                }
            }
        }
        self.changes.lock().await.game_notes = notes;
        Ok(())
    }
}

fn record_outgoing(
    tx: &Transaction<'_>,
    root: &Path,
    id: &str,
    op: &str,
    old: &Build,
) -> Result<()> {
    let (volume, file) = Root::portable(&root.join(&old.archive_sha256))?.identity();
    let n = tx.execute(
        "INSERT INTO mg_game_cleanup SELECT id,?,tag,receipt,?,? FROM installed WHERE id=?",
        params![op, volume.to_string(), file.to_string(), id],
    )?;
    if n != 1 {
        return Err("Installation changed".into());
    }
    Ok(())
}

pub(super) enum Publication<'a> {
    Transfer(&'a str),
    Restore(&'a str, &'a str),
}

impl VerifiedTree {
    fn remove(self, dir: &Root) -> Result<()> {
        dir.check()?;
        for file in self.files {
            fs::remove_file(file)?;
        }
        if self.extra.is_some() {
            // Older launchers committed the receipt change before detecting
            // empty extra folders. Keep the remaining directory structure
            // outside the install slot, with no recursive deletion.
            let from = dir.check()?;
            let saved = from.with_file_name(format!("recovered-{}", uuid::Uuid::new_v4()));
            move_exclusive(from, &saved)?;
        } else {
            for folder in self.folders.into_iter().rev() {
                fs::remove_dir(folder)?;
            }
        }
        Ok(())
    }
}

impl Library {
    pub(super) async fn publish_game(
        &self,
        db: tokio::sync::MutexGuard<'_, Connection>,
        game: &Game,
        tag: &str,
        receipt: &[u8],
        stage: &Path,
        publication: Publication<'_>,
    ) -> Result<Option<PathBuf>> {
        let id = &game.id;
        let release = game.release(tag)?;
        let build = release.build()?;
        let target = release.version()?;
        let prior = installed_game(&db, id)?;
        // Legacy transfers are labelled "switch" in the operation journal.
        let rollback = prior.as_ref().is_some_and(|(version, _)| version > &target);
        let old = prior.map(|(_, build)| build);
        let dest = self.root.join(&build.archive_sha256);
        match dest.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            _ => {
                return Err(
                    "Destination occupied. Preserve the existing installation folder before retrying."
                        .into(),
                );
            }
        }
        let (volume, file) = Root::portable(stage)?.identity();
        let (op, review) = match publication {
            Publication::Transfer(op) => (op, None),
            Publication::Restore(op, review) => (op, Some(review)),
        };
        {
            let tx = db.unchecked_transaction()?;
            if review.is_none() {
                jobs::replacing(&tx, op)?;
            }
            tx.execute(
                "INSERT INTO mg_game_cleanup VALUES(?,?,?,?,?,?)",
                params![id, op, tag, receipt, volume.to_string(), file.to_string()],
            )?;
            tx.commit()?;
        }
        move_exclusive(stage, &dest)?;
        drop(db);
        self.changed().await;
        let root = self.root.clone();
        let incoming = build.clone();
        let outgoing = old.clone();
        tokio::task::spawn_blocking(move || -> Result<()> {
            Self::check_game(&root, &incoming)?;
            if let Some(old) = outgoing {
                maintenance::game_idle(&root, &old)?;
            }
            Ok(())
        })
        .await??;
        let db = self.db.lock().await;
        if let Some(review) = review {
            if jobs::review(&db, &format!("games:{id}"))? != review {
                return Err("Installation changed during restore".into());
            }
        } else if Self::cached(&db)?.0 != receipt {
            // The database was unlocked for verification. Never publish a
            // transfer authorized by a feed that has since been replaced.
            return Err("Catalog changed during replacement. Retry recovery.".into());
        }
        {
            let tx = db.unchecked_transaction()?;
            tx.execute("DELETE FROM mg_game_cleanup WHERE operation=?", [&op])?;
            if let Some(old) = &old {
                match self.root.join(&old.archive_sha256).symlink_metadata() {
                    Err(e) if review.is_some() && e.kind() == std::io::ErrorKind::NotFound => (),
                    Ok(m) if m.is_dir() && !m.is_symlink() => {
                        record_outgoing(&tx, &self.root, id, op, old)?
                    }
                    _ => return Err("Unexpected outgoing installation path".into()),
                }
            }
            tx.execute(
                "REPLACE INTO installed VALUES (?,?,?)",
                params![id, tag, receipt],
            )?;
            if review.is_some() || rollback {
                tx.execute("INSERT INTO mg_game_policy(id,pinned) VALUES(?,1) ON CONFLICT(id) DO UPDATE SET pinned=1",[id])?;
            }
            maintenance::retain(
                &tx,
                &format!("games:{id}"),
                &build.archive_sha256,
                old.as_ref().map(|b| b.archive_sha256.as_str()),
                tag,
                receipt,
                op,
            )?;
            queue::finish(&tx, op, true)?;
            tx.commit()?;
        }
        self.changes.lock().await.game_notes.remove(id);
        if review.is_some()
            && let Some(old) = old
        {
            let saved = self.detach_outgoing(&db, id, op, &old)?;
            drop(db);
            if let Some(path) = saved {
                return tokio::task::spawn_blocking(move || Self::preserve_damaged(path, &old))
                    .await?;
            }
            return Ok(None);
        }
        self.recover_game(&db, id)?;
        Ok(None)
    }

    // Only detach after the new receipt commits. A crash before the rename
    // leaves the old tree journaled. A crash afterwards leaves it preserved.
    fn detach_outgoing(
        &self,
        db: &Connection,
        id: &str,
        op: &str,
        old: &Build,
    ) -> Result<Option<PathBuf>> {
        let Some((vol, file)) = db
            .query_row(
                "SELECT volume,file_id FROM mg_game_cleanup WHERE product=? AND operation=?",
                [id, op],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()?
        else {
            return Ok(None);
        };
        let from = self.root.join(&old.archive_sha256);
        let saved = self.root.join(format!("recovered-{id}-{op}"));
        match from.symlink_metadata() {
            Ok(_) => {
                self.ensure_unreferenced(db, old)?;
                let dir =
                    Root::reconnect(uuid::Uuid::new_v4(), &from, (vol.parse()?, file.parse()?))?;
                maintenance::game_idle(&self.root, old)?;
                move_exclusive(dir.check()?, &saved)?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                db.execute("DELETE FROM mg_game_cleanup WHERE operation=?", [op])?;
                return Ok(None);
            }
            Err(e) => return Err(e.into()),
        }
        db.execute("DELETE FROM mg_game_cleanup WHERE operation=?", [op])?;
        Ok(Some(saved))
    }

    fn preserve_damaged(path: PathBuf, old: &Build) -> Result<Option<PathBuf>> {
        let dir = Root::portable(&path)?;
        let Ok((_, tree)) = Self::check_game_at(path.clone(), old) else {
            return Ok(Some(path));
        };
        if tree.extra.is_some() {
            return Ok(Some(path));
        }
        tree.remove(&dir)?;
        Ok(None)
    }

    pub(super) fn remove_game(&self, db: &Connection, id: &str, old: &Build) -> Result<()> {
        let tx = db.unchecked_transaction()?;
        let receipt: Vec<u8> =
            tx.query_row("SELECT receipt FROM installed WHERE id=?", [id], |r| {
                r.get(0)
            })?;
        let op = queue::begin(
            &tx,
            &format!("games:{id}"),
            &verify(&receipt)?.game(id)?.name,
            "uninstall",
        )?;
        record_outgoing(&tx, &self.root, id, &op, old)?;
        tx.execute("DELETE FROM installed WHERE id=?", [id])?;
        tx.execute("DELETE FROM mg_game_policy WHERE id=?", [id])?;
        tx.execute(
            "DELETE FROM mg_saved WHERE product=?",
            [format!("games:{id}")],
        )?;
        queue::finish(&tx, &op, true)?;
        tx.commit()?;
        self.recover_game(db, id)?;
        jobs::collect(db, &self.root)
    }

    pub(super) fn recover_game(&self, db: &Connection, id: &str) -> Result<()> {
        let pending = db
            .query_row(
                "SELECT c.operation,c.tag,c.receipt,c.volume,c.file_id,o.phase
             FROM mg_game_cleanup c JOIN mg_operations o ON o.id=c.operation
             WHERE c.product=? AND o.product='games:'||c.product",
                [id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Vec<u8>>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                    ))
                },
            )
            .optional()?;
        let Some((op, tag, raw, volume, file, phase)) = pending else {
            return Ok(());
        };
        let signed = verify(&raw)?;
        let build = signed.game(id)?.release(&tag)?.build()?;
        if phase == "complete"
            && db
                .prepare("SELECT 1 FROM mg_operations WHERE id=? AND action='restore'")?
                .exists([&op])?
        {
            if let Some(path) = self.detach_outgoing(db, id, &op, build)? {
                Self::preserve_damaged(path, build)?;
            }
            return Ok(());
        }
        self.cleanup_unreferenced(db, &op, build, (volume.parse()?, file.parse()?))?;
        let tx = db.unchecked_transaction()?;
        tx.execute("DELETE FROM mg_cleanup_inventory WHERE operation=?", [&op])?;
        if phase == "prepared" {
            queue::finish(&tx, &op, false)?;
        }
        tx.execute("DELETE FROM mg_game_cleanup WHERE operation=?", [op])?;
        tx.commit()?;
        Ok(())
    }

    fn ensure_unreferenced(&self, db: &Connection, build: &Build) -> Result<()> {
        let mut q = db.prepare("SELECT id FROM installed")?;
        for row in q.query_map([], |r| r.get::<_, String>(0))? {
            if installed(db, &row?)?.is_some_and(|b| b.archive_sha256 == build.archive_sha256) {
                return Err("Installation directory still in use".into());
            }
        }
        Ok(())
    }

    fn cleanup_unreferenced(
        &self,
        db: &Connection,
        op: &str,
        build: &Build,
        expected: (u64, u64),
    ) -> Result<()> {
        let path = self.root.join(&build.archive_sha256);
        match path.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.into()),
            Ok(m) if m.is_symlink() => return Err("Linked installation directory".into()),
            Ok(_) => {}
        }
        {
            let dir = Root::portable(&path)?;
            if dir.identity() != expected {
                return Err("Installation directory changed. Recovery paused.".into());
            }
            self.ensure_unreferenced(db, build)?;
            maintenance::game_idle(&self.root, build)?;
            // Commit the signed build's inventory before the first unlink. On
            // restart the inventory file itself may already have been removed.
            let saved: Option<Vec<u8>> = db
                .query_row(
                    "SELECT inventory FROM mg_cleanup_inventory WHERE operation=?",
                    [op],
                    |r| r.get(0),
                )
                .optional()?;
            let raw = match saved {
                Some(bytes) => bytes,
                None => fs::read(dir.check()?.join("inventory.json"))?,
            };
            let tree = Self::verify_tree(dir.check()?, build, &raw, true)?;
            db.execute(
                "INSERT OR IGNORE INTO mg_cleanup_inventory VALUES(?,?)",
                params![op, raw],
            )?;
            tree.remove(&dir)?;
        }
        Ok(())
    }
}

#[test]
fn cleanup_checks_directory_identity_and_every_file() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let lib = Library::new(tmp.path().to_owned())?;
    let db = lib.db.try_lock()?;
    let mut build: Build = serde_json::from_value(super::tests::portable(NATIVE))?;
    let path = lib.root.join(&build.archive_sha256);
    let relative = format!("{}/{}", build.root_name, build.entry.as_ref().unwrap());
    let exe = path.join(&relative);
    fs::create_dir_all(exe.parent().unwrap())?;
    fs::write(&exe, b"x")?;
    let inventory =
        serde_json::to_vec(&json!({"entries":[{"path":relative,"type":"file","size":1,
        "sha256":catalog::sha(b"x"),"executable":true}]}))?;
    build.inventory_sha256 = catalog::sha(&inventory);
    fs::write(path.join("inventory.json"), inventory)?;
    let tx = db.unchecked_transaction()?;
    let op = queue::begin(&tx, "games:test", "Test", "uninstall")?;
    tx.commit()?;
    let identity = Root::portable(&path)?.identity();
    assert!(
        lib.cleanup_unreferenced(&db, &op, &build, (identity.0, !identity.1))
            .is_err()
    );
    let extra = path.join("empty-cache");
    fs::create_dir_all(extra.join("nested"))?;
    lib.check(&build)?;
    let error = Library::check_outgoing(&lib.root, &build).unwrap_err();
    assert!(error.to_string().contains(&extra.display().to_string()));
    let personal = extra.join("nested/personal");
    fs::write(&personal, b"keep")?;
    assert!(
        lib.cleanup_unreferenced(&db, &op, &build, identity)
            .is_err()
    );
    assert_eq!(fs::read(&personal)?, b"keep");
    fs::remove_file(&personal)?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&exe, &personal)?;
        assert!(
            lib.cleanup_unreferenced(&db, &op, &build, identity)
                .is_err()
        );
        assert!(personal.is_symlink());
        fs::remove_file(&personal)?;
    }
    db.execute(
        "INSERT INTO mg_cleanup_inventory VALUES(?,?)",
        params![op, fs::read(path.join("inventory.json"))?],
    )?;
    fs::remove_file(path.join("inventory.json"))?;
    fs::write(&exe, b"changed")?;
    assert!(
        lib.cleanup_unreferenced(&db, &op, &build, identity)
            .is_err()
    );
    fs::remove_file(&exe)?;
    lib.cleanup_unreferenced(&db, &op, &build, identity)?;
    assert!(!path.try_exists()?);
    assert!(lib.root.read_dir()?.any(|entry| entry.is_ok_and(|e| {
        e.file_name().to_string_lossy().starts_with("recovered-")
            && e.path().join("empty-cache/nested").is_dir()
    })));
    Ok(())
}

#[test]
fn invalid_cleanup_receipt_stays_visible_after_restart() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().to_owned();
    {
        let lib = Library::new(root.clone())?;
        let db = lib.db.try_lock()?;
        let tx = db.unchecked_transaction()?;
        let op = queue::begin(&tx, "games:x", "X", "uninstall")?;
        tx.execute(
            "INSERT INTO mg_game_cleanup VALUES('x',?,'v1',x'01','1','1')",
            [&op],
        )?;
        queue::finish(&tx, &op, true)?;
        for _ in 0..12 {
            let newer = queue::begin(&tx, "games:y", "Y", "switch")?;
            queue::finish(&tx, &newer, true)?;
        }
        tx.commit()?;
    }
    let lib = Library::new(root)?;
    let db = lib.db.try_lock()?;
    let items = queue::Queue::Live(&db).snapshot()?;
    assert_eq!(items.len(), 11);
    assert_eq!(items[0]["name"], "X");
    assert_eq!(items[0]["phase"], "recovering");
    Ok(())
}

//! Until the receipt transaction commits, the outgoing tree remains in place.
//! The journal points at the incoming tree before commit and the outgoing
//! tree afterwards. Recovery therefore only ever removes an unreferenced tree.
use super::*;
use manager::queue;
use platform::roots::{Root, move_exclusive};
use rusqlite::Transaction;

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
        let build = game.release(tag)?.build()?;
        let old = installed(&db, id)?;
        let dest = self.root.join(&build.archive_sha256);
        match dest.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            _ => {
                return Err(
                    "Destination occupied. Preserve the existing game folder before retrying."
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
        if let Some(review) = review
            && jobs::review(&db, &format!("games:{id}"))? != review
        {
            return Err("Installation changed during restore".into());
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
                    _ => return Err("Unexpected outgoing game path".into()),
                }
            }
            tx.execute(
                "REPLACE INTO installed VALUES (?,?,?)",
                params![id, tag, receipt],
            )?;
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
        if Self::check_game_at(path.clone(), old).is_err() {
            return Ok(Some(path));
        }
        fs::remove_dir_all(dir.check()?)?;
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
        self.cleanup_unreferenced(db, build, (volume.parse()?, file.parse()?))?;
        let tx = db.unchecked_transaction()?;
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
                return Err("Game directory still in use".into());
            }
        }
        Ok(())
    }

    fn cleanup_unreferenced(
        &self,
        db: &Connection,
        build: &Build,
        expected: (u64, u64),
    ) -> Result<()> {
        let path = self.root.join(&build.archive_sha256);
        if path.try_exists()? {
            let dir = Root::portable(&path)?;
            if dir.identity() != expected {
                return Err("Game directory changed. Recovery paused.".into());
            }
            self.ensure_unreferenced(db, build)?;
            self.check(build)?;
            fs::remove_dir_all(dir.check()?)?;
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
    let identity = Root::portable(&path)?.identity();
    assert!(
        lib.cleanup_unreferenced(&db, &build, (identity.0, !identity.1))
            .is_err()
    );
    fs::write(path.join("personal"), b"keep")?;
    assert!(lib.cleanup_unreferenced(&db, &build, identity).is_err());
    assert_eq!(fs::read(path.join("personal"))?, b"keep");
    fs::remove_file(path.join("personal"))?;
    lib.cleanup_unreferenced(&db, &build, identity)?;
    assert!(!path.try_exists()?);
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

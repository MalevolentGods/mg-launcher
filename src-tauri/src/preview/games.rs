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

impl Library {
    pub(super) async fn publish_game(
        &self,
        db: tokio::sync::MutexGuard<'_, Connection>,
        game: &Game,
        tag: &str,
        receipt: &[u8],
        stage: &Path,
        transfer: Option<&str>,
    ) -> Result<()> {
        let id = &game.id;
        let build = game.release(tag)?.build()?;
        let old = installed(&db, id)?;
        let dest = self.root.join(&build.archive_sha256);
        let (volume, file) = Root::portable(stage)?.identity();
        let operation = {
            let tx = db.unchecked_transaction()?;
            let op = if let Some(job) = transfer {
                jobs::replacing(&tx, job)?;
                job.to_owned()
            } else {
                queue::begin(&tx, &format!("games:{id}"), &game.name, "restore")?
            };
            tx.execute(
                "INSERT INTO mg_game_cleanup VALUES(?,?,?,?,?,?)",
                params![id, op, tag, receipt, volume.to_string(), file.to_string()],
            )?;
            tx.commit()?;
            op
        };
        let op = operation.as_str();
        move_exclusive(stage, &dest)?;
        let db = if transfer.is_some() {
            drop(db);
            self.changed().await;
            let root = self.root.clone();
            let incoming = build.clone();
            tokio::task::spawn_blocking(move || Self::check_game(&root, &incoming)).await??;
            self.db.lock().await
        } else {
            self.check(build)?;
            db
        };
        let tx = db.unchecked_transaction()?;
        tx.execute("DELETE FROM mg_game_cleanup WHERE operation=?", [&op])?;
        if let Some(old) = &old {
            record_outgoing(&tx, &self.root, id, op, old)?;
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
        self.recover_game(&db, id)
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
        self.cleanup_unreferenced(db, build, (volume.parse()?, file.parse()?))?;
        let tx = db.unchecked_transaction()?;
        if phase == "prepared" {
            queue::finish(&tx, &op, false)?;
        }
        tx.execute("DELETE FROM mg_game_cleanup WHERE operation=?", [op])?;
        tx.commit()?;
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
            let mut q = db.prepare("SELECT id FROM installed")?;
            for row in q.query_map([], |r| r.get::<_, String>(0))? {
                if installed(db, &row?)?.is_some_and(|b| b.archive_sha256 == build.archive_sha256) {
                    return Err("Game directory still in use".into());
                }
            }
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

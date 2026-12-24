//! Additive migration under the original library.lock. Never open a live
//! library with manager::Store, whose SQLite schema belongs to fixtures.
use super::*;
use platform::{
    preflight::Space,
    roots::{Root, private_file},
};
use rusqlite::OpenFlags;

pub(super) const BASE: &str = "
CREATE TABLE IF NOT EXISTS feed (id INTEGER PRIMARY KEY, snapshot BLOB);
CREATE TABLE IF NOT EXISTS opts (id TEXT PRIMARY KEY, beta INTEGER);
CREATE TABLE IF NOT EXISTS installed (id TEXT PRIMARY KEY, tag TEXT, receipt BLOB);";

const V1: &str = "
CREATE TABLE mg_schema (singleton INTEGER PRIMARY KEY CHECK(singleton=1),version INTEGER NOT NULL, backup TEXT) STRICT;
CREATE TABLE mg_operations (
 position INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE,
 product TEXT NOT NULL, name TEXT NOT NULL, action TEXT NOT NULL,
 phase TEXT NOT NULL CHECK(phase IN ('prepared','complete','cancelled')),
 guidance TEXT
) STRICT;
CREATE UNIQUE INDEX mg_owner ON mg_operations(product) WHERE phase='prepared';
CREATE TABLE mg_game_cleanup (
 product TEXT PRIMARY KEY, operation TEXT NOT NULL REFERENCES mg_operations(id),
 tag TEXT NOT NULL, receipt BLOB NOT NULL, volume TEXT NOT NULL, file_id TEXT NOT NULL
) STRICT;";

const V2:&str="
CREATE TABLE mg_jobs (
 operation TEXT PRIMARY KEY REFERENCES mg_operations(id), request TEXT UNIQUE NOT NULL,
 selection TEXT NOT NULL, binding TEXT NOT NULL, expires INTEGER NOT NULL,
 state TEXT NOT NULL CHECK(state IN ('queued','downloading','paused','failed','waiting','verifying','replacing')),
 attempt INTEGER NOT NULL DEFAULT 0, token TEXT UNIQUE, total INTEGER NOT NULL,
 received INTEGER NOT NULL DEFAULT 0, validator TEXT, prefix TEXT,
 speed INTEGER NOT NULL DEFAULT 0, retry_at INTEGER
) STRICT;";

const V3:&str="
CREATE TABLE mg_saved (
 product TEXT NOT NULL, digest TEXT NOT NULL, tag TEXT NOT NULL,
 operation TEXT NOT NULL UNIQUE REFERENCES mg_jobs(operation), receipt BLOB NOT NULL,
 PRIMARY KEY(product,digest)
) STRICT;
CREATE TABLE mg_preferences(product TEXT PRIMARY KEY, favorite INTEGER NOT NULL DEFAULT 0, declined TEXT) STRICT;
CREATE TABLE mg_feeds(id INTEGER PRIMARY KEY, success INTEGER, retry INTEGER) STRICT;";

const V4: &str = "
CREATE TABLE mg_cleanup_inventory(operation TEXT PRIMARY KEY REFERENCES mg_operations(id), inventory BLOB NOT NULL) STRICT;
CREATE TABLE mg_game_policy(id TEXT PRIMARY KEY, automatic INTEGER NOT NULL DEFAULT 0, pinned INTEGER NOT NULL DEFAULT 0) STRICT;
ALTER TABLE mg_feeds ADD COLUMN failures INTEGER NOT NULL DEFAULT 0;";

pub struct Lock(File);
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

pub fn open(root: &Path) -> Result<(Connection, Lock)> {
    open_with_checkpoint(root, |_| Ok(()))
}
fn open_with_checkpoint(
    root: &Path,
    checkpoint: impl Fn(bool) -> Result<()>,
) -> Result<(Connection, Lock)> {
    let file = private_file(&root.join("library.lock"))?;
    file.try_lock().map_err(|_| "Library already open")?;
    let lock = Lock(file);
    let path = root.join("library.sqlite");
    drop(private_file(&path)?);
    let db = Connection::open_with_flags(
        &path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL; PRAGMA fullfsync=ON;")?;
    migrate(&db, root, backup, checkpoint)?;
    Ok((db, lock))
}

fn has(db: &Connection, name: &str) -> Result<bool> {
    Ok(db
        .prepare("SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?")?
        .exists([name])?)
}

fn check_space(root: &Path, bytes: u64) -> Result<()> {
    let dir = Root::portable(root)?;
    let mut space = Space::default();
    space.add(dir.identity().0, [bytes, 0, 0, 0, 256 * 1024])?;
    space.check(&dir)?;
    Ok(())
}

fn backup(db: &Connection, root: &Path) -> Result<String> {
    let bytes: i64 = db.query_row(
        "SELECT page_count*page_size FROM pragma_page_count,pragma_page_size",
        [],
        |r| r.get(0),
    )?;
    check_space(root, bytes.try_into()?)?;
    let tmp = tempfile::NamedTempFile::new_in(root)?;
    db.backup("main", tmp.path(), None)?;
    {
        let copy = Connection::open_with_flags(
            tmp.path(),
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        let status: String = copy.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if status != "ok" {
            return Err("Library backup failed verification".into());
        }
        for table in [
            "feed",
            "opts",
            "installed",
            "vst_state",
            "vst_receipts",
            "vst_pending",
        ] {
            if has(db, table)? {
                let count = |c: &Connection| {
                    c.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| {
                        r.get::<_, i64>(0)
                    })
                };
                if count(db)? != count(&copy)? {
                    return Err("Incomplete library backup".into());
                }
            }
        }
    }
    tmp.as_file().sync_all()?;
    let name = format!("library.before-operations-{}.sqlite", uuid::Uuid::new_v4());
    tmp.persist_noclobber(root.join(&name))?;
    #[cfg(unix)]
    File::open(root)?.sync_all()?;
    Ok(name)
}

fn migrate(
    db: &Connection,
    root: &Path,
    save: impl FnOnce(&Connection, &Path) -> Result<String>,
    checkpoint: impl Fn(bool) -> Result<()>,
) -> Result<()> {
    if db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? != 0
        || has(db, "operations")?
    {
        return Err("Unrecognized launcher database".into());
    }
    if has(db, "mg_schema")? {
        let version: i64 =
            db.query_row("SELECT version FROM mg_schema WHERE singleton=1", [], |r| {
                r.get(0)
            })?;
        if !(1..=4).contains(&version) {
            return Err("Unsupported library operation schema".into());
        }
        db.prepare("SELECT position,id,product,name,action,phase,guidance FROM mg_operations")?;
        db.prepare("SELECT product,operation,tag,receipt,volume,file_id FROM mg_game_cleanup")?;
        if version < 4 {
            let name = save(db, root)?;
            let tx = db.unchecked_transaction()?;
            if version == 1 {
                tx.execute_batch(V2)?;
            }
            if version < 3 {
                tx.execute_batch(V3)?;
            }
            tx.execute_batch(V4)?;
            tx.execute(
                "UPDATE mg_schema SET version=4,backup=coalesce(backup,?)",
                [name],
            )?;
            checkpoint(false)?;
            tx.commit()?;
            return checkpoint(true);
        }
        db.prepare("SELECT operation,request,selection,binding,expires,state,attempt,token,total,received,validator,prefix,speed,retry_at FROM mg_jobs")?;
        return Ok(());
    }
    let existing = db
        .prepare("SELECT 1 FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'")?
        .exists([])?;
    let saved = if existing {
        for sql in [
            "SELECT id,snapshot FROM feed",
            "SELECT id,beta FROM opts",
            "SELECT id,tag,receipt FROM installed",
        ] {
            db.prepare(sql)?;
        }
        for (table, columns) in [
            ("vst_pending", "id,target"),
            ("vst_state", "id,data"),
            ("vst_receipts", "id,digest,snapshot"),
        ] {
            if has(db, table)? {
                db.prepare(&format!("SELECT {columns} FROM {table}"))?;
            }
        }
        Some(save(db, root)?)
    } else {
        None
    };
    let tx = db.unchecked_transaction()?;
    tx.execute_batch(BASE)?;
    tx.execute_batch(V1)?;
    tx.execute_batch(V2)?;
    tx.execute_batch(V3)?;
    tx.execute_batch(V4)?;
    tx.execute("INSERT INTO mg_schema VALUES(1,4,?)", [saved])?;
    // Preserve the original plugin journal byte-for-byte. Only the existing
    // VST3 handler may reconcile an interrupted replacement.
    if has(&tx, "vst_pending")? {
        let mut query = tx.prepare("SELECT id FROM vst_pending")?;
        for id in query.query_map([], |row| row.get::<_, String>(0))? {
            let id = id?;
            manager::queue::begin(&tx, &format!("plugins:{id}"), &id, "recovery")?;
        }
    }
    checkpoint(false)?;
    tx.commit()?;
    checkpoint(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use manager::queue::{self, Queue};
    use rusqlite::types::Value as Cell;

    fn seed(root: &Path, plugins: bool) -> Result<Connection> {
        let db = Connection::open(root.join("library.sqlite"))?;
        db.execute_batch(BASE)?;
        db.execute_batch(
            "INSERT INTO feed VALUES(1,x'00ff01');
            INSERT INTO opts VALUES('pilot',1);
            INSERT INTO installed VALUES('pilot','v1',x'00ff01');",
        )?;
        if plugins {
            db.execute_batch(r#"CREATE TABLE vst_state(id TEXT PRIMARY KEY,data TEXT NOT NULL);
                CREATE TABLE vst_pending(id TEXT PRIMARY KEY,target TEXT NOT NULL);
                CREATE TABLE vst_receipts(id TEXT,digest TEXT,snapshot BLOB NOT NULL,PRIMARY KEY(id,digest));

                INSERT INTO vst_state VALUES('echo','{"auto":true,"backup":"backup.vst3","active":"digest","pin":false,"beta":true}');
                INSERT INTO vst_pending VALUES('echo','original-target');
                "#)?;
            let signed = include_bytes!("../../../tests/fixtures/plugins-signed.json").as_slice();
            db.execute("INSERT INTO feed VALUES(2,?)", [signed])?;
            db.execute(
                "INSERT INTO vst_receipts VALUES('echo','digest',?)",
                [signed],
            )?;
        }
        Ok(db)
    }
    fn original(db: &Connection) -> Result<Vec<Vec<Vec<Cell>>>> {
        let mut data = vec![];
        for table in [
            "feed",
            "opts",
            "installed",
            "vst_state",
            "vst_receipts",
            "vst_pending",
        ] {
            if has(db, table)? {
                let mut q = db.prepare(&format!("SELECT * FROM {table} ORDER BY rowid"))?;
                let n = q.column_count();
                data.push(
                    q.query_map([], |r| {
                        (0..n)
                            .map(|i| r.get(i))
                            .collect::<rusqlite::Result<Vec<Cell>>>()
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?,
                );
            }
        }
        Ok(data)
    }
    fn saved(db: &Connection) -> rusqlite::Result<Option<String>> {
        db.query_row("SELECT backup FROM mg_schema", [], |r| r.get(0))
    }
    #[test]
    fn offline_profiles_keep_original_data_and_one_writer() -> Result<()> {
        for profile in [None, Some(false), Some(true)] {
            let tmp = tempfile::tempdir()?;
            let root = tmp.path().canonicalize()?;
            let before = if let Some(plugins) = profile {
                Some(original(&seed(&root, plugins)?)?)
            } else {
                None
            };
            let digest = root.join("a".repeat(64));
            fs::create_dir(&digest)?;
            fs::create_dir(root.join("vst-backups"))?;
            let files = [
                digest.join("inventory.json"),
                digest.join("game"),
                root.join("vst-backups/backup.vst3"),
            ];
            for path in &files {
                fs::write(path, b"unchanged")?;
            }
            let mut backup_name = None;
            for pass in 0..3 {
                let library = Library::new(root.clone())?;
                assert!(Library::new(root.clone()).is_err());
                let db = library.db.try_lock()?;
                let items = Queue::Live(&db).snapshot()?;
                assert_eq!(items.len(), usize::from(profile == Some(true)));
                if let Some(item) = items.first() {
                    assert_eq!(item["phase"], "recovering");
                    assert_eq!(item["productId"], "plugins:echo");
                    assert_eq!(item["actions"], json!(["retry"]));
                }
                let name = saved(&db)?;
                if pass > 0 {
                    assert_eq!(name, backup_name);
                }
                backup_name = name;
                if let Some(expected) = &before {
                    assert_eq!(&original(&db)?, expected);
                    let path = root.join(backup_name.as_ref().unwrap());
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        assert_eq!(path.metadata()?.permissions().mode() & 0o077, 0);
                    }
                    assert_eq!(
                        &original(&Connection::open_with_flags(
                            path,
                            OpenFlags::SQLITE_OPEN_READ_ONLY
                        )?)?,
                        expected
                    );
                } else {
                    assert!(backup_name.is_none());
                }
                for path in &files {
                    assert_eq!(fs::read(path)?, b"unchanged");
                }
            }
        }
        Ok(())
    }

    #[test]
    fn interrupted_upgrade_reopens_on_either_side_of_commit() -> Result<()> {
        const CHILD: &str = "MG_DISPOSABLE_CRASH_TEST";
        if let Some(root) = std::env::var_os(CHILD) {
            let after = std::env::var("MG_COMMIT_BOUNDARY")? == "after";
            open_with_checkpoint(Path::new(&root), |committed| {
                if committed == after {
                    std::process::exit(77);
                }
                Ok(())
            })?;
            panic!("missing migration checkpoint");
        }
        for after in [false, true] {
            let tmp = tempfile::tempdir()?;
            let root = tmp.path().canonicalize()?;
            let db = seed(&root, true)?;
            let before = original(&db)?;
            drop(db);
            let status = std::process::Command::new(std::env::current_exe()?)
                .args([
                    "--exact",
                    "preview::storage::tests::interrupted_upgrade_reopens_on_either_side_of_commit",
                ])
                .env(CHILD, &root)
                .env("MG_COMMIT_BOUNDARY", if after { "after" } else { "before" })
                .status()?;
            assert_eq!(status.code(), Some(77));
            let db = Connection::open(root.join("library.sqlite"))?;
            assert_eq!(has(&db, "mg_schema")?, after);
            assert_eq!(original(&db)?, before);
            drop(db);
            for _ in 0..2 {
                let (db, _lock) = open(&root)?;
                assert_eq!(original(&db)?, before);
                assert_eq!(Queue::Live(&db).snapshot()?.len(), 1);
                assert_eq!(
                    original(&Connection::open(root.join(saved(&db)?.unwrap()))?)?,
                    before
                );
            }
        }
        Ok(())
    }

    #[test]
    fn refuses_unknown_or_fixture_schema_without_upgrading() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().canonicalize()?;
        let db = seed(&root, false)?;
        db.execute_batch("CREATE TABLE operations(id TEXT)")?;
        assert!(open(&root).is_err());
        assert!(!has(&db, "mg_schema")?);
        db.execute_batch("DROP TABLE operations")?;
        drop(open(&root)?);
        db.execute_batch("UPDATE mg_schema SET version=99")?;
        assert!(open(&root).is_err());
        Ok(())
    }

    #[test]
    fn failed_backup_or_low_space_leaves_database_byte_identical() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().canonicalize()?;
        let db = seed(&root, true)?;
        let path = root.join("library.sqlite");
        let bytes = fs::read(&path)?;
        for full in [true, false] {
            let result = migrate(
                &db,
                &root,
                |_, root| {
                    if full {
                        check_space(root, 1 << 52)?;
                        panic!("expected insufficient space");
                    }
                    Err("backup failed".into())
                },
                |_| panic!("schema changes attempted"),
            );
            assert!(result.is_err());
            assert_eq!(fs::read(&path)?, bytes);
            assert!(!has(&db, "mg_schema")?);
        }
        Ok(())
    }

    #[test]
    fn receipt_and_completion_rollback_together_and_only_one_owner_can_prepare() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let (db, _lock) = open(&tmp.path().canonicalize()?)?;
        let tx = db.unchecked_transaction()?;
        let op = queue::begin(&tx, "games:x", "X", "install")?;
        assert!(queue::begin(&tx, "games:x", "X", "install").is_err());
        queue::begin(&tx, "plugins:x", "X", "install")?;
        tx.commit()?;
        for commit in [false, true] {
            let tx = db.unchecked_transaction()?;
            tx.execute("INSERT INTO installed VALUES('x','v1',x'01')", [])?;
            queue::finish(&tx, &op, true)?;
            if commit {
                tx.commit()?;
            } else {
                tx.rollback()?;
            }
            assert_eq!(db.prepare("SELECT 1 FROM installed")?.exists([])?, commit);
            let rows = Queue::Live(&db).snapshot()?;
            assert_eq!(
                rows.iter().find(|r| r["id"] == op).unwrap()["phase"],
                if commit { "complete" } else { "recovering" }
            );
        }
        Ok(())
    }
}

#[tokio::test]
async fn preview_seven_and_clean_install_offer_identical_cached_actions() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp
        .path()
        .join("Library/Application Support/test/developer-v1");
    fs::create_dir_all(&root)?;
    let seed = |db: &Connection| -> Result<()> {
        db.execute(
            "INSERT INTO feed VALUES(1,?)",
            [include_bytes!("../../../tests/fixtures/games-signed.json").as_slice()],
        )?;
        db.execute(
            "INSERT INTO feed VALUES(2,?)",
            [include_bytes!("../../../tests/fixtures/plugins-signed.json").as_slice()],
        )?;
        db.execute("INSERT INTO opts VALUES('aegean-cities',1)", [])?;
        Ok(())
    };
    {
        let db = Connection::open(root.join("library.sqlite"))?;
        db.execute_batch(BASE)?;
        seed(&db)?;
    }
    let upgraded = Library::new(root.clone())?;
    let expected = upgraded.catalog_snapshot().await;
    assert!(
        expected["products"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == "games:aegean-cities" && p["details"]["enabled"] == true)
    );
    drop(upgraded);
    fs::rename(root.join("library.sqlite"), root.join("upgraded.sqlite"))?;
    let clean = Library::new(root)?;
    seed(&*clean.db.lock().await)?;
    assert_eq!(expected, clean.catalog_snapshot().await);
    Ok(())
}

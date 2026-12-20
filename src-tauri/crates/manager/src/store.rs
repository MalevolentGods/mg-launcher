use platform::roots::private_file;
use rusqlite::Connection;
use std::{fs::File, path::Path};
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Storage unavailable")]
    Io(#[from] std::io::Error),
    #[error("Database error")]
    Sql(#[from] rusqlite::Error),
    #[error("Conflicting or invalid state")]
    Conflict,
}
pub type Result<T> = std::result::Result<T, Error>;
struct LibraryLock(File);
impl Drop for LibraryLock {
    fn drop(&mut self) {
        // A concurrent child launch can briefly retain the open file
        // description. Unlock explicitly after SQLite has closed.
        let _ = self.0.unlock();
    }
}
pub struct Store {
    pub(crate) db: Connection,
    _lock: LibraryLock,
    pub(crate) cache: Root,
}
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001_library.sql"),
    include_str!("../migrations/002_preferences.sql"),
    include_str!("../migrations/003_installations.sql"),
    include_str!("../migrations/004_generations.sql"),
    include_str!("../migrations/005_ownership.sql"),
    include_str!("../migrations/006_operations.sql"),
    include_str!("../migrations/007_steps.sql"),
    include_str!("../migrations/008_recovery.sql"),
    include_str!("../migrations/009_transfers.sql"),
    include_str!("../migrations/010_streaming.sql"),
    include_str!("../migrations/011_attempts.sql"),
];
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        // macOS temporary directories can start with the /var alias.
        // Resolve only the parent so SQLite still rejects a linked leaf.
        #[cfg(unix)]
        let path = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()?
            .join(path.file_name().ok_or(Error::Conflict)?);
        #[cfg(unix)]
        let path = path.as_path();
        let lock = private_file(&path.with_extension("db.lock"))?;
        lock.try_lock().map_err(|_| Error::Conflict)?;
        let lock = LibraryLock(lock);
        drop(private_file(path)?);
        let mut db = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE | rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; PRAGMA fullfsync=ON; PRAGMA trusted_schema=OFF;")?;
        let v = db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))? as usize;
        if v > MIGRATIONS.len() {
            return Err(Error::Conflict);
        }
        if v < MIGRATIONS.len() {
            if v > 0 {
                let backup = path.with_extension(format!("db.before-{v}"));
                if !backup.try_exists()? {
                    // Publish only a complete, private backup. A failed backup
                    // must never be mistaken for a completed migration copy.
                    let tmp =
                        tempfile::NamedTempFile::new_in(path.parent().ok_or(Error::Conflict)?)?;
                    db.backup("main", tmp.path(), None)?;
                    tmp.as_file().sync_all()?;
                    tmp.persist_noclobber(&backup).map_err(|e| e.error)?;
                } else {
                    private_file(&backup)?;
                }
            }
            let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            for sql in &MIGRATIONS[v..] {
                tx.execute_batch(sql)?;
            }
            tx.pragma_update(None, "user_version", MIGRATIONS.len() as i64)?;
            validate(&tx)?;
            tx.commit()?;
        } else {
            validate(&db)?
        }
        let dir = path.with_extension("payloads");
        if !dir.try_exists()? {
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                std::fs::DirBuilder::new().mode(0o700).create(&dir)?;
            }
            #[cfg(windows)]
            std::fs::create_dir(&dir)?;
        }
        let cache = Root::portable(&dir)?;
        Ok(Store {
            db,
            _lock: lock,
            cache,
        })
    }
    pub fn conn(&self) -> &Connection {
        &self.db
    }
}
fn validate(db: &Connection) -> Result<()> {
    if db.prepare("PRAGMA foreign_key_check")?.exists([])?
        || db.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0))? != "ok"
    {
        return Err(Error::Conflict);
    }
    Ok(())
}

use platform::roots::Root;
use uuid::Uuid;
impl Store {
    pub fn remember_portable(&mut self, root: &Root, owner: &str) -> Result<()> {
        let base = root.check()?.to_str().ok_or(Error::Conflict)?;
        let (vol, file) = root.identity();
        self.db.execute("INSERT INTO roots(id,scope,base,volume,file_id,class,owner) VALUES(?,'user',?,?,?,'portable',?)",rusqlite::params![root.id().to_string(),base,vol.to_string(),file.to_string(),owner])?;
        Ok(())
    }
    pub fn portable(&self, id: Uuid, owner: &str) -> Result<Root> {
        let (base,volume,file):(String,String,String)=self.db.query_row("SELECT base,volume,file_id FROM roots WHERE id=? AND owner=? AND scope='user' AND class='portable'",rusqlite::params![id.to_string(),owner],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        let identity = (
            volume.parse().map_err(|_| Error::Conflict)?,
            file.parse().map_err(|_| Error::Conflict)?,
        );
        Ok(Root::reconnect(id, Path::new(&base), identity)?)
    }
}
impl Store {
    pub fn set_default_root(&mut self, id: Uuid, owner: &str) -> Result<()> {
        self.portable(id, owner)?;
        self.db.execute(
            "UPDATE library SET default_root=?,revision=revision+1",
            [id.to_string()],
        )?;
        Ok(())
    }
    pub fn location(&self, id: Option<Uuid>, owner: &str) -> Result<Root> {
        let id = match id {
            Some(id) => id,
            None => self
                .db
                .query_row("SELECT default_root FROM library", [], |r| {
                    r.get::<_, String>(0)
                })?
                .parse()
                .map_err(|_| Error::Conflict)?,
        };
        self.portable(id, owner)
    }
}

#[cfg(all(test, unix))]
#[test]
fn closing_store_releases_lock_even_with_a_duplicated_descriptor() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.db");
    let db = Store::open(&path).unwrap();
    let inherited = db._lock.0.try_clone().unwrap();
    assert!(matches!(Store::open(&path), Err(Error::Conflict)));
    drop(db);
    let reopened = Store::open(&path).unwrap();
    drop(inherited);
    assert!(matches!(Store::open(&path), Err(Error::Conflict)));
    drop(reopened);
}

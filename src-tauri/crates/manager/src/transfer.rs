//! Durable checkpoints for one ordered archive. Only manager-owned UUIDs
//! identify files. Never derive a staging path from an asset name or URL.
use crate::store::*;
use catalog::build::Build;
use rusqlite::params;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    path::PathBuf,
};
use uuid::Uuid;

pub struct Archive {
    pub token: Uuid,
    pub file: File,
}

fn path(db: &Store, token: Uuid) -> Result<PathBuf> {
    Ok(db.cache.check()?.join(format!("{token}.part")))
}
pub fn create(db: &Store) -> Result<Archive> {
    let token = Uuid::new_v4();
    let name = path(db, token)?;
    let mut options = File::options();
    options.read(true).write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    // Register the random name before exposing any bytes. A crash before
    // file creation leaves a harmless stale row that collect() can retire.
    if name.try_exists()? {
        return Err(Error::Conflict);
    }
    db.conn()
        .execute("INSERT INTO payloads VALUES(?)", [token.to_string()])?;
    let file = match options.open(&name) {
        Ok(f) => f,
        Err(e) => {
            db.conn()
                .execute("DELETE FROM payloads WHERE token=?", [token.to_string()])?;
            return Err(e.into());
        }
    };
    #[cfg(unix)]
    File::open(db.cache.check()?)?.sync_all()?;
    Ok(Archive { token, file })
}

fn open_file(db: &Store, token: Uuid, writable: bool) -> Result<Archive> {
    let name = path(db, token)?;
    if !name.symlink_metadata()?.is_file() || name.canonicalize()? != name {
        return Err(Error::Conflict);
    }
    let file = File::options().read(true).write(writable).open(name)?;
    platform::roots::unique_file(&file)?;
    Ok(Archive { token, file })
}
pub fn reopen(db: &Store, token: Uuid) -> Result<Archive> {
    open_file(db, token, false)
}

/// Only reclaim registered files that lost both references. Repeating after
/// a crash between unlink and SQL deletion is harmless.
pub fn collect(db: &Store) -> Result<()> {
    let stale=db.conn().prepare("SELECT token FROM payloads p WHERE NOT EXISTS(SELECT 1 FROM transfers t WHERE t.token=p.token) AND NOT EXISTS(SELECT 1 FROM saved_archives a WHERE a.token=p.token)")?.query_map([],|r|r.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    for key in stale {
        let name = path(db, key.parse().map_err(|_| Error::Conflict)?)?;
        match name.symlink_metadata() {
            Ok(m) if m.is_file() => fs::remove_file(name)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            _ => return Err(Error::Conflict),
        }
        db.conn()
            .execute("DELETE FROM payloads WHERE token=?", [key])?;
    }
    Ok(())
}

pub struct Partial<'a> {
    op: &'a str,
    build: &'a Build,
    pub archive: Archive,
    pub received: u64,
    pub validator: Option<String>,
    hash: Sha256,
    index: usize,
    start: u64,
}
impl<'a> Partial<'a> {
    pub fn open(db: &Store, op: &'a str, b: &'a Build) -> Result<Self> {
        let (token,len,validator,digest):(Option<String>,i64,Option<String>,Option<String>)=db.conn().query_row(
            "SELECT token,received,validator,prefix_digest FROM transfers WHERE operation=? AND digest=? AND expected=?",
            params![op,b.archive_sha256,b.archive_bytes as i64],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
        let len = len as u64;
        let archive = if let Some(token) = token {
            let id = token.parse().map_err(|_| Error::Conflict)?;
            if db
                .conn()
                .prepare("SELECT 1 FROM saved_archives WHERE token=?")?
                .exists([token])?
            {
                return Err(Error::Conflict);
            }
            match open_file(db, id, true) {
                Err(Error::Io(e)) if e.kind() == io::ErrorKind::NotFound => create(db)?,
                other => other?,
            }
        } else {
            create(db)?
        };
        let mut partial = Self::restore(op, b, archive, len, validator, digest)?;
        partial.save(db)?;
        if partial.received != len {
            restarted(db, op)?;
        }
        Ok(partial)
    }

    pub fn restore(
        op: &'a str,
        b: &'a Build,
        archive: Archive,
        len: u64,
        validator: Option<String>,
        digest: Option<String>,
    ) -> Result<Self> {
        let mut p = Self {
            op,
            build: b,
            archive,
            received: 0,
            validator: None,
            hash: Sha256::new(),
            index: 0,
            start: 0,
        };
        // A checkpoint is durable only after sync. Ignore a tail left by a
        // kill before SQLite commit, and authenticate every reused part.
        let physical = p.archive.file.metadata()?.len();
        for part in &b.parts {
            if p.received == len {
                break;
            }
            let count = (len - p.start).min(part.bytes);
            if physical < p.start + count {
                break;
            }
            let n = io::copy(&mut (&mut p.archive.file).take(count), &mut p.hash)?;
            if n != count {
                break;
            }
            let sum = p.digest();
            if count == part.bytes && sum == part.sha256 {
                p.received += count;
                p.advance();
            } else if count < part.bytes
                && validator.as_deref().is_some_and(provider::resume::strong)
                && digest.as_ref() == Some(&sum)
            {
                p.received += count;
                p.validator = validator.clone();
                break;
            } else {
                break;
            }
        }
        if p.received != len {
            p.reset()?;
        } else {
            if physical != len {
                p.archive.file.set_len(len)?;
            }
            p.archive.file.seek(SeekFrom::Start(len))?;
        }
        Ok(p)
    }
    fn digest(&self) -> String {
        hex::encode(self.hash.clone().finalize())
    }
    pub fn offset(&self) -> u64 {
        self.received - self.start
    }
    pub fn current(&self) -> Option<&'a catalog::build::Part> {
        self.build.parts.get(self.index)
    }
    fn advance(&mut self) {
        self.start = self.received;
        self.index += 1;
        self.validator = None;
        self.hash = Sha256::new();
    }
    fn save(&mut self, db: &Store) -> Result<()> {
        let prefix = self.sync_prefix()?;
        if db.conn().execute("UPDATE transfers SET token=?,received=?,validator=?,prefix_digest=? WHERE operation=? AND digest=?",
        params![self.archive.token.to_string(),self.received as i64,self.validator,prefix,self.op,self.build.archive_sha256])?!=1{return Err(Error::Conflict)}
        Ok(())
    }
    pub fn restart(&mut self, db: &Store) -> Result<()> {
        self.reset()?;
        self.save(db)?;
        restarted(db, self.op)
    }
    pub fn sync_prefix(&self) -> Result<Option<String>> {
        self.archive.file.sync_data()?;
        Ok((self.offset() != 0).then(|| self.digest()))
    }
    pub fn reset(&mut self) -> Result<()> {
        self.archive.file.set_len(self.start)?;
        self.archive.file.seek(SeekFrom::Start(self.start))?;
        self.received = self.start;
        self.hash = Sha256::new();
        self.validator = None;
        Ok(())
    }
    pub fn append(&mut self, db: &Store, bytes: &[u8], etag: Option<&str>) -> Result<()> {
        if let Err(e) = self.write_chunk(bytes, etag) {
            if matches!(e, Error::Conflict) {
                self.restart(db)?;
            }
            return Err(e);
        }
        self.save(db)
    }
    pub fn write_chunk(&mut self, bytes: &[u8], etag: Option<&str>) -> Result<()> {
        let part = self.current().ok_or(Error::Conflict)?;
        if bytes.len() as u64 > part.bytes - self.offset()
            || self.offset() > 0 && self.validator.as_deref() != etag
        {
            return Err(Error::Conflict);
        }
        self.archive.file.write_all(bytes)?;
        self.hash.update(bytes);
        self.received += bytes.len() as u64;
        self.validator = etag.map(str::to_owned);
        if self.offset() == part.bytes {
            if self.digest() != part.sha256 {
                self.reset()?;
                return Err(Error::Conflict);
            }
            self.advance();
        }
        Ok(())
    }
}
fn restarted(db: &Store, op: &str) -> Result<()> {
    db.conn().execute("UPDATE operations SET guidance='Restarted the current part because its saved bytes or source changed.' WHERE id=?",[op])?;
    Ok(())
}

use crate::store::*;
use rusqlite::{OptionalExtension, Transaction, params};
use uuid::Uuid;
pub struct Generation {
    pub id: Uuid,
    pub root: Uuid,
    pub version: catalog::Version,
    pub selected: Vec<String>,
}
pub fn get(db: &Store, product: &str, backup: bool) -> Result<Option<Generation>> {
    let sql = if backup {
        "SELECT generation FROM backups WHERE product=?"
    } else {
        "SELECT generation FROM installations WHERE product=?"
    };
    let Some(id) = db
        .conn()
        .query_row(sql, [product], |r| r.get::<_, String>(0))
        .optional()?
    else {
        return Ok(None);
    };
    let (root,version,selected):(String,String,String)=db.conn().query_row("SELECT c.root,g.version,g.closure FROM generations g JOIN components c ON g.id=c.generation WHERE g.id=? AND g.product=?",params![id,product],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    Ok(Some(Generation {
        id: id.parse().map_err(|_| Error::Conflict)?,
        root: root.parse().map_err(|_| Error::Conflict)?,
        version: version.parse().map_err(|_| Error::Conflict)?,
        selected: serde_json::from_str(&selected).map_err(|_| Error::Conflict)?,
    }))
}
pub fn archive(
    db: &Store,
    generation: Uuid,
    component: &str,
    b: &catalog::build::Build,
) -> Result<crate::transfer::Archive> {
    let token: String = db.conn().query_row(
        "SELECT token FROM saved_archives WHERE generation=? AND component=?",
        params![generation.to_string(), component],
        |r| r.get(0),
    )?;
    let mut saved = crate::transfer::reopen(db, token.parse().map_err(|_| Error::Conflict)?)?;
    crate::install::verify(&mut saved.file, b)?;
    Ok(saved)
}

/// Import pre-streaming fixture installs once, including profiles from before
/// recovery BLOBs existed. Neither the legacy database nor the fallback
/// package may supply bytes that differ from the recorded build.
pub fn import_legacy(
    db: &mut Store,
    dir: &std::path::Path,
    manifest: &serde_json::Value,
) -> Result<()> {
    use std::io::{Seek, Write};
    let prior=db.conn().prepare("SELECT c.generation,c.component,c.build_digest FROM components c LEFT JOIN saved_archives a USING(generation,component) WHERE a.token IS NULL")?.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    for (generation, component, digest) in prior {
        let previous: Option<i64> = db
            .conn()
            .query_row(
                "SELECT length(bytes) FROM recovery_archives WHERE generation=? AND component=?",
                params![generation, component],
                |r| r.get(0),
            )
            .optional()?;
        let mut dest = crate::transfer::create(db)?;
        if let Some(size) = previous {
            let mut offset = 0;
            while offset < size {
                let bytes:Vec<u8>=db.conn().query_row("SELECT substr(bytes,?,1048576) FROM recovery_archives WHERE generation=? AND component=?",params![offset+1,generation,component],|r|r.get(0))?;
                if bytes.is_empty() {
                    return Err(Error::Conflict);
                }
                offset += bytes.len() as i64;
                dest.file.write_all(&bytes)?;
            }
        } else if component == "portable"
            && let Some((asset, _)) = manifest
                .as_object()
                .ok_or(Error::Conflict)?
                .iter()
                .find(|(n, v)| catalog::build::safe_name(n) && v["archiveSha256"] == digest)
        {
            let path = dir.join(asset);
            if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
                continue;
            }
            std::io::copy(&mut std::fs::File::open(path)?, &mut dest.file)?;
        } else {
            continue;
        }
        dest.file.sync_all()?;
        dest.file.rewind()?;
        let mut hash = sha2::Sha256::default();
        std::io::copy(&mut dest.file, &mut hash)?;
        use sha2::Digest;
        if hex::encode(hash.finalize()) != digest {
            continue;
        }
        let tx = db.db.transaction()?;
        tx.execute(
            "INSERT INTO saved_archives VALUES(?,?,?)",
            params![generation, component, dest.token.to_string()],
        )?;
        tx.execute(
            "DELETE FROM recovery_archives WHERE generation=? AND component=?",
            params![generation, component],
        )?;
        tx.commit()?;
    }
    Ok(())
}
pub fn publish(
    tx: &Transaction<'_>,
    product: &str,
    source: Option<Uuid>,
    action: &str,
    version: &str,
    healthy: bool,
) -> Result<()> {
    if action == "uninstall" {
        tx.execute("DELETE FROM backups WHERE product=?", [product])?;
        tx.execute(
            "UPDATE preferences SET pin=NULL,declined=NULL,revision=revision+1 WHERE product=?",
            [product],
        )?;
    } else {
        if healthy && matches!(action, "update" | "restore") {
            tx.execute(
                "INSERT OR REPLACE INTO backups VALUES(?,?)",
                params![product, source.ok_or(Error::Conflict)?.to_string()],
            )?;
        }
        if action == "restore" || action == "update" {
            tx.execute(
                "INSERT OR IGNORE INTO preferences(product) VALUES(?)",
                [product],
            )?;
            tx.execute(
                "UPDATE preferences SET pin=?,declined=NULL,revision=revision+1 WHERE product=?",
                params![(action == "restore").then_some(version), product],
            )?;
        }
    }
    tx.execute("DELETE FROM approval_waits WHERE product=?", [product])?;
    tx.execute("DELETE FROM generations WHERE product=?1 AND id NOT IN (SELECT generation FROM installations WHERE product=?1 UNION SELECT generation FROM backups WHERE product=?1)",[product])?;
    Ok(())
}

/// Authenticate the saved descriptor independently of the current listings.
/// Retained denials still override a valid historical signature.
pub fn evidence(
    db: &Store,
    g: &Generation,
    id: &str,
    feed: &crate::library::Feed<'_>,
    latest: &catalog::Snapshot,
    os: [u32; 3],
) -> Result<catalog::Snapshot> {
    let raw: Vec<u8> = db.conn().query_row(
        "SELECT signed_evidence FROM generations WHERE id=? AND product=?",
        params![g.id.to_string(), id],
        |r| r.get(0),
    )?;
    let mut root =
        catalog::VerifiedRoot::verify(&raw, feed.key_id, feed.key).map_err(|_| Error::Conflict)?;
    root.denied.retain(&latest.root.denied);
    let snap = root.complete(&[], None).map_err(|_| Error::Conflict)?;
    let release = snap
        .releases
        .iter()
        .find(|r| r.descriptor.product_id == id && r.version == g.version)
        .ok_or(Error::Conflict)?;
    let parts =
        crate::resolve::resolve(release, Some(&g.selected), platform::preflight::NATIVE, os)
            .map_err(|_| Error::Conflict)?;
    if parts.len() != g.selected.len() {
        return Err(Error::Conflict);
    }
    for (component, b) in parts {
        if !g.selected.contains(&component.id)||!db.conn().prepare("SELECT 1 FROM components WHERE generation=? AND component=? AND root=? AND build_digest=?")?.exists(params![g.id.to_string(),component.id,g.root.to_string(),b.archive_sha256])?{return Err(Error::Conflict)}
        archive(db, g.id, &component.id, b)?;
    }
    Ok(snap)
}

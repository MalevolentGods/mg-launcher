use crate::{archive, operation::Phase, store::*, transaction};
use catalog::{
    Registration, Release, Snapshot,
    build::{Build, Part},
};
use platform::roots::Root;
use rusqlite::params;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Seek, Write},
    sync::atomic::AtomicBool,
};
use uuid::Uuid;
pub fn write_part(input: &mut impl Read, file: &mut File, p: &Part) -> Result<()> {
    let mut hash = Sha256::new();
    let mut remaining = p.bytes;
    let mut buf = [0; 65536];
    while remaining > 0 {
        let bound = remaining.min(buf.len() as u64) as usize;
        let n = input.read(&mut buf[..bound])?;
        if n == 0 {
            return Err(Error::Conflict);
        }
        hash.update(&buf[..n]);
        file.write_all(&buf[..n])?;
        remaining -= n as u64;
    }
    if hex::encode(hash.finalize()) != p.sha256 {
        return Err(Error::Conflict);
    }
    Ok(())
}
pub fn verify(file: &mut File, b: &Build) -> Result<()> {
    if file.metadata()?.len() != b.archive_bytes {
        return Err(Error::Conflict);
    }
    file.rewind()?;
    let mut all = Sha256::new();
    for part in &b.parts {
        let mut part_hash = Sha256::new();
        let mut buf = [0_u8; 65536];
        let mut remaining = part.bytes;
        while remaining != 0 {
            let bound = remaining.min(buf.len() as u64) as usize;
            file.read_exact(&mut buf[..bound])?;
            part_hash.update(&buf[..bound]);
            all.update(&buf[..bound]);
            remaining -= bound as u64;
        }
        if hex::encode(part_hash.finalize()) != part.sha256 {
            return Err(Error::Conflict);
        }
    }
    if file.stream_position()? != b.archive_bytes || hex::encode(all.finalize()) != b.archive_sha256
    {
        return Err(Error::Conflict);
    }
    file.rewind()?;
    Ok(())
}
pub async fn download(
    provider: &impl provider::http::Provider,
    r: &Registration,
    release: &Release,
    b: &Build,
    root: &Root,
) -> Result<File> {
    let mut file = tempfile::tempfile_in(root.check()?)?;
    provider::download::ordered(
        provider,
        r,
        release.version,
        &b.parts,
        &AtomicBool::new(false),
        &mut file,
    )
    .await
    .map_err(|_| Error::Conflict)?;
    verify(&mut file, b)?;
    Ok(file)
}
pub struct Portable<'a> {
    pub snapshot: &'a Snapshot,
    pub release: &'a Release,
    pub build: &'a Build,
    pub root: &'a Root,
    pub operation: Uuid,
    pub owner: &'a str,
}
impl Portable<'_> {
    pub fn commit(
        &self,
        db: &mut Store,
        file: &mut File,
        trust: impl Fn(&std::path::Path, &str) -> Result<()>,
    ) -> Result<()> {
        let (r, b, root) = (self.release, self.build, self.root);
        let op = self.operation.to_string();
        let product = &r.descriptor.product_id;
        let p = self
            .snapshot
            .root
            .data
            .products
            .iter()
            .find(|p| p.id == *product)
            .ok_or(Error::Conflict)?;
        let reg = Registration::from_product(p).map_err(|_| Error::Conflict)?;
        let checked = r.listing.verify(&reg).map_err(|_| Error::Conflict)?;
        if checked.digest != r.digest
            || !self
                .snapshot
                .releases
                .iter()
                .any(|s| s.digest == checked.digest)
            || self
                .snapshot
                .root
                .denied
                .blocks(product, r.version, b.target)
        {
            return Err(Error::Conflict);
        }
        let component = checked
            .descriptor
            .components
            .iter()
            .find(|c| {
                c.role == catalog::component::Role::Portable
                    && c.builds.iter().any(|decl| {
                        decl.target == platform::preflight::NATIVE
                            && serde_json::to_vec(decl).ok() == serde_json::to_vec(b).ok()
                    })
            })
            .ok_or(Error::Conflict)?;
        let entry = b.entry.as_deref().ok_or(Error::Conflict)?;
        db.advance(&op, Phase::Downloading, Phase::Verifying)?;
        verify(file, b)?;
        db.advance(&op, Phase::Verifying, Phase::Staging)?;
        let base = root.check()?;
        let (stage, inventory) = archive::extract(file, b, base)?;
        let dest = &b.root_name;
        trust(&stage.path().join(dest), entry)?;
        let tree = transaction::observe(&stage.path().join(dest))?.ok_or(Error::Conflict)?;
        let staged = stage.path().join(dest);
        let staged = staged
            .strip_prefix(base)
            .map_err(|_| Error::Conflict)?
            .to_str()
            .ok_or(Error::Conflict)?
            .replace('\\', "/");
        let undo = format!(".undo-{op}");
        let change =
            transaction::Change::new(root, dest, Some(&staged), &undo, None, Some(tree.clone()))?;
        let generation = Uuid::new_v4().to_string();
        let selection = serde_json::to_string(&[&component.id]).map_err(|_| Error::Conflict)?;
        let root_id = root.id().to_string();
        let category = match p.category {
            catalog::product::Category::Game => "game",
            catalog::product::Category::Application => "application",
            _ => return Err(Error::Conflict),
        };
        let inv = serde_json::to_vec(&inventory).map_err(|_| Error::Conflict)?;
        let result = transaction::apply(
            db,
            &op,
            &[change],
            || {
                root.check()?;
                Ok(())
            },
            |_, _| {},
            |tx| {
                trust(&base.join(dest), entry)?;
                tx.execute(
                    "INSERT INTO generations VALUES(?,?,?,?,?,?,?,?)",
                    params![
                        generation,
                        product,
                        p.name,
                        category,
                        r.descriptor.version,
                        self.snapshot.root.signed,
                        selection,
                        selection
                    ],
                )?;
                tx.execute(
                    "INSERT INTO components VALUES(?,?,?,?,?,?,?,?)",
                    params![
                        generation,
                        component.id,
                        root_id,
                        dest,
                        entry,
                        b.archive_sha256,
                        inv,
                        tree
                    ],
                )?;
                tx.execute(
                    "INSERT INTO installations VALUES(?,?,?,'ready',1)",
                    params![product, generation, r.descriptor.version],
                )?;
                for e in &inventory.entries {
                    let normalized = archive::normalized(&e.path);
                    tx.execute(
                        "INSERT INTO owned VALUES(?,?,?,?,?,?,?,?,?,?)",
                        params![
                            generation,
                            component.id,
                            root_id,
                            e.path,
                            normalized,
                            e.kind,
                            e.size as i64,
                            e.sha256,
                            if e.executable { 493 } else { 420 },
                            e.target
                        ],
                    )?;
                    tx.execute(
                        "INSERT INTO active_ownership VALUES(?,?,?)",
                        params![root_id, normalized, generation],
                    )?;
                }
                Ok(())
            },
        );
        if crate::recovery::reconcile(db, &op, self.owner, || Ok(())).is_err() {
            let _ = stage.keep();
            return Err(Error::Conflict);
        }
        result
    }
}

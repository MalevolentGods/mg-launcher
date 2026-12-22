use crate::store::*;
use catalog::{Snapshot, VerifiedRoot};
use rusqlite::{OptionalExtension, params};
pub struct Feed<'a> {
    pub key_id: &'a str,
    pub key: &'a str,
}
impl Feed<'_> {
    fn root(&self, data: &[u8]) -> Result<VerifiedRoot> {
        VerifiedRoot::verify(data, self.key_id, self.key).map_err(|_| Error::Conflict)
    }
    fn retained(&self, db: &Store, root: &mut VerifiedRoot) -> Result<()> {
        let mut stmt = db.conn().prepare("SELECT signed FROM withdrawal_roots")?;
        for bytes in stmt.query_map([], |r| r.get::<_, Vec<u8>>(0))? {
            root.denied.retain(&self.root(&bytes?)?.denied);
        }
        Ok(())
    }
    pub fn cached(&self, db: &Store) -> Result<Option<Snapshot>> {
        let data: Option<Vec<u8>> =
            db.conn()
                .query_row("SELECT snapshot FROM library", [], |r| r.get(0))?;
        let Some(data) = data else { return Ok(None) };
        let mut root = self.root(&data)?;
        self.retained(db, &mut root)?;
        let mut query = db
            .conn()
            .prepare("SELECT bytes FROM history_pages ORDER BY ordinal")?;
        let pages = query
            .query_map([], |r| r.get::<_, Vec<u8>>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Some(
            root.complete(&pages.iter().map(Vec::as_slice).collect::<Vec<_>>(), None)
                .map_err(|_| Error::Conflict)?,
        ))
    }
    pub fn repeat(&self, db: &mut Store, now: i64) -> Result<Snapshot> {
        let snapshot = self.cached(db)?.ok_or(Error::Conflict)?;
        if db.conn().execute("UPDATE library SET status='verified',last_success=?1,next_due=?1+86400,revision=revision+1 WHERE root_digest=?2 AND etag IS NOT NULL",params![now,snapshot.root.digest])?!=1{return Err(Error::Conflict)}
        Ok(snapshot)
    }
    pub fn promote(
        &self,
        db: &mut Store,
        bytes: &[u8],
        pages: &[&[u8]],
        etag: Option<&str>,
        now: i64,
    ) -> Result<Snapshot> {
        let result = self.accept(db, bytes, pages, etag, now);
        if result.is_err() {
            db.conn().execute(
                "UPDATE library SET status='invalid',revision=revision+1",
                [],
            )?;
        }
        result
    }
    fn accept(
        &self,
        db: &mut Store,
        bytes: &[u8],
        pages: &[&[u8]],
        etag: Option<&str>,
        now: i64,
    ) -> Result<Snapshot> {
        let mut root = self.root(bytes)?;
        let seq = root.data.sequence as i64;
        // Rebuild damaged bytes only from the exact signed root already accepted.
        // Keep release history, withdrawals and the replay floor authoritative.
        let prior = match self.cached(db) {
            Err(Error::Conflict)
                if db
                    .conn()
                    .prepare("SELECT 1 FROM library WHERE highest_sequence=? AND root_digest=?")?
                    .exists(params![seq, root.digest])? =>
            {
                None
            }
            result => result?,
        };
        // The replay floor and withdrawals take effect even if referenced pages fail.
        let tx = db.db.transaction()?;
        tx.execute("UPDATE library SET highest_sequence=?,root_digest=?,latest_root=?,status='refreshing',revision=revision+1",params![seq,root.digest,bytes])?;
        if !root.data.withdrawals.is_empty() {
            tx.execute(
                "INSERT OR IGNORE INTO withdrawal_roots VALUES(?,?)",
                params![root.digest, bytes],
            )?;
        }
        tx.commit()?;
        self.retained(db, &mut root)?;
        let snapshot = root
            .complete(pages, prior.as_ref())
            .map_err(|_| Error::Conflict)?;
        let tx = db.db.transaction()?;
        for item in &snapshot.releases {
            let id = &item.descriptor.product_id;
            let version = &item.descriptor.version;
            let rid = item.listing.release_id as i64;
            let old = tx
                .query_row(
                    "SELECT release,digest FROM release_history WHERE product=? AND version=?",
                    params![id, version],
                    |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
                )
                .optional()?;
            if old.is_some_and(|(r, d)| r != rid || d != item.digest) {
                return Err(Error::Conflict);
            }
            tx.execute("INSERT INTO release_history VALUES(?,?,?,?) ON CONFLICT(product,version) DO NOTHING",params![id,version,rid,item.digest])?;
        }
        tx.execute("DELETE FROM history_pages", [])?;
        for (i, page) in pages.iter().enumerate() {
            tx.execute(
                "INSERT INTO history_pages VALUES(?,?)",
                params![i as i64, page],
            )?;
        }
        tx.execute("UPDATE library SET snapshot=?1,etag=?2,status='verified',last_success=?3,next_due=?3+86400,revision=revision+1",params![bytes,etag,now])?;
        tx.commit()?;
        Ok(snapshot)
    }
}
#[derive(serde::Serialize, Clone)]
pub struct Part {
    pub id: String,
    pub label: &'static str,
    pub location: &'static str,
    pub selected: bool,
    pub required: bool,
    pub requires: Vec<String>,
    pub bytes: u64,
}
#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub featured_rank: Option<u32>,
    pub notes: String,
    pub version: Option<String>,
    pub installed: Option<String>,
    pub health: String,
    pub favorite: bool,
    pub revision: i64,
    pub reason: Option<String>,
    pub parts: Vec<Part>,
}
pub fn items(db: &Store, snapshot: Option<&Snapshot>, os: [u32; 3]) -> Result<Vec<Item>> {
    let mut items = Vec::new();
    let native = platform::preflight::NATIVE;
    if let Some(s) = snapshot {
        for p in &s.root.data.products {
            let pref = db.preference(&p.id)?;
            let mut reason = Some("No available release");
            let mut version = None;
            let mut notes = String::new();
            let mut parts = vec![];
            for r in s
                .releases
                .iter()
                .filter(|r| r.descriptor.product_id == p.id)
            {
                if s.root.denied.blocks(&p.id, r.version, native) {
                    reason = Some("Release withdrawn");
                    continue;
                }
                if let Err(e) = crate::resolve::resolve(r, None, native, os) {
                    reason = Some(e);
                    continue;
                }
                if p.category == catalog::product::Category::Plugin {
                    for c in &r.descriptor.components {
                        use catalog::component::Role;
                        let (label, location) = match c.role {
                            Role::Vst3 => ("VST3", "Isolated plugin folder"),
                            Role::Portable => ("Standalone", "Test library"),
                            Role::Presets => ("Factory presets", "Managed presets"),
                            Role::Docs => ("Documentation", "Managed documents"),
                        };
                        if let Some(b) = c.builds.iter().find(|b| b.target == native) {
                            parts.push(Part {
                                id: c.id.clone(),
                                label,
                                location,
                                selected: c.default,
                                required: c.required,
                                requires: c.requires.clone(),
                                bytes: b.archive_bytes,
                            });
                        }
                    }
                }
                version = Some(r.version.to_string());
                notes = r.descriptor.notes.clone();
                reason = None;
                break;
            }
            let category = match p.category {
                catalog::product::Category::Game => "game",
                catalog::product::Category::Application => "application",
                catalog::product::Category::Plugin => "plugin",
            };
            items.push(Item {
                id: p.id.clone(),
                name: p.name.clone(),
                category: category.into(),
                description: p.description.clone(),
                featured_rank: p.featured_rank,
                notes,
                version,
                installed: None,
                health: "absent".into(),
                favorite: pref.favorite,
                revision: pref.revision,
                reason: reason.map(str::to_owned),
                parts,
            });
        }
    }
    let mut stmt=db.conn().prepare("SELECT i.product,g.name,i.version,i.health,g.category FROM installations i JOIN generations g ON g.id=i.generation")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let health=if db.conn().prepare("SELECT 1 FROM operations WHERE product=? AND phase IN ('prepared','replacing','checking','recovering')")?.exists([&id])?{"recovering".into()}else{row.get(3)?};
        if let Some(item) = items.iter_mut().find(|p| p.id == id) {
            item.installed = Some(row.get(2)?);
            item.health = health;
        } else {
            let pref = db.preference(&id)?;
            items.push(Item {
                id,
                name: row.get(1)?,
                category: row.get(4)?,
                description: "Installed locally".into(),
                featured_rank: None,
                notes: String::new(),
                version: None,
                installed: Some(row.get(2)?),
                health,
                favorite: pref.favorite,
                revision: pref.revision,
                reason: None,
                parts: vec![],
            });
        }
    }
    Ok(items)
}

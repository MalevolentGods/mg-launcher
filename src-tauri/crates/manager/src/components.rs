//! The isolated desktop shares one transaction across all selected components.
//! Retain a verified file by reference in the same commit as its generation.
use crate::transfer::Archive;
use crate::{
    archive::{self, Inventory},
    authorize::Binding,
    backup, install,
    store::*,
    transaction::{self, observe, path},
    verify,
};
use catalog::{build::Build, component::Role};
use platform::roots::Root;
use rusqlite::params;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use uuid::Uuid;
pub fn destination(role: Role, b: &Build) -> String {
    let prefix = match role {
        Role::Vst3 => "Plugins/",
        Role::Portable => "",
        _ => "Content/",
    };
    format!("{prefix}{}", b.root_name)
}
/// Recover only file slots retired by this product's last completed uninstall.
/// A retained preset directory and all its other contents remain user-owned.
pub fn retired_presets(
    db: &Store,
    root: &Root,
    product: &str,
    dest: &str,
) -> Result<(BTreeSet<String>, String)> {
    let folder = path(root, dest)?;
    let digest = observe(&folder)?.ok_or(Error::Conflict)?;
    if !folder.is_dir() {
        return Err(Error::Conflict);
    }
    let mut query = db.conn().prepare(
        "SELECT old_path FROM steps
        WHERE operation=(SELECT id FROM operations WHERE product=? AND action='uninstall'
            AND phase='complete' ORDER BY rowid DESC LIMIT 1)
        AND root=? AND intent='remove' AND verified=1 AND instr(old_path,? || '/')=1",
    )?;
    let slots = query
        .query_map(params![product, root.id().to_string(), dest], |r| r.get(0))?
        .collect::<rusqlite::Result<BTreeSet<String>>>()?;
    if slots.is_empty() {
        return Err(Error::Conflict);
    }
    for slot in &slots {
        if observe(&path(root, slot)?)?.is_some() {
            return Err(Error::Conflict);
        }
    }
    Ok((slots, digest))
}
pub struct Part {
    pub id: String,
    pub role: Role,
    pub build: Build,
    pub cached: Option<Archive>,
}
pub struct Plan {
    pub binding: Binding,
    pub before: BTreeMap<String, Option<String>>,
    pub root: Root,
    pub parts: Vec<Part>,
    pub version: String,
    pub name: String,
    pub category: String,
    pub signed: Vec<u8>,
    pub healthy: bool,
    pub peak: u64,
    pub bytes: u64,
    pub removed: Vec<String>,
}
pub struct Verified(Plan);
pub struct Prepared {
    plan: Plan,
    stages: Vec<Staged>,
}
struct Staged {
    part: Part,
    dest: String,
    _directory: tempfile::TempDir,
    staged: String,
    tree: String,
    inv: Inventory,
    token: Uuid,
}
struct Move {
    live: String,
    stage: Option<String>,
    undo: String,
    before: Option<String>,
    after: Option<String>,
}
fn trusted(part: &Part, p: &Path, trust: impl Fn(&Path, &str) -> Result<()>) -> Result<()> {
    match part.role {
        Role::Vst3 => trust(p, platform::vst3::executable(p, &part.build)?),
        Role::Portable => trust(p, part.build.entry.as_deref().ok_or(Error::Conflict)?),
        _ => Ok(()),
    }
}
fn stage(part: Part, base: &Path, trust: impl Fn(&Path, &str) -> Result<()>) -> Result<Staged> {
    let b = &part.build;
    let retained = part.cached.as_ref().ok_or(Error::Conflict)?;
    let mut file = retained.file.try_clone()?;

    let (directory, mut inv) = archive::extract(&mut file, b, base)?;
    let p = directory.path().join(&b.root_name);
    trusted(&part, &p, trust)?;
    let tree = observe(&p)?.ok_or(Error::Conflict)?;
    let dest = destination(part.role, b);
    for e in &mut inv.entries {
        if e.kind != "file" {
            return Err(Error::Conflict);
        }
        e.path = format!(
            "{}{}",
            dest,
            e.path.strip_prefix(&b.root_name).ok_or(Error::Conflict)?
        );
    }
    let staged = p
        .strip_prefix(base)
        .map_err(|_| Error::Conflict)?
        .to_str()
        .ok_or(Error::Conflict)?
        .replace('\\', "/");
    Ok(Staged {
        dest,
        _directory: directory,
        staged,
        tree,
        inv,
        token: retained.token,
        part,
    })
}
impl Plan {
    fn moves(&self, db: &Store, stages: &[Staged], op: &str) -> Result<Vec<Move>> {
        let mut moves = vec![];
        let mut previous = BTreeMap::new();
        if let Some(old) = self.binding.source {
            verify::check_owner(db, &old.to_string())?;
            let mut stmt = db.conn().prepare(
                "SELECT component,destination,build_digest FROM components WHERE generation=?",
            )?;
            let mut rows = stmt.query([old.to_string()])?;
            while let Some(row) = rows.next()? {
                let id: String = row.get(0)?;
                let dest: String = row.get(1)?;
                let digest: String = row.get(2)?;
                previous.insert(id.clone(), dest.clone());
                let next = stages.iter().find(|s| s.part.id == id);
                if next.is_some_and(|s| s.dest != dest) {
                    return Err(Error::Conflict);
                }
                let actual = observe(&path(&self.root, &dest)?)?;
                if self.before.get(&id) != Some(&actual) {
                    return Err(Error::Conflict);
                }
                let owned = verify::files(db, &old.to_string(), &id)?;
                let status = verify::inspect(&self.root, &dest, owned.clone())?;
                if !status.healthy()
                    && !matches!(
                        self.binding.action.as_str(),
                        "uninstall" | "restore" | "repair"
                    )
                {
                    return Err(Error::Conflict);
                }
                if status.healthy()
                    && next.is_some_and(|s| s.part.build.archive_sha256 == digest)
                    && self.binding.action != "repair"
                {
                    continue;
                }
                if actual != observe(&path(&self.root, &dest)?)? {
                    return Err(Error::Conflict);
                }
                if status.preserved.is_empty() {
                    if actual.is_some() || next.is_some() {
                        moves.push(Move {
                            live: dest,
                            stage: next.map(|s| s.staged.clone()),
                            undo: format!(".undo-{op}-{}", moves.len()),
                            before: actual,
                            after: next.map(|s| s.tree.clone()),
                        });
                    }
                } else {
                    // Never move a directory containing personal entries. Change only the
                    // recorded files. Refuse new paths in a mixed tree until explicitly resolved.
                    if let Some(s) = next
                        && (s.inv.entries.len() != owned.len()
                            || s.inv.entries.iter().any(|e| !owned.contains_key(&e.path)))
                    {
                        return Err(Error::Conflict);
                    }
                    for live in owned.into_keys() {
                        let before = observe(&path(&self.root, &live)?)?;
                        let staged = next.map(|s| format!("{}{}", s.staged, &live[dest.len()..]));
                        let after = match &staged {
                            Some(rel) => observe(&path(&self.root, rel)?)?,
                            None => None,
                        };
                        if before.is_some() || after.is_some() {
                            moves.push(Move {
                                live,
                                stage: staged,
                                undo: format!(".undo-{op}-{}", moves.len()),
                                before,
                                after,
                            });
                        }
                    }
                }
            }
        }
        for s in stages {
            if !previous.contains_key(&s.part.id) {
                if let Some(Some(expected)) = self.before.get(&s.part.id) {
                    if self.binding.action != "install" || s.part.role != Role::Presets {
                        return Err(Error::Conflict);
                    }
                    let (slots, digest) =
                        retired_presets(db, &self.root, &self.binding.product, &s.dest)?;
                    if &digest != expected || slots.len() != s.inv.entries.len() {
                        return Err(Error::Conflict);
                    }
                    for entry in &s.inv.entries {
                        if !slots.contains(&entry.path) {
                            return Err(Error::Conflict);
                        }
                        moves.push(Move {
                            live: entry.path.clone(),
                            stage: Some(format!("{}{}", s.staged, &entry.path[s.dest.len()..])),
                            undo: format!(".undo-{op}-{}", moves.len()),
                            before: None,
                            after: entry.sha256.clone(),
                        });
                    }
                    continue;
                }
                moves.push(Move {
                    live: s.dest.clone(),
                    stage: Some(s.staged.clone()),
                    undo: format!(".undo-{op}-{}", moves.len()),
                    before: None,
                    after: Some(s.tree.clone()),
                });
            }
        }
        Ok(moves)
    }
    pub fn verify(mut self, mut files: BTreeMap<String, Archive>) -> Result<Verified> {
        for part in &mut self.parts {
            if part.cached.is_none() {
                part.cached = files.remove(&part.id);
            }
            let saved = part.cached.as_mut().ok_or(Error::Conflict)?;
            install::verify(&mut saved.file, &part.build)?;
        }
        Ok(Verified(self))
    }
}
impl Verified {
    pub fn stage(mut self, trust: impl Fn(&Path, &str) -> Result<()> + Copy) -> Result<Prepared> {
        let base = self.0.root.check()?;
        let stages = std::mem::take(&mut self.0.parts)
            .into_iter()
            .map(|part| stage(part, base, trust))
            .collect::<Result<Vec<_>>>()?;
        Ok(Prepared {
            plan: self.0,
            stages,
        })
    }
}
impl Prepared {
    pub fn commit(
        self,
        db: &mut Store,
        op: Uuid,
        owner: &str,
        trust: impl Fn(&Path, &str) -> Result<()> + Copy,
        mut guard: impl FnMut() -> Result<()>,
        mut progress: impl FnMut(&Store),
    ) -> Result<()> {
        let Prepared { plan, stages } = self;
        let op = op.to_string();
        let root = &plan.root;
        let b = &plan.binding;
        let moves = plan.moves(db, &stages, &op)?;
        let changes = moves
            .iter()
            .map(|m| {
                transaction::Change::new(
                    root,
                    &m.live,
                    m.stage.as_deref(),
                    &m.undo,
                    m.before.clone(),
                    m.after.clone(),
                )
            })
            .collect::<Result<Vec<_>>>()?;
        let generation = Uuid::new_v4().to_string();
        let selection = serde_json::to_string(&b.closure).map_err(|_| Error::Conflict)?;
        let rid = root.id().to_string();
        let product = &b.product;
        let result = transaction::apply(
            db,
            &op,
            &changes,
            &mut guard,
            |state, step| {
                if matches!(step, "prepared" | "replacing" | "checking") {
                    progress(state)
                }
            },
            |tx| {
                if b.action == "uninstall" {
                    crate::uninstall::commit(tx, &op, b)?;
                } else if let Some(source) = b.source
                    && tx.execute(
                        "DELETE FROM installations WHERE product=? AND generation=?",
                        params![product, source.to_string()],
                    )? != 1
                {
                    return Err(Error::Conflict);
                }
                if b.action != "uninstall" {
                    tx.execute(
                        "INSERT INTO generations VALUES(?,?,?,?,?,?,?,?)",
                        params![
                            generation,
                            product,
                            plan.name,
                            plan.category,
                            plan.version,
                            plan.signed,
                            selection,
                            selection
                        ],
                    )?;
                    tx.execute(
                        "INSERT INTO installations VALUES(?,?,?,'ready',1)",
                        params![product, generation, plan.version],
                    )?;
                    for s in &stages {
                        let part = &s.part;
                        let build = &part.build;
                        let dest = path(root, &s.dest)?;
                        trusted(part, &dest, trust)?;
                        let inv = serde_json::to_vec(&s.inv).map_err(|_| Error::Conflict)?;
                        tx.execute(
                            "INSERT INTO components VALUES(?,?,?,?,?,?,?,?)",
                            params![
                                generation,
                                part.id,
                                rid,
                                s.dest,
                                build.entry,
                                build.archive_sha256,
                                inv,
                                s.tree
                            ],
                        )?;
                        tx.execute(
                            "INSERT INTO saved_archives VALUES(?,?,?)",
                            params![generation, part.id, s.token.to_string()],
                        )?;
                        for e in &s.inv.entries {
                            if observe(&path(root, &e.path)?)? != e.sha256 {
                                return Err(Error::Conflict);
                            }
                            let normalized = archive::normalized(&e.path);
                            tx.execute(
                                "INSERT INTO owned VALUES(?,?,?,?,?,?,?,?,?,?)",
                                params![
                                    generation,
                                    part.id,
                                    rid,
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
                                params![rid, normalized, generation],
                            )?;
                        }
                    }
                    backup::publish(
                        tx,
                        product,
                        b.source,
                        &b.action,
                        &plan.version,
                        plan.healthy,
                    )?;
                }
                backup::prune(tx, product)?;
                Ok(())
            },
        );
        if crate::recovery::reconcile(db, &op, owner, &mut guard).is_err() {
            for s in stages {
                let _ = s._directory.keep();
            }
            return Err(Error::Conflict);
        }
        result
    }
}

use crate::{journal::Step, operation::Phase, store::*};
use platform::roots::Root;
use sha2::{Digest, Sha256};
#[cfg(unix)]
use std::fs::File;
use std::{
    io,
    path::{Path, PathBuf},
};
pub struct Change<'a> {
    pub root: &'a Root,
    pub live: &'a str,
    pub staged: Option<&'a str>,
    pub undo: &'a str,
    pub before: Option<String>,
    pub after: Option<String>,
}
impl<'a> Change<'a> {
    pub fn new(
        root: &'a Root,
        live: &'a str,
        staged: Option<&'a str>,
        undo: &'a str,
        before: Option<String>,
        after: Option<String>,
    ) -> Result<Self> {
        if before.is_none() && after.is_none() || staged.is_some() != after.is_some() {
            return Err(Error::Conflict);
        }
        let change = Self {
            root,
            live,
            staged,
            undo,
            before,
            after,
        };
        change.preflight()?;
        Ok(change)
    }
    fn preflight(&self) -> Result<()> {
        if observe(&path(self.root, self.live)?)? != self.before
            || observe(&path(self.root, self.undo)?)?.is_some()
        {
            return Err(Error::Conflict);
        }
        if let Some(stage) = self.staged
            && observe(&path(self.root, stage)?)? != self.after
        {
            return Err(Error::Conflict);
        }
        Ok(())
    }
}
pub(crate) fn path(root: &Root, rel: &str) -> Result<PathBuf> {
    if !catalog::build::relative(rel) {
        return Err(Error::Conflict);
    }
    let base = root.check()?;
    let out = base.join(rel);
    for ancestor in out.parent().ok_or(Error::Conflict)?.ancestors() {
        if ancestor == base {
            break;
        }
        let m = ancestor.symlink_metadata()?;
        if !m.is_dir() || m.is_symlink() || ancestor.canonicalize()? != ancestor {
            return Err(Error::Conflict);
        }
    }
    Ok(out)
}
pub fn observe(p: &Path) -> Result<Option<String>> {
    let m = match p.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        other => other?,
    };
    if m.is_dir() && !m.is_symlink() {
        if p.canonicalize()? != p {
            return Err(Error::Conflict);
        }
        let mut entries = std::fs::read_dir(p)?.collect::<io::Result<Vec<_>>>()?;
        entries.sort_by_key(|e| e.file_name());
        let mut hash = Sha256::new();
        for item in entries {
            let name = item.file_name();
            let name = name.to_str().ok_or(Error::Conflict)?;
            if !catalog::build::safe_name(name) {
                return Err(Error::Conflict);
            }
            hash.update((name.len() as u64).to_le_bytes());
            hash.update(name.as_bytes());
            let child = observe(&item.path())?.ok_or(Error::Conflict)?;
            hash.update(child.as_bytes());
        }
        return Ok(Some(format!("tree-{}", hex::encode(hash.finalize()))));
    }
    if !m.is_file() || m.is_symlink() {
        return Err(Error::Conflict);
    }
    let mut file = platform::roots::read_unique(p)?;
    let mut h = Sha256::new();
    io::copy(&mut file, &mut h)?;
    Ok(Some(hex::encode(h.finalize())))
}
/// A journal entry records intent, not continuing permission to move a path.
/// Recheck the active generation and overlapping claims on the same root.
pub(crate) fn check_claim(db: &Store, op: &str, root: &Root, live: &str) -> Result<()> {
    let (source, current, committed): (Option<String>, Option<String>, bool) =
        db.conn().query_row(
            "SELECT o.source,i.generation,o.phase='committed'
         FROM operations o LEFT JOIN installations i ON o.product=i.product WHERE o.id=?",
            [op],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
    if !committed && source != current {
        return Err(Error::Conflict);
    }
    if let Some(id) = &current {
        crate::verify::check_owner(db, id)?;
    }
    let normalized = crate::archive::normalized(live);
    if db
        .conn()
        .prepare(
            "SELECT 1 FROM active_ownership WHERE root=?1 AND generation IS NOT ?2
         AND (normalized=?3 OR instr(normalized,?3||'/')=1 OR instr(?3,normalized||'/')=1)",
        )?
        .exists(rusqlite::params![
            root.id().to_string(),
            current,
            normalized
        ])?
    {
        return Err(Error::Conflict);
    }
    Ok(())
}
pub(crate) fn move_checked(
    root: &Root,
    src: &str,
    dst: &str,
    expected: &str,
    guard: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let (from, to) = (path(root, src)?, path(root, dst)?);
    if observe(&from)?.as_deref() != Some(expected) || observe(&to)?.is_some() {
        return Err(Error::Conflict);
    }
    #[cfg(unix)]
    File::open(&from)?.sync_all()?;
    guard()?;
    root.check()?;
    platform::roots::move_exclusive(&from, &to)?;
    flush(&from)?;
    flush(&to)?;
    if observe(&path(root, dst)?)?.as_deref() != Some(expected) {
        return Err(Error::Conflict);
    }
    Ok(())
}
pub(crate) fn flush(path: &Path) -> Result<()> {
    #[cfg(unix)]
    File::open(path.parent().ok_or(Error::Conflict)?)?.sync_all()?;
    #[cfg(windows)]
    let _ = path;
    Ok(())
}
/// Mutate only named owned files. The commit callback publishes the generation
/// and ownership rows in the same SQLite transaction as the commit marker.
pub fn apply(
    db: &mut Store,
    op: &str,
    changes: &[Change<'_>],
    mut guard: impl FnMut() -> Result<()>,
    mut checkpoint: impl FnMut(&Store, &str),
    commit: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<()>,
) -> Result<()> {
    if changes.is_empty()
        && !db
            .conn()
            .prepare("SELECT 1 FROM operations WHERE id=? AND action='uninstall'")?
            .exists([op])?
    {
        return Err(Error::Conflict);
    }
    let mut seen = std::collections::HashSet::new();
    for c in changes {
        c.preflight()?;
        for item in [Some(c.live), c.staged, Some(c.undo)].into_iter().flatten() {
            if !seen.insert(crate::archive::normalized(
                path(c.root, item)?.to_str().ok_or(Error::Conflict)?,
            )) {
                return Err(Error::Conflict);
            }
        }
    }
    guard()?;
    db.advance(op, Phase::Staging, Phase::Prepared)?;
    checkpoint(db, "prepared");
    for (i, c) in changes.iter().enumerate() {
        db.intent(&Step {
            operation: op,
            ordinal: i as i64,
            root: &c.root.id().to_string(),
            old_path: Some(c.live),
            new_path: c.staged,
            recovery: c.undo,
            old_inventory: c.before.as_deref().map(str::as_bytes),
            new_inventory: c.after.as_deref().map(str::as_bytes),
        })?;
        checkpoint(db, "intent");
    }
    db.advance(op, Phase::Prepared, Phase::Replacing)?;
    checkpoint(db, "replacing");
    for (i, c) in changes.iter().enumerate() {
        c.preflight()?;
        if let Some(hash) = &c.before {
            move_checked(c.root, c.live, c.undo, hash, || {
                guard()?;
                check_claim(db, op, c.root, c.live)
            })?;
            checkpoint(db, "outgoing")
        }
        if let (Some(hash), Some(stage)) = (&c.after, c.staged) {
            move_checked(c.root, stage, c.live, hash, || {
                guard()?;
                check_claim(db, op, c.root, c.live)
            })?;
            checkpoint(db, "incoming")
        }
        db.observed(op, i as i64, false)?;
        checkpoint(db, "recorded");
    }
    db.advance(op, Phase::Replacing, Phase::Checking)?;
    checkpoint(db, "checking");
    for (i, c) in changes.iter().enumerate() {
        if observe(&path(c.root, c.live)?)? != c.after
            || observe(&path(c.root, c.undo)?)? != c.before
        {
            return Err(Error::Conflict);
        }
        db.observed(op, i as i64, true)?;
        if i + 1 < changes.len() {
            checkpoint(db, "component_verified");
        }
    }
    checkpoint(db, "verified");
    guard()?;
    for c in changes {
        check_claim(db, op, c.root, c.live)?;
    }
    let tx = db.db.transaction()?;
    commit(&tx)?;
    if tx.execute(
        "UPDATE operations SET phase='committed' WHERE id=? AND phase='checking'",
        [op],
    )? != 1
    {
        return Err(Error::Conflict);
    }
    tx.execute("UPDATE library SET revision=revision+1", [])?;
    tx.commit()?;
    checkpoint(db, "committed");
    Ok(())
}

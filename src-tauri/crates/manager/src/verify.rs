use crate::{
    store::*,
    transaction::{observe, path},
};
use platform::roots::Root;
use rusqlite::params;
use std::collections::BTreeMap;
#[derive(Default, serde::Serialize, Clone)]
pub struct Report {
    pub missing: Vec<String>,
    pub modified: Vec<String>,
    pub preserved: Vec<String>,
}
impl Report {
    pub fn healthy(&self) -> bool {
        self.modified.is_empty() && self.missing.is_empty()
    }
}
pub fn files(db: &Store, generation: &str, component: &str) -> Result<BTreeMap<String, String>> {
    Ok(db
        .conn()
        .prepare(
            "SELECT relative,digest FROM owned WHERE generation=? AND component=? AND kind='file'",
        )?
        .query_map(params![generation, component], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?
        .collect::<rusqlite::Result<_>>()?)
}
/// Never traverse a symlink or infer ownership of an unlisted child.
pub fn inspect(root: &Root, dest: &str, mut expected: BTreeMap<String, String>) -> Result<Report> {
    let mut report = Report::default();
    let mut stack = vec![dest.to_owned()];
    while let Some(rel) = stack.pop() {
        let p = path(root, &rel)?;
        let meta = match p.symlink_metadata() {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        if meta.is_symlink() || p.canonicalize()? != p {
            return Err(Error::Conflict);
        }
        if meta.is_dir() {
            if expected.contains_key(&rel) {
                return Err(Error::Conflict);
            }
            let mut empty = true;
            for item in p.read_dir()? {
                let name = item?
                    .file_name()
                    .into_string()
                    .map_err(|_| Error::Conflict)?;
                if !catalog::build::safe_name(&name) {
                    return Err(Error::Conflict);
                }
                stack.push(format!("{rel}/{name}"));
                empty = false;
            }
            if empty && rel != dest && !expected.keys().any(|k| k.starts_with(&format!("{rel}/"))) {
                report.preserved.push(rel)
            }
        } else if let Some(digest) = expected.remove(&rel) {
            if observe(&p)?.as_ref() != Some(&digest) {
                report.modified.push(rel);
            }
        } else if meta.is_file() && rel != dest {
            report.preserved.push(rel)
        } else {
            return Err(Error::Conflict);
        }
    }
    report.missing.extend(expected.into_keys());
    Ok(report)
}
/// Only an active installation can authorize file changes. Retained
/// generations may describe the same paths but never confer ownership.
pub(crate) fn check_owner(db: &Store, id: &str) -> Result<()> {
    if db
        .conn()
        .prepare(
            "SELECT 1 FROM owned o WHERE o.generation=? AND NOT EXISTS (
           SELECT 1 FROM active_ownership a WHERE a.root=o.root
           AND a.normalized=o.normalized AND a.generation=o.generation)",
        )?
        .exists([id])?
    {
        return Err(Error::Conflict);
    }
    Ok(())
}

pub fn generation(db: &Store, root: &Root, id: &str) -> Result<Report> {
    check_owner(db, id)?;
    let mut report = Report::default();
    let mut stmt = db
        .conn()
        .prepare("SELECT component,destination,root FROM components WHERE generation=?")?;
    let mut rows = stmt.query([id])?;
    while let Some(row) = rows.next()? {
        if row.get::<_, String>(2)? != root.id().to_string() {
            return Err(Error::Conflict);
        }
        let c: String = row.get(0)?;
        let r = inspect(root, &row.get::<_, String>(1)?, files(db, id, &c)?)?;
        report.missing.extend(r.missing);
        report.modified.extend(r.modified);
        report.preserved.extend(r.preserved);
    }
    Ok(report)
}

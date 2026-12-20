use crate::{
    store::*,
    transaction::{check_claim, flush, move_checked, observe, path},
};
use rusqlite::params;
pub fn reconcile(
    db: &mut Store,
    op: &str,
    owner: &str,
    mut guard: impl FnMut() -> Result<()>,
) -> Result<()> {
    let phase: String = db
        .db
        .query_row("SELECT phase FROM operations WHERE id=?", [op], |r| {
            r.get(0)
        })?;
    if matches!(phase.as_str(), "failed" | "complete" | "cancelled") {
        return Ok(());
    }
    let committed = phase == "committed";
    if !committed {
        if !matches!(
            phase.as_str(),
            "prepared" | "replacing" | "checking" | "recovering"
        ) {
            return Err(Error::Conflict);
        }
        db.db
            .execute("UPDATE operations SET phase='recovering' WHERE id=?", [op])?;
    }
    let mut stmt=db.db.prepare("SELECT root,old_path,new_path,recovery,cast(old_inventory as text),cast(new_inventory as text) FROM steps WHERE operation=? ORDER BY ordinal DESC")?;
    let mut rows = stmt.query([op])?;
    while let Some(row) = rows.next()? {
        let root = db.portable(
            row.get::<_, String>(0)?
                .parse()
                .map_err(|_| Error::Conflict)?,
            owner,
        )?;
        let live: String = row.get(1)?;
        let stage: Option<String> = row.get(2)?;
        let undo: String = row.get(3)?;
        let before: Option<String> = row.get(4)?;
        let after: Option<String> = row.get(5)?;
        let mut authorize = || {
            guard()?;
            check_claim(db, op, &root, &live)
        };
        let live_path = path(&root, &live)?;
        let undo_path = path(&root, &undo)?;
        let current = observe(&live_path)?;
        let saved = observe(&undo_path)?;
        if committed {
            if current != after || saved.is_some() && saved != before {
                return Err(Error::Conflict);
            }
            if saved.is_some() {
                if observe(&path(&root, &undo)?)? != before {
                    return Err(Error::Conflict);
                }
                authorize()?;
                if undo_path.is_dir() {
                    std::fs::remove_dir_all(&undo_path)?;
                } else {
                    std::fs::remove_file(&undo_path)?;
                }
                flush(&undo_path)?
            }
            continue;
        }
        if saved.is_some() && saved != before {
            return Err(Error::Conflict);
        }
        if current == before && saved.is_none() {
            continue;
        }
        if saved != before {
            return Err(Error::Conflict);
        }
        if let Some(hash) = &current {
            if current != after {
                return Err(Error::Conflict);
            }
            move_checked(
                &root,
                &live,
                stage.as_deref().ok_or(Error::Conflict)?,
                hash,
                &mut authorize,
            )?;
        }
        if let Some(hash) = &before {
            move_checked(&root, &undo, &live, hash, authorize)?;
        }
        if observe(&live_path)? != before {
            return Err(Error::Conflict);
        }
    }
    db.db.execute(
        "UPDATE operations SET phase=?1, guidance=?2, error=CASE WHEN ?1='failed' THEN 'rolled_back' ELSE NULL END WHERE id=?3",
        params![
            if committed { "complete" } else { "failed" },
            (!committed).then_some(
                "Recovery complete. The previous state was restored. Retry to start again."
            ),
            op
        ],
    )?;
    Ok(())
}

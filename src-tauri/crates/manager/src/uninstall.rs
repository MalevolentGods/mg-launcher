//! Recheck removal authority independently of the desktop preview.
use crate::{operation::Receipt, store::*};
use rusqlite::{Transaction, params};

pub(crate) fn authorize(tx: &Transaction<'_>, request: &Receipt<'_>) -> Result<()> {
    let source = request.source.ok_or(Error::Conflict)?;
    if request.automatic
        || request.target.is_some()
        || !tx
            .prepare(
                "SELECT 1 FROM installations i LEFT JOIN preferences p USING(product)
             WHERE i.product=? AND i.generation=? AND coalesce(p.revision,0)=?",
            )?
            .exists(params![
                request.product,
                source.to_string(),
                request.policy_revision
            ])?
    {
        return Err(Error::Conflict);
    }
    Ok(())
}

#[cfg(feature = "fixtures")]
pub(crate) fn commit(
    tx: &Transaction<'_>,
    operation: &str,
    b: &crate::authorize::Binding,
) -> Result<()> {
    let source = b.source.ok_or(Error::Conflict)?.to_string();
    if !b.closure.is_empty() || b.action != "uninstall" {
        return Err(Error::Conflict);
    }
    let (selection, backup): (String, String) = tx.query_row(
        "SELECT o.selection,coalesce(b.generation,'') FROM operations o
         JOIN installations i USING(product)
         LEFT JOIN preferences p USING(product)
         LEFT JOIN backups b USING(product)
         WHERE o.id=? AND o.product=? AND o.action='uninstall' AND o.origin='manual'
         AND o.phase='checking' AND o.source=i.generation AND i.generation=?
         AND o.policy_revision=coalesce(p.revision,0) AND o.policy_revision=?",
        params![operation, b.product, source, b.policy],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let (_, confirmed): (serde::de::IgnoredAny, crate::authorize::Binding) =
        serde_json::from_str(&selection).map_err(|_| Error::Conflict)?;
    // The preview binds release digest, backup, active generation, then file observations.
    if confirmed != *b || b.digests.get(1) != Some(&backup) || b.digests.get(2) != Some(&source) {
        return Err(Error::Conflict);
    }
    if tx.execute(
        "DELETE FROM installations WHERE product=? AND generation=?",
        params![b.product, source],
    )? != 1
    {
        return Err(Error::Conflict);
    }
    tx.execute("DELETE FROM backups WHERE product=?", [&b.product])?;
    tx.execute(
        "UPDATE preferences SET pin=NULL,declined=NULL,revision=revision+1 WHERE product=?",
        [&b.product],
    )?;
    Ok(())
}

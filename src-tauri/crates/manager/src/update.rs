use crate::store::*;
use rusqlite::{OptionalExtension, params};
use uuid::Uuid;
pub fn await_approval(db: &Store, id: &str, version: &str, reason: &str) -> Result<()> {
    db.conn().execute("INSERT INTO approval_waits(product,release,reason,token) VALUES(?,?,?,?) ON CONFLICT(product) DO UPDATE SET release=excluded.release, reason=excluded.reason, token=excluded.token WHERE release!=excluded.release OR reason!=excluded.reason",params![id,version,reason,Uuid::new_v4().to_string()])?;
    Ok(())
}
pub fn decline(db: &mut Store, token: Uuid) -> Result<bool> {
    let tx = db.db.transaction()?;
    let declined = tx
        .query_row(
            "DELETE FROM approval_waits WHERE token=? RETURNING product,release",
            [token.to_string()],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?;
    let Some((id, version)) = declined else {
        return Ok(false);
    };
    tx.execute(
        "UPDATE preferences SET declined=?,revision=revision+1 WHERE product=?",
        params![version, id],
    )?;
    tx.execute("UPDATE library SET revision=revision+1", [])?;
    tx.commit()?;
    Ok(true)
}

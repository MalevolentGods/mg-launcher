use crate::store::*;
pub fn allowed(db: &Store, now: i64, manual: bool) -> Result<bool> {
    Ok(db.conn().query_row("SELECT coalesce(retry_at,0)<=?1 AND (?2 OR coalesce(next_due,0)<=?1) FROM library,refresh_policy",rusqlite::params![now,manual],|r|r.get(0))?)
}
#[test]
fn daily_and_backoff() {
    let d = tempfile::tempdir().unwrap();
    let db = Store::open(&d.path().join("db")).unwrap();
    assert!(allowed(&db, 0, false).unwrap());
    db.conn()
        .execute("UPDATE library SET next_due=86400", [])
        .unwrap();
    assert!(!allowed(&db, 86399, false).unwrap());
    assert!(allowed(&db, 86400, false).unwrap());
    assert!(allowed(&db, 1, true).unwrap());
    db.conn()
        .execute("UPDATE refresh_policy SET retry_at=61", [])
        .unwrap();
    assert!(!allowed(&db, 60, true).unwrap());
    assert!(allowed(&db, 61, true).unwrap());
}

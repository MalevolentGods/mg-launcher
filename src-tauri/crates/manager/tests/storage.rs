use manager::{
    operation::{Phase, transition},
    preferences::Change,
    store::Store,
};
use platform::roots::Root;
use rusqlite::Connection;
#[test]
fn fresh_persist_and_reject_bad_references() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("test.db");
    let mut db = Store::open(&path).unwrap();
    assert!(Store::open(&path).is_err());
    let p = db.preference("fixture-score").unwrap();
    assert!(!p.favorite && !p.automatic);
    assert!(
        db.change("fixture-score", 0, Change::Favorite(true))
            .unwrap()
            .favorite
    );
    assert!(
        db.change("fixture-score", 0, Change::Automatic(true))
            .is_err()
    );
    assert!(db.change("fixture-score", 1, Change::PinCurrent).is_err());
    assert!(
        db.conn()
            .execute("UPDATE library SET default_root='fake'", [])
            .is_err()
    );
    assert!(
        db.conn()
            .execute("UPDATE preferences SET automatic=2", [])
            .is_err()
    );
    drop(db);
    assert!(
        Store::open(&path)
            .unwrap()
            .preference("fixture-score")
            .unwrap()
            .favorite
    );
    assert!(!transition(Phase::Complete, Phase::Replacing));
    assert!(transition(Phase::Checking, Phase::Committed));
}
#[test]
fn upgrade_and_failed_migration() {
    let d = tempfile::tempdir().unwrap();
    for broken in [false, true] {
        let path = d.path().join(format!("{broken}.db"));
        let db = Connection::open(&path).unwrap();
        db.execute_batch(include_str!("../migrations/001_library.sql"))
            .unwrap();
        db.execute_batch("PRAGMA user_version=1").unwrap();
        if broken {
            db.execute_batch("CREATE TABLE operations (x)").unwrap()
        }
        drop(db);
        let result = Store::open(&path);
        assert_eq!(result.is_err(), broken);
        drop(result);
        let db = Connection::open(&path).unwrap();
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            if broken { 1 } else { 11 }
        );
        assert_eq!(db.prepare("SELECT * FROM preferences").is_err(), broken);
        assert!(path.with_extension("db.before-1").exists());
    }
}
#[test]
fn reject_stale_native_roots() {
    let d = tempfile::tempdir().unwrap();
    let sub = d.path().join("game");
    std::fs::create_dir(&sub).unwrap();
    let root = Root::portable(&sub).unwrap();
    assert!(root.check().is_ok());
    std::fs::rename(&sub, d.path().join("detached")).unwrap();
    std::fs::create_dir(&sub).unwrap();
    assert!(root.check().is_err());
}
#[test]
fn receipts_are_idempotent_and_scoped() {
    use manager::operation::Receipt;
    use uuid::Uuid;
    let d = tempfile::tempdir().unwrap();
    let mut db = Store::open(&d.path().join("library.db")).unwrap();
    let root = Root::portable(d.path()).unwrap();
    db.remember_portable(&root, "a").unwrap();
    assert!(db.portable(root.id(), "b").is_err());
    assert!(db.portable(root.id(), "a").is_ok());
    let mut r = Receipt {
        request: Uuid::new_v4(),
        quote: Uuid::new_v4(),
        operation: Uuid::new_v4(),
        product: "fixture-score",
        action: "install",
        source: None,
        target: None,
        selection: "[]",
        automatic: false,
        policy_revision: 0,
        sequence: 1,
        retry_of: None,
    };
    let op = db.enqueue(&r).unwrap();
    assert_eq!(db.enqueue(&r).unwrap(), op);
    r.quote = Uuid::new_v4();
    assert!(db.enqueue(&r).is_err());
    r.operation = Uuid::new_v4();
    r.request = Uuid::new_v4();
    r.retry_of = Some(op);
    assert!(db.enqueue(&r).is_err());
    db.advance(&op.to_string(), Phase::Queued, Phase::Failed)
        .unwrap();
    assert!(db.enqueue(&r).is_ok());
}

#[test]
fn uninstall_requires_manual_authority_and_the_active_generation() {
    use manager::operation::Receipt;
    use uuid::Uuid;
    let current = Uuid::new_v4();
    for (automatic, source, policy_revision) in [
        (true, Some(current), 0),
        (false, None, 0),
        (false, Some(Uuid::new_v4()), 0),
        (false, Some(current), 1),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Store::open(&dir.path().join("library.db")).unwrap();
        db.conn().execute("INSERT INTO generations VALUES(?,'fixture-gain','Gain','plugin','1.0.0',x'00','[]','[]')",[current.to_string()]).unwrap();
        db.conn()
            .execute(
                "INSERT INTO installations VALUES('fixture-gain',?,'1.0.0','ready',1)",
                [current.to_string()],
            )
            .unwrap();
        let r = Receipt {
            request: Uuid::new_v4(),
            quote: Uuid::new_v4(),
            operation: Uuid::new_v4(),
            product: "fixture-gain",
            action: "uninstall",
            source,
            target: None,
            selection: "[]",
            automatic,
            policy_revision,
            sequence: 1,
            retry_of: None,
        };
        assert!(db.enqueue(&r).is_err());
        assert_eq!(
            db.conn()
                .query_row("SELECT count(*) FROM operations", [], |r| r
                    .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
}

#[test]
fn full_database_rolls_back_and_writes_resume_after_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.db");
    let db = Store::open(&path).unwrap();
    let conn = db.conn();
    conn.execute_batch("UPDATE library SET revision=7").unwrap();
    let pages: i64 = conn
        .query_row("PRAGMA page_count", [], |r| r.get(0))
        .unwrap();
    conn.pragma_update(None, "max_page_count", pages).unwrap();
    // Fill only SQLite's logical page budget, never the host volume.
    let err = conn
        .execute_batch(
            "BEGIN; UPDATE library SET revision=8;
        INSERT INTO history_pages VALUES(0,zeroblob(1048576)); COMMIT;",
        )
        .unwrap_err();
    assert_eq!(err.sqlite_error_code(), Some(rusqlite::ErrorCode::DiskFull));
    assert!(conn.is_autocommit());
    drop(db);
    let db = Store::open(&path).unwrap();
    assert!(
        db.conn()
            .prepare(
                "SELECT 1 FROM library WHERE revision=7 AND NOT EXISTS(SELECT 1 FROM history_pages)"
            )
            .unwrap()
            .exists([])
            .unwrap()
    );
    db.conn()
        .execute("INSERT INTO history_pages VALUES(0,zeroblob(1048576))", [])
        .unwrap();
}

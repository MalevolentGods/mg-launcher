use manager::{
    diagnostics::{Outcome, record},
    operation::Phase,
};
#[test]
fn bounded_records() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("ops.log");
    let id = uuid::Uuid::new_v4();
    for _ in 0..40 {
        record(&file, id, Phase::Staging, Outcome::Busy, 23, 512).unwrap();
    }
    for path in [file.clone(), file.with_extension("previous")] {
        let body = std::fs::read_to_string(path).unwrap();
        assert!(
            body.len() <= 512
                && body.contains(&id.to_string())
                && !body.contains('/')
                && !body.contains('?')
        );
    }
}

#[test]
fn private_database_and_lock_reject_links() {
    use manager::store::Store;
    for leaf in ["library.db", "library.db.lock"] {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("library.db");
        let other = tmp.path().join("neighbor");
        std::fs::write(&other, b"").unwrap();
        std::fs::hard_link(&other, tmp.path().join(leaf)).unwrap();
        assert!(Store::open(&path).is_err(), "{leaf}");
        assert_eq!(std::fs::metadata(other).unwrap().len(), 0);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("library.db");
        symlink(tmp.path().join("outside"), &path).unwrap();
        assert!(Store::open(&path).is_err());
        assert!(!tmp.path().join("outside").exists());
        std::fs::remove_file(&path).unwrap();
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch(include_str!("../migrations/001_library.sql"))
            .unwrap();
        db.execute_batch("PRAGMA user_version=1").unwrap();
        drop(db);
        drop(Store::open(&path).unwrap());
        for name in [
            "library.db",
            "library.db.lock",
            "library.db.before-1",
            "library.payloads",
        ] {
            assert_eq!(
                std::fs::metadata(tmp.path().join(name))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o077,
                0,
                "{name}"
            );
        }
    }
}

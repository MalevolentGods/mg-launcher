use catalog::build::{Build, Part};
use manager::{
    store::Store,
    transfer::{self, Partial},
};

#[test]
fn checkpoint_reopens_at_verified_part_and_discards_only_bad_suffix() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("db");
    let db = Store::open(&path).unwrap();
    db.conn().execute("INSERT INTO operations(id,request,quote,product,action,origin,selection,policy_revision,sequence,position,phase) VALUES('op','req','q','score','install','manual','[]',0,1,1,'paused')",[]).unwrap();
    // Small parts exercise the recorder directly. The desktop test uses real GiB parts.
    let b = Build {
        archive_sha256: catalog::sha(b"abcxyz"),
        archive_bytes: 6,
        parts: [b"abc", b"xyz"]
            .iter()
            .enumerate()
            .map(|(i, d)| Part {
                index: i as u32,
                asset_name: i.to_string(),
                bytes: 3,
                sha256: catalog::sha(*d),
            })
            .collect(),
        entry: None,
        class_ids: None,
        rescan_notes: None,
        inventory_sha256: catalog::sha(b""),
        file_count: 1,
        unpacked_bytes: 1,
        root_name: "Docs".into(),
        target: platform::preflight::NATIVE,
        min_os: "14".into(),
    };
    db.conn()
        .execute(
            "INSERT INTO transfers(operation,digest,expected) VALUES('op',?,6)",
            [&b.archive_sha256],
        )
        .unwrap();
    let mut p = Partial::open(&db, "op", &b).unwrap();
    p.append(&db, b"abc", None).unwrap();
    // Refuse the checkpoint after a successful physical write. Restart
    // must discard that uncommitted tail and reuse the verified first part.
    db.conn().execute_batch("PRAGMA query_only=ON").unwrap();
    assert!(p.append(&db, b"xy", Some("\"second\"")).is_err());
    drop((p, db));
    let db = Store::open(&path).unwrap();
    let mut p = Partial::open(&db, "op", &b).unwrap();
    assert_eq!(p.received, 3);
    assert_eq!(p.archive.file.metadata().unwrap().len(), 3);
    p.append(&db, b"xy", Some("\"second\"")).unwrap();
    let file = p.archive.file.try_clone().unwrap();
    drop((p, db));
    let db = Store::open(&path).unwrap();
    let p = Partial::open(&db, "op", &b).unwrap();
    assert_eq!(p.received, 5);
    assert_eq!(p.validator.as_deref(), Some("\"second\""));
    drop(p);
    // Same-size corruption and a missing tail both restart part two.
    use std::io::{Seek, SeekFrom, Write};
    let mut file = file;
    file.seek(SeekFrom::Start(3)).unwrap();
    file.write_all(b"?!").unwrap();
    let mut p = Partial::open(&db, "op", &b).unwrap();
    assert_eq!(p.received, 3);
    p.append(&db, b"xy", Some("W/\"weak\"")).unwrap();
    drop(p);
    let mut p = Partial::open(&db, "op", &b).unwrap();
    assert_eq!(p.received, 3);
    p.append(&db, b"xy", Some("\"second\"")).unwrap();
    drop(p);
    file.set_len(4).unwrap();
    let mut p = Partial::open(&db, "op", &b).unwrap();
    assert_eq!(p.received, 3);
    assert!(p.append(&db, b"bad", None).is_err());
    assert_eq!(p.received, 3);
    p.append(&db, b"xyz", None).unwrap();
    assert_eq!(p.received, 6);
    let token = p.archive.token;
    drop((p, file));
    assert!(transfer::reopen(&db, token).is_ok());
    db.conn().execute("DELETE FROM transfers", []).unwrap();
    transfer::collect(&db).unwrap();
    assert!(transfer::reopen(&db, token).is_err());
}

#[test]
fn disconnected_cache_and_interrupted_cleanup_preserve_neighbors() {
    use std::fs;
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("library.db");
    let db = Store::open(&path).unwrap();
    let cache = path.with_extension("payloads");
    let away = tmp.path().join("detached");
    let token = transfer::create(&db).unwrap().token;
    let leaf = format!("{token}.part");
    fs::rename(&cache, &away).unwrap();
    assert!(transfer::create(&db).is_err());
    assert!(transfer::collect(&db).is_err());
    fs::create_dir(&cache).unwrap();
    fs::write(cache.join(&leaf), b"not ours").unwrap();
    assert!(transfer::collect(&db).is_err());
    assert_eq!(fs::read(cache.join(&leaf)).unwrap(), b"not ours");
    fs::rename(&cache, tmp.path().join("replacement")).unwrap();
    fs::rename(away, &cache).unwrap();
    let neighbor = cache.join(format!("{}.part", uuid::Uuid::new_v4()));
    fs::write(&neighbor, b"keep").unwrap();
    // Interrupt the metadata deletion after the file has been unlinked.
    db.conn()
        .execute_batch(
            "CREATE TEMP TRIGGER interrupt BEFORE DELETE ON payloads
        BEGIN SELECT RAISE(ABORT,'interrupted'); END;",
        )
        .unwrap();
    assert!(transfer::collect(&db).is_err());
    assert!(!cache.join(&leaf).exists());
    assert!(
        db.conn()
            .prepare("SELECT 1 FROM payloads WHERE token=?")
            .unwrap()
            .exists([token.to_string()])
            .unwrap()
    );
    drop(db);
    let db = Store::open(&path).unwrap();
    for _ in 0..2 {
        transfer::collect(&db).unwrap();
        assert!(
            !db.conn()
                .prepare("SELECT 1 FROM payloads")
                .unwrap()
                .exists([])
                .unwrap()
        );
        assert_eq!(fs::read(&neighbor).unwrap(), b"keep");
    }
}

#[cfg(unix)]
#[test]
fn read_only_payload_directory_leaves_no_registration() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("library.db");
    let db = Store::open(&path).unwrap();
    let cache = path.with_extension("payloads");
    let original = fs::metadata(&cache).unwrap().permissions();
    fs::set_permissions(&cache, fs::Permissions::from_mode(0o500)).unwrap();
    let result = transfer::create(&db);
    fs::set_permissions(&cache, original).unwrap();
    assert!(result.is_err());
    assert!(
        !db.conn()
            .prepare("SELECT 1 FROM payloads")
            .unwrap()
            .exists([])
            .unwrap()
    );
    drop(transfer::create(&db).unwrap());
    transfer::collect(&db).unwrap();
}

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

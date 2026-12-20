use catalog::{
    Target,
    build::{Build, Part},
};
use manager::{install, resolve, store::Store};
use platform::roots::Root;
use std::{fs, io::Write};
#[test]
fn lying_provider_cannot_open_archive() {
    let mut f = tempfile::tempfile().unwrap();
    let part = Part {
        index: 0,
        asset_name: "game.zip".into(),
        bytes: 3,
        sha256: catalog::sha(b"abc"),
    };
    let mut payload = b"bad".as_slice();
    assert!(install::write_part(&mut payload, &mut f, &part).is_err());
    f.set_len(0).unwrap();
    std::io::Seek::rewind(&mut f).unwrap();
    f.write_all(b"abc").unwrap();
    let b = Build {
        target: Target::Mac,
        min_os: "14.0".into(),
        root_name: "Score.app".into(),
        archive_bytes: 3,
        archive_sha256: "0".repeat(64),
        inventory_sha256: "0".repeat(64),
        unpacked_bytes: 3,
        file_count: 1,
        parts: vec![part],
        entry: Some("Contents/MacOS/Score".into()),
        class_ids: None,
        rescan_notes: None,
    };
    assert!(install::verify(&mut f, &b).is_err());
    assert!(resolve::compatible(&b, Target::Windows, [11, 0, 0]).is_err());
}
#[test]
fn portable_locations_and_permissions() {
    let temp = tempfile::tempdir().unwrap();
    let mut db = Store::open(&temp.path().join("db")).unwrap();
    let root = Root::portable(temp.path()).unwrap();
    db.remember_portable(&root, "tester").unwrap();
    db.set_default_root(root.id(), "tester").unwrap();
    let dest = temp.path().join("override");
    fs::create_dir(&dest).unwrap();
    let other = Root::portable(&dest).unwrap();
    db.remember_portable(&other, "tester").unwrap();
    assert_eq!(db.location(None, "tester").unwrap().id(), root.id());
    assert_eq!(
        db.location(Some(other.id()), "tester").unwrap().id(),
        other.id()
    );
    assert!(db.location(Some(other.id()), "stranger").is_err());
    fs::rename(dest, temp.path().join("unavailable")).unwrap();
    assert!(db.location(Some(other.id()), "tester").is_err());
}

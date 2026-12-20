use manager::{library::Feed, store::Store};
use serde_json::Value;
#[test]
fn cache_refresh_and_replay_floor() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("local.db");
    let mut db = Store::open(&file).unwrap();
    let data = std::process::Command::new("node")
        .arg("../../../tests/fixtures/catalog.ts")
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&data.stdout).unwrap();
    let feed = Feed {
        key_id: "catalog",
        key: v["catalogKey"].as_str().unwrap(),
    };
    let raw = |s: &str| serde_json::to_vec(&v[s]).unwrap();
    assert!(feed.cached(&db).unwrap().is_none());
    assert!(feed.repeat(&mut db, 1).is_err());
    feed.promote(&mut db, &raw("valid"), &[], Some("a"), 2)
        .unwrap();
    drop(db);
    let mut db = Store::open(&file).unwrap();
    assert_eq!(feed.repeat(&mut db, 3).unwrap().releases.len(), 9);
    assert!(
        feed.promote(&mut db, &raw("replacement"), &[], None, 4)
            .is_err()
    );
    assert!(
        feed.promote(&mut db, &raw("withdrawnPaged"), &[], None, 5)
            .is_err()
    );
    assert!(
        feed.promote(&mut db, &raw("withdrawnPaged"), &[b"bad"], None, 6)
            .is_err()
    );
    assert!(feed.promote(&mut db, &raw("valid"), &[], None, 7).is_err());
    let old = feed.cached(&db).unwrap().unwrap();
    assert!(old.root.denied.blocks(
        "fixture-score",
        "3.0.0".parse().unwrap(),
        catalog::Target::Mac
    ));
    assert_eq!(
        db.conn()
            .query_row("SELECT last_success FROM library", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        3
    );
    feed.promote(
        &mut db,
        &raw("withdrawnPaged"),
        &[v["page"].as_str().unwrap().as_bytes()],
        None,
        8,
    )
    .unwrap();
    let removed = feed
        .promote(&mut db, &raw("removed"), &[], None, 9)
        .unwrap();
    assert_eq!(removed.releases.len(), 0);
}

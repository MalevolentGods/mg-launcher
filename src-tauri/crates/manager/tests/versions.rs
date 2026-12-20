use catalog::Version;
use manager::{
    backup::Generation, library::Feed, policy, preferences::Change, restore, schedule, store::Store,
};
use uuid::Uuid;

const ID: &str = "fixture-gain";
const V1: Version = Version([1, 0, 0]);
const V2: Version = Version([2, 0, 0]);
const V3: Version = Version([3, 0, 0]);

fn inputs() -> serde_json::Value {
    let out = std::process::Command::new("node")
        .arg("../../../tests/fixtures/versions.ts")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn persisted_policy() {
    use policy::Decision::*;
    let v = inputs();
    let feed = Feed {
        key_id: "catalog",
        key: v["catalogKey"].as_str().unwrap(),
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db");
    let mut db = Store::open(&path).unwrap();
    assert!(schedule::allowed(&db, 100, false).unwrap());
    feed.promote(
        &mut db,
        &serde_json::to_vec(&v["available"]).unwrap(),
        &[],
        Some("first"),
        100,
    )
    .unwrap();
    let pref = db.change(ID, 0, Change::Automatic(true)).unwrap();
    assert!(db.change(ID, 0, Change::Automatic(false)).is_err());
    drop(db);
    let mut db = Store::open(&path).unwrap();
    assert!(!schedule::allowed(&db, 86499, false).unwrap());
    assert!(schedule::allowed(&db, 86499, true).unwrap());
    assert!(schedule::allowed(&db, 86500, false).unwrap());
    feed.repeat(&mut db, 86500).unwrap();
    assert!(!schedule::allowed(&db, 86501, false).unwrap());
    let saved = db.preference(ID).unwrap();
    assert_eq!(saved.revision, pref.revision);
    assert_eq!(
        policy::decide(&saved, V1, V2, true, false, false),
        Automatic
    );
    for (destination, elevation) in [(true, false), (false, true), (true, true)] {
        assert_eq!(
            policy::decide(&saved, V1, V2, true, destination, elevation),
            Approve
        );
    }
    assert_eq!(policy::decide(&saved, V1, V2, false, false, false), Manual);
    let disabled = db
        .change(ID, saved.revision, Change::Automatic(false))
        .unwrap();
    assert_eq!(
        policy::decide(&disabled, V1, V2, true, false, false),
        Manual
    );
}

#[test]
fn rollback_eligibility() {
    let v = inputs();
    let feed = Feed {
        key_id: "catalog",
        key: v["catalogKey"].as_str().unwrap(),
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db");
    let mut db = Store::open(&path).unwrap();
    let root = Uuid::new_v4();
    let generation = |version| Generation {
        id: Uuid::new_v4(),
        root,
        version,
        selected: vec!["vst3".into(), "presets".into()],
    };
    let active = generation(V3);
    let backup = generation(V2);
    let s = feed
        .promote(
            &mut db,
            &serde_json::to_vec(&v["available"]).unwrap(),
            &[],
            None,
            100,
        )
        .unwrap();
    let os = [27, 0, 0];
    assert_eq!(
        policy::highest(&s, ID, Some(&["vst3".into()]), os)
            .unwrap()
            .version,
        V3
    );
    let selected = Some(active.selected.as_slice());
    let best = policy::highest(&s, ID, selected, os).unwrap();
    assert_eq!(best.version, V2);
    let online = Some(best.listing.release_id);
    assert!(restore::target(&s, ID, &active, None, online, false).is_err());
    assert_eq!(
        restore::target(&s, ID, &active, None, online, true)
            .unwrap()
            .version,
        V2
    );
    assert_eq!(
        restore::target(&s, ID, &active, Some(&backup), None, false)
            .unwrap()
            .version,
        V2
    );
    for key in ["recalled", "repeated"] {
        feed.promote(
            &mut db,
            &serde_json::to_vec(&v[key]).unwrap(),
            &[],
            None,
            200,
        )
        .unwrap();
        drop(db);
        db = Store::open(&path).unwrap();
        let s = feed.cached(&db).unwrap().unwrap();
        assert_eq!(policy::highest(&s, ID, selected, os).unwrap().version, V1);
        assert!(restore::target(&s, ID, &active, None, online, true).is_err());
        assert!(restore::target(&s, ID, &active, Some(&backup), None, false).is_err());
    }
}

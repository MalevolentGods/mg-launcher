use manager::{
    library::{self, Feed},
    store::Store,
};
#[test]
#[ignore = "run through tests/integration/profile.ts"]
fn offline_cache() {
    let raw = std::fs::read(std::env::var_os("MG_SCALE").unwrap()).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("db");
    let feed = Feed {
        key_id: "catalog",
        key: "SizEqR4/yrtyZGTGHvJoKQW5EsLFD42CKCBGVplP0r8=",
    };
    let mut db = Store::open(&path).unwrap();
    feed.promote(&mut db, &raw, &[], None, 1).unwrap();
    drop(db);
    let mut runs = vec![];
    for _ in 0..20 {
        let start = std::time::Instant::now();
        let db = Store::open(&path).unwrap();
        let cache = feed.cached(&db).unwrap().unwrap();
        assert_eq!(cache.releases.len(), 1000);
        let cards = library::items(&db, Some(&cache), [27, 0, 0]).unwrap();
        assert_eq!(cards.len(), 100);
        let _ = std::hint::black_box(serde_json::to_vec(&cards).unwrap());
        runs.push(start.elapsed().as_millis());
    }
    runs.sort();
    println!(
        "Offline warm store + cache + card serialization ms {runs:?}, p95 {}",
        runs[18]
    );
}

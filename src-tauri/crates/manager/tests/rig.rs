mod support;
use support::*;
#[test]
fn controlled_failures() {
    let mut r = Rig::new();
    let empty = r.snapshot();
    std::fs::write(r.path().join("file"), "a").unwrap();
    assert_ne!(empty, r.snapshot());
    assert!(r.available(1));
    r.free = 0;
    assert!(!r.available(1));
    r.locked = true;
    assert!(!r.available(0));
    r.stop = Some(Boundary::Intent(1));
    r.checkpoint(Boundary::Intent(0));
    assert!(std::panic::catch_unwind(|| r.checkpoint(Boundary::Intent(1))).is_err());
}

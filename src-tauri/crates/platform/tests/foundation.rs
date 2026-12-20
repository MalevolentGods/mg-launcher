use platform::{preflight::Space, trust::architecture};
#[test]
fn peak_is_per_volume_and_checked() {
    let mut s = Space::default();
    s.add(1, [10, 20, 30, 40, 50]).unwrap();
    s.add(2, [100, 0, 0, 0, 0]).unwrap();
    s.add(1, [10, 0, 0, 0, 0]).unwrap();
    assert_eq!(s.required(1), 160);
    assert!(s.add(2, [u64::MAX, 0, 0, 0, 0]).is_err());
    assert!(!s.fits(1, 159));
    assert!(!architecture(b"not an executable"));
}
#[test]
fn native_version_meets_baseline() {
    let v = platform::preflight::os_version();
    assert!(v[0] >= if cfg!(windows) { 11 } else { 14 });
}

use catalog::{Registration, VerifiedRoot, Version, build, component};
use serde_json::Value;
use std::process::Command;
use std::sync::LazyLock;
static V: LazyLock<Value> = LazyLock::new(|| {
    let out = Command::new("node")
        .arg("../../../tests/fixtures/catalog.ts")
        .output()
        .unwrap();
    assert!(out.status.success());
    serde_json::from_slice(&out.stdout).unwrap()
});
fn verify(value: &Value) -> catalog::Result<VerifiedRoot> {
    VerifiedRoot::verify(
        &serde_json::to_vec(value).unwrap(),
        "catalog",
        V["catalogKey"].as_str().unwrap(),
    )
}
#[test]
fn authenticates_before_decode() {
    for bad in V["invalid"].as_array().unwrap() {
        assert!(verify(bad).and_then(|r| r.complete(&[], None)).is_err())
    }
    let inline = verify(&V["valid"]).unwrap().complete(&[], None).unwrap();
    assert_eq!(inline.releases.len(), 9);
    assert!(verify(&V["paged"]).unwrap().complete(&[], None).is_err());
    let page = V["page"].as_str().unwrap().as_bytes();
    let snapshot = verify(&V["paged"])
        .unwrap()
        .complete(&[page], Some(&inline))
        .unwrap();
    assert_eq!(snapshot.releases.len(), 9);
    let mut corrupt = page.to_vec();
    corrupt[10] ^= 1;
    assert!(
        verify(&V["paged"])
            .unwrap()
            .complete(&[&corrupt], None)
            .is_err()
    );
    assert!(
        verify(&V["paged"])
            .unwrap()
            .complete(&[page, page], None)
            .is_err()
    );
}
#[test]
fn rejects_invalid_identities_and_paths() {
    for bad in ["", "-user", "With Space", "a-", "a.b", "../x"] {
        assert!(!catalog::valid_id(bad))
    }
    for bad in ["v1.0.0", "0.1", "01.2.3", "1.2.-3", "1.0.0-beta", "0.0.1+"] {
        assert!(bad.parse::<Version>().is_err())
    }
    assert!("10.0.0".parse::<Version>().unwrap() > "2.9.9".parse().unwrap());
    for bad in [
        "CON", "com1.txt", "..", "dir/name", "a:b", "NUL.txt", "a.", "x\\y", "LPT1", "file?",
    ] {
        assert!(!build::safe_name(bad))
    }
    let r = verify(&V["valid"]).unwrap();
    let p = &r.data.products[0];
    let reg = Registration::from_product(p).unwrap();
    assert!(reg.matches(p));
    assert!(!reg.matches(&r.data.products[1]));
}
#[test]
fn validates_dependencies_totals_and_retained_identities() {
    let mut previous = verify(&V["valid"]).unwrap().complete(&[], None).unwrap();
    let d = &mut previous.releases[0].descriptor;
    let mut c = d.components.clone();
    c[0].requires.push("absent".into());
    assert!(component::validate(&c).is_err());
    c[0].requires = vec![c[0].id.clone()];
    assert!(component::validate(&c).is_err());
    let mut b = d.components[0].builds[0].clone();
    b.parts[0].bytes += 1;
    assert!(b.validate(d.components[0].role).is_err());
    assert!(
        verify(&V["replacement"])
            .unwrap()
            .complete(&[], None)
            .is_ok()
    );
    assert!(
        verify(&V["replacement"])
            .unwrap()
            .complete(&[], Some(&previous))
            .is_err()
    );
}
#[test]
fn withdrawal_has_priority_after_a_refresh() {
    use catalog::withdrawal::{Index, Withdrawal};
    let w = Withdrawal {
        product_id: "fixture-score".into(),
        version: "1.0.0".into(),
        reason: "recalled".into(),
        sequence: 3,
        target: Some(catalog::Target::Mac),
    };
    let first = Index::new(&[w], 3).unwrap();
    let mut second = Index::default();
    second.retain(&first);
    let v = "1.0.0".parse().unwrap();
    assert!(second.blocks("fixture-score", v, catalog::Target::Mac));
    assert!(!second.blocks("fixture-score", v, catalog::Target::Windows));
}

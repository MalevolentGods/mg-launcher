use catalog::{Target, VerifiedRoot, hosts, release::HostResult};
use manager::resolve::resolve;
#[test]
fn exact_build_evidence_and_component_selection() {
    let out = std::process::Command::new("node")
        .arg("../../../tests/fixtures/catalog.ts")
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let s = VerifiedRoot::verify(
        &serde_json::to_vec(&v["valid"]).unwrap(),
        "catalog",
        v["catalogKey"].as_str().unwrap(),
    )
    .unwrap()
    .complete(&[], None)
    .unwrap();
    let release = s
        .releases
        .iter()
        .find(|r| r.descriptor.product_id == "fixture-gain")
        .unwrap();
    let ids = |selection: Option<&[String]>| {
        resolve(release, selection, Target::Mac, [14, 0, 0])
            .unwrap()
            .iter()
            .map(|(c, _)| c.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(None), ["vst3", "presets"]);
    assert_eq!(ids(Some(&[])), ["vst3"]);
    assert_eq!(
        ids(Some(&["presets".into(), "docs".into()])),
        ["vst3", "presets", "docs"]
    );
    assert_eq!(ids(Some(&["presets".into()])), ["vst3", "presets"]);
    assert!(resolve(release, Some(&["missing".into()]), Target::Mac, [14, 0, 0]).is_err());
    let mut components = release.descriptor.components.clone();
    let mut sibling = components[0].clone();
    sibling.id = "sibling".into();
    sibling.builds[0].archive_sha256 = "a".repeat(64);
    components.push(sibling);
    let mut h = HostResult {
        component_id: "vst3".into(),
        target: Target::Mac,
        archive_sha256: components[0].builds[0].archive_sha256.clone(),
        os_version: "14.0".into(),
        host_name: "Test".into(),
        host_version: "1".into(),
        scope: "smoke".into(),
        outcome: "pass".into(),
        evidence: "test/report".into(),
    };
    assert!(hosts::validate(&components, &h).is_ok());
    assert!(!hosts::qualified(
        &components,
        &h,
        "vst3",
        Target::Mac,
        "full"
    ));
    assert!(!hosts::qualified(
        &components,
        &h,
        "sibling",
        Target::Mac,
        "smoke"
    ));
    h.component_id = "sibling".into();
    assert!(hosts::validate(&components, &h).is_err());
    h.component_id = "vst3".into();
    h.archive_sha256 = "0".repeat(64);
    assert!(hosts::validate(&components, &h).is_err());
}

use crate::{preferences::Preference, resolve};
use catalog::{Release, Snapshot, Version};
use platform::preflight::NATIVE;
pub fn highest<'a>(
    s: &'a Snapshot,
    product: &str,
    selected: Option<&[String]>,
    os: [u32; 3],
) -> Option<&'a Release> {
    s.releases.iter().find(|r| {
        r.descriptor.product_id == product
            && !s.root.denied.blocks(product, r.version, NATIVE)
            && resolve::resolve(r, selected, NATIVE, os).is_ok()
    })
}
#[derive(Debug, PartialEq)]
pub enum Decision {
    Manual,
    Approve,
    Automatic,
}
pub fn decide(
    p: &Preference,
    current: Version,
    target: Version,
    fresh: bool,
    destination_change: bool,
    elevation: bool,
) -> Decision {
    if !fresh
        || !p.automatic
        || p.pin.is_some()
        || target <= current
        || p.declined.as_deref() == Some(&target.to_string())
    {
        Decision::Manual
    } else if destination_change || elevation {
        Decision::Approve
    } else {
        Decision::Automatic
    }
}
#[test]
fn authorization() {
    use Decision::*;
    let mut p = Preference::default();
    let a = Version([1, 0, 0]);
    let b = Version([2, 0, 0]);
    assert_eq!(decide(&p, a, b, true, false, false), Manual);
    p.automatic = true;
    assert_eq!(decide(&p, a, b, true, false, false), Automatic);
    for (d, e) in [(true, false), (false, true)] {
        assert_eq!(decide(&p, a, b, true, d, e), Approve)
    }
    assert_eq!(decide(&p, a, b, false, false, false), Manual);
    p.declined = Some(b.to_string());
    assert_eq!(decide(&p, a, b, true, false, false), Manual);
    p.declined = None;
    p.pin = Some(a.to_string());
    assert_eq!(decide(&p, a, b, true, false, false), Manual);
}

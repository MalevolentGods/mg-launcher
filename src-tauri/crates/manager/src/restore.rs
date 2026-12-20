use crate::{backup::Generation, store::*};
use catalog::{Release, Snapshot};
use platform::preflight::NATIVE;
/// No release ID means an explicit local restore. It may move forward.
pub fn target<'a>(
    s: &'a Snapshot,
    id: &str,
    active: &Generation,
    backup: Option<&Generation>,
    release: Option<u64>,
    online: bool,
) -> Result<&'a Release> {
    s.releases
        .iter()
        .find(|r| {
            r.descriptor.product_id == id
                && !s.root.denied.blocks(id, r.version, NATIVE)
                && match release {
                    Some(rid) => {
                        online && r.listing.release_id == rid && r.version < active.version
                    }
                    None => backup.is_some_and(|b| b.version == r.version && b.root == active.root),
                }
        })
        .ok_or(Error::Conflict)
}

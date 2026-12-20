use super::*;
use crate::{component::Component, envelope::Envelope};

#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord, Hash)]
pub struct Version(pub [u64; 3]);
impl std::str::FromStr for Version {
    type Err = Invalid;
    fn from_str(s: &str) -> Result<Self> {
        let mut parts = s.split('.');
        let mut v = [0; 3];
        for n in &mut v {
            let part = parts.next().ok_or(Invalid)?;
            *n = part.parse().map_err(|_| Invalid)?;
            check(part == n.to_string())?;
        }
        check(parts.next().is_none())?;
        Ok(Self(v))
    }
}
impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let [a, b, c] = self.0;
        write!(f, "{a}.{b}.{c}")
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HostResult {
    pub component_id: String,
    pub target: Target,
    pub archive_sha256: String,
    pub os_version: String,
    pub host_name: String,
    pub host_version: String,
    pub scope: String,
    pub outcome: String,
    pub evidence: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Listing {
    pub release_id: u64,
    pub published_at: String,
    pub descriptor: Envelope,
    pub host_results: Vec<HostResult>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Descriptor {
    pub product_id: String,
    pub version: String,
    pub notes: String,
    pub components: Vec<Component>,
}
#[derive(Clone, Debug)]
pub struct Release {
    pub version: Version,
    pub descriptor: Descriptor,
    pub listing: Listing,
    pub digest: String,
}
impl Listing {
    pub fn verify(&self, r: &Registration) -> Result<Release> {
        check(self.release_id > 0 && count(self.release_id) && utc(&self.published_at))?;
        let d = &self.descriptor;
        let bytes = d.authenticate("mg.release.v1", &r.signer(&d.key_id)?, envelope::DESCRIPTOR)?;
        let descriptor: Descriptor = parse(&bytes)?;
        check(descriptor.product_id == r.id)?;
        component::validate(&descriptor.components)?;
        for b in descriptor.components.iter().flat_map(|c| &c.builds) {
            check(match b.target {
                Target::Mac => !r.publishers.mac.is_empty(),
                Target::Windows => !r.publishers.windows.is_empty(),
            })?
        }
        for h in &self.host_results {
            crate::hosts::validate(&descriptor.components, h)?;
        }
        Ok(Release {
            version: descriptor.version.parse()?,
            descriptor,
            listing: self.clone(),
            digest: sha(&bytes),
        })
    }
}

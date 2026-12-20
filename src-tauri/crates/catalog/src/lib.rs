use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
pub mod build;
pub mod component;
pub mod envelope;
pub mod product;
pub mod registration;
pub mod release;
pub mod withdrawal;
pub use build::Target;
pub use product::Product;
pub use registration::Registration;
pub use release::{Listing, Release, Version};

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("Invalid catalog data or signature")]
pub struct Invalid;
pub type Result<T> = std::result::Result<T, Invalid>;
fn check(ok: bool) -> Result<()> {
    ok.then_some(()).ok_or(Invalid)
}
pub fn sha(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
pub fn valid_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && !s.starts_with('-')
        && !s.ends_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
fn count(n: u64) -> bool {
    n < 1 << 53
}
fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
fn utc(s: &str) -> bool {
    s.ends_with('Z')
        && time::OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339).is_ok()
}
fn parse<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    serde_json::from_slice(bytes).map_err(|_| Invalid)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryRef {
    pub product_id: String,
    pub bytes: u64,
    pub sha256: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct History {
    product_id: String,
    releases: Vec<Listing>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Root {
    pub sequence: u64,
    pub issued_at: String,
    pub products: Vec<Product>,
    pub withdrawals: Vec<withdrawal::Withdrawal>,
    #[serde(default)]
    pub history_pages: Vec<HistoryRef>,
}
#[derive(Debug)]
pub struct VerifiedRoot {
    pub data: Root,
    pub digest: String,
    pub key_id: String,
    pub signed: Vec<u8>,
    pub denied: withdrawal::Index,
}
#[derive(Debug)]
pub struct Snapshot {
    pub root: VerifiedRoot,
    pub releases: Vec<Release>,
    identities: Identities,
}
#[derive(Debug, Default, Clone)]
struct Identities {
    versions: HashMap<(String, Version), (u64, String)>,
    releases: HashMap<u64, (String, Version)>,
    roles: HashMap<(String, String), component::Role>,
}
impl VerifiedRoot {
    pub fn verify(bytes: &[u8], key_id: &str, key: &str) -> Result<Self> {
        check(bytes.len() <= envelope::ROOT.div_ceil(3) * 4 + 4096)?;
        let env: envelope::Envelope = parse(bytes)?;
        check(env.key_id == key_id && valid_id(key_id))?;
        let payload =
            env.authenticate("mg.catalog.v1", &envelope::public_key(key)?, envelope::ROOT)?;
        let data: Root = parse(&payload)?;
        check(
            data.sequence > 0
                && count(data.sequence)
                && utc(&data.issued_at)
                && data.history_pages.len() <= 1024,
        )?;
        let denied = withdrawal::Index::new(&data.withdrawals, data.sequence)?;
        let (mut ids, mut repos, mut names, mut pages) = (
            HashSet::new(),
            HashSet::new(),
            HashSet::new(),
            HashSet::new(),
        );
        for p in &data.products {
            let r = p.validate()?;
            check(
                !r.keys.iter().any(|k| k.public_key == key)
                    && ids.insert(&p.id)
                    && repos.insert(p.repository_id)
                    && names.insert((p.owner.to_lowercase(), p.repo.to_lowercase())),
            )?;
        }
        for page in &data.history_pages {
            check(
                ids.contains(&page.product_id)
                    && page.bytes > 0
                    && page.bytes <= envelope::PAGE as u64
                    && digest(&page.sha256)
                    && pages.insert(&page.sha256),
            )?;
        }
        Ok(Self {
            digest: sha(&payload),
            data,
            key_id: key_id.into(),
            signed: bytes.to_vec(),
            denied,
        })
    }
    pub fn complete(mut self, pages: &[&[u8]], prior: Option<&Snapshot>) -> Result<Snapshot> {
        check(pages.len() == self.data.history_pages.len())?;
        let mut identities = prior.map(|s| s.identities.clone()).unwrap_or_default();
        if let Some(s) = prior {
            self.denied.retain(&s.root.denied)
        }
        let mut releases = Vec::new();
        let mut seen = HashSet::new();
        let mut assets = HashSet::new();
        let mut append = |r: &Registration, listing: &Listing| -> Result<Version> {
            let release = listing.verify(r)?;
            let key = (r.id.clone(), release.version);
            let value = (listing.release_id, release.digest.clone());
            check(seen.insert(key.clone()) && assets.insert(listing.release_id))?;
            check(
                identities
                    .versions
                    .entry(key.clone())
                    .or_insert(value.clone())
                    == &value,
            )?;
            check(
                identities
                    .releases
                    .entry(listing.release_id)
                    .or_insert(key.clone())
                    == &key,
            )?;
            for c in &release.descriptor.components {
                check(
                    *identities
                        .roles
                        .entry((r.id.clone(), c.id.clone()))
                        .or_insert(c.role)
                        == c.role,
                )?;
            }
            let version = release.version;
            releases.push(release);
            Ok(version)
        };
        let mut last = HashMap::new();
        for p in &self.data.products {
            let r = Registration::from_product(p)?;
            for item in &p.releases {
                let v = append(&r, item)?;
                last.entry(&p.id)
                    .and_modify(|old: &mut Version| *old = (*old).min(v))
                    .or_insert(v);
            }
        }
        for (reference, bytes) in self.data.history_pages.iter().zip(pages) {
            check(reference.bytes == bytes.len() as u64 && sha(bytes) == reference.sha256)?;
            let page: History = parse(bytes)?;
            check(page.product_id == reference.product_id && !page.releases.is_empty())?;
            let p = self
                .data
                .products
                .iter()
                .find(|p| p.id == page.product_id)
                .ok_or(Invalid)?;
            check(p.releases.len() == 1)?;
            let r = Registration::from_product(p)?;
            let latest = last.get_mut(&p.id).ok_or(Invalid)?;
            for listing in &page.releases {
                let next = append(&r, listing)?;
                check(next < *latest)?;
                *latest = next;
            }
        }
        releases.sort_by_key(|r| std::cmp::Reverse(r.version));
        Ok(Snapshot {
            root: self,
            releases,
            identities,
        })
    }
}
pub mod hosts;

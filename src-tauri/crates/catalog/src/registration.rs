use super::*;
use crate::envelope::public_key;
use ed25519_dalek::VerifyingKey;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Key {
    pub id: String,
    pub public_key: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Publishers {
    #[serde(rename = "darwin-aarch64", default)]
    pub mac: Vec<String>,
    #[serde(rename = "windows-x86_64", default)]
    pub windows: Vec<String>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Registration {
    pub id: String,
    pub repository_id: u64,
    pub owner: String,
    pub repo: String,
    pub keys: Vec<Key>,
    pub publishers: Publishers,
}
impl Registration {
    pub fn from_product(p: &Product) -> Result<Self> {
        check(valid_id(&p.id) && count(p.repository_id) && p.repository_id != 0)?;
        check(
            valid_id(&p.owner.to_ascii_lowercase())
                && p.owner.len() <= 39
                && p.repo.len() <= 100
                && build::safe_name(&p.repo)
                && p.repo
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)),
        )?;
        let mut ids = HashSet::new();
        check(!p.keys.is_empty())?;
        for k in &p.keys {
            check(valid_id(&k.id) && ids.insert(&k.id))?;
            public_key(&k.public_key)?;
        }
        let publishers = &p.platform_publishers;
        check(!publishers.mac.is_empty() || !publishers.windows.is_empty())?;
        for team in &publishers.mac {
            check(
                team.len() == 10
                    && team
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()),
            )?;
        }
        for cert in &publishers.windows {
            check(digest(cert))?;
        }
        Ok(Self {
            id: p.id.clone(),
            repository_id: p.repository_id,
            owner: p.owner.clone(),
            repo: p.repo.clone(),
            keys: p.keys.clone(),
            publishers: publishers.clone(),
        })
    }
    pub fn matches(&self, p: &Product) -> bool {
        Self::from_product(p).as_ref() == Ok(self)
    }
    pub fn signer(&self, id: &str) -> Result<VerifyingKey> {
        public_key(
            &self
                .keys
                .iter()
                .find(|k| k.id == id)
                .ok_or(Invalid)?
                .public_key,
        )
    }
}

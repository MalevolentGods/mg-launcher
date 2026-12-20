use super::*;
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Withdrawal {
    pub product_id: String,
    pub version: String,
    pub reason: String,
    pub sequence: u64,
    pub target: Option<Target>,
}
#[derive(Debug, Clone, Default)]
pub struct Index(HashSet<(String, Version, Option<Target>)>);
impl Index {
    pub fn new(rows: &[Withdrawal], sequence: u64) -> Result<Self> {
        let mut set = Self::default();
        for w in rows {
            check(
                valid_id(&w.product_id)
                    && !w.reason.trim().is_empty()
                    && w.sequence > 0
                    && w.sequence <= sequence
                    && set
                        .0
                        .insert((w.product_id.clone(), w.version.parse()?, w.target)),
            )?;
        }
        Ok(set)
    }
    pub fn retain(&mut self, prior: &Self) {
        self.0.extend(prior.0.iter().cloned())
    }
    pub fn blocks(&self, id: &str, version: Version, target: Target) -> bool {
        [None, Some(target)]
            .iter()
            .any(|t| self.0.contains(&(id.into(), version, *t)))
    }
}

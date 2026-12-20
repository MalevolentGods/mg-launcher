use super::*;
use crate::build::Build;
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Portable,
    Vst3,
    Presets,
    Docs,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub required: bool,
    pub default: bool,
    pub requires: Vec<String>,
    pub builds: Vec<Build>,
}
pub fn validate(cs: &[Component]) -> Result<()> {
    check(!cs.is_empty() && cs.len() <= 999)?;
    let mut ids = HashSet::new();
    let mut assets = HashSet::from(["mg-release.json".to_owned()]);
    let mut destinations = HashSet::new();
    let mut class_ids = HashSet::new();
    let mut sums = [0_u64; 3];
    for c in cs {
        check(
            valid_id(&c.id)
                && ids.insert(&c.id)
                && !c.name.trim().is_empty()
                && !c.builds.is_empty()
                && c.requires.iter().collect::<HashSet<_>>().len() == c.requires.len(),
        )?;
        let mut targets = HashSet::new();
        for b in &c.builds {
            b.validate(c.role)?;
            check(
                targets.insert(b.target)
                    && destinations.insert((b.target, b.root_name.to_lowercase())),
            )?;
            for id in b.class_ids.iter().flatten() {
                check(class_ids.insert((b.target, id.to_lowercase())))?;
            }
            for (s, n) in sums
                .iter_mut()
                .zip([b.archive_bytes, b.unpacked_bytes, b.file_count])
            {
                *s = s.checked_add(n).filter(|v| count(*v)).ok_or(Invalid)?;
            }
            for p in &b.parts {
                check(assets.insert(p.asset_name.to_lowercase()) && assets.len() <= 1000)?;
            }
        }
    }
    let mut resolved = HashSet::new();
    while resolved.len() < cs.len() {
        let before = resolved.len();
        for c in cs {
            if c.requires.iter().all(|id| resolved.contains(id)) {
                for id in &c.requires {
                    let dep = cs.iter().find(|d| &d.id == id).ok_or(Invalid)?;
                    check(
                        c.builds
                            .iter()
                            .all(|b| dep.builds.iter().any(|d| d.target == b.target)),
                    )?;
                }
                resolved.insert(&c.id);
            }
        }
        check(resolved.len() > before)?;
    }
    Ok(())
}

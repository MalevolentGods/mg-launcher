use super::*;
use crate::component::Role;
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Hash)]
pub enum Target {
    #[serde(rename = "darwin-aarch64")]
    Mac,
    #[serde(rename = "windows-x86_64")]
    Windows,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Part {
    pub index: u32,
    pub asset_name: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Build {
    pub target: Target,
    #[serde(rename = "minOS")]
    pub min_os: String,
    pub root_name: String,
    pub archive_bytes: u64,
    pub unpacked_bytes: u64,
    pub file_count: u64,
    pub archive_sha256: String,
    pub inventory_sha256: String,
    pub parts: Vec<Part>,
    pub entry: Option<String>,
    pub class_ids: Option<Vec<String>>,
    pub rescan_notes: Option<String>,
}
pub fn safe_name(s: &str) -> bool {
    if s.is_empty()
        || s.len() > 255
        || s.ends_with([' ', '.'])
        || s.chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
    {
        return false;
    }
    let stem = s.split('.').next().unwrap().trim_end().to_ascii_uppercase();
    !matches!(
        stem.as_str(),
        "CON" | "AUX" | "NUL" | "PRN" | "CONIN$" | "CONOUT$"
    ) && !["COM", "LPT"].iter().any(|prefix| {
        stem.strip_prefix(prefix)
            .is_some_and(|n| n.chars().count() == 1 && "123456789¹²³".contains(n))
    })
}
pub fn relative(path: &str) -> bool {
    path.len() <= 4096 && path.split('/').count() <= 64 && path.split('/').all(safe_name)
}
pub const CHUNK: u64 = 1 << 30;
impl Build {
    pub fn validate(&self, role: Role) -> Result<()> {
        check(
            safe_name(&self.root_name)
                && self.min_os.split('.').count() <= 3
                && self
                    .min_os
                    .split('.')
                    .all(|s| s.parse::<u32>().is_ok_and(|n| n.to_string() == s)),
        )?;
        check(
            self.archive_bytes > 0
                && count(self.archive_bytes)
                && count(self.unpacked_bytes)
                && self.file_count > 0
                && count(self.file_count)
                && digest(&self.archive_sha256)
                && digest(&self.inventory_sha256),
        )?;
        check(!self.parts.is_empty() && self.parts.len() < 1000)?;
        let mut total = 0u64;
        for (i, part) in self.parts.iter().enumerate() {
            check(
                part.index as usize == i
                    && safe_name(&part.asset_name)
                    && digest(&part.sha256)
                    && part.bytes > 0
                    && part.bytes <= CHUNK
                    && (part.bytes == CHUNK || i + 1 == self.parts.len()),
            )?;
            total = total.checked_add(part.bytes).ok_or(Invalid)?;
        }
        check(
            total == self.archive_bytes
                && (self.parts.len() > 1 || self.parts[0].sha256 == self.archive_sha256),
        )?;
        check(
            (role == Role::Portable) == self.entry.is_some()
                && (role == Role::Vst3) == self.class_ids.is_some(),
        )?;
        if let Some(entry) = &self.entry {
            check(
                relative(entry)
                    && match self.target {
                        Target::Mac => {
                            self.root_name.ends_with(".app")
                                && entry.starts_with("Contents/MacOS/")
                                && entry.split('/').count() == 3
                        }
                        Target::Windows => entry.to_ascii_lowercase().ends_with(".exe"),
                    },
            )?;
        }
        if let Some(ids) = &self.class_ids {
            let mut seen = HashSet::new();
            check(
                self.root_name.ends_with(".vst3")
                    && !ids.is_empty()
                    && ids.iter().all(|id| {
                        id.len() == 32
                            && id.bytes().all(|b| b.is_ascii_hexdigit())
                            && seen.insert(id.to_ascii_lowercase())
                    }),
            )?;
        }
        Ok(())
    }
}

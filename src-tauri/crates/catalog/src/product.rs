use super::*;
use registration::{Key, Publishers};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Game,
    Application,
    Plugin,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaRole {
    Cover,
    Banner,
    Screenshot,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Media {
    pub role: MediaRole,
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
    pub alt: String,
}
impl Media {
    pub fn validate(&self) -> Result<()> {
        check(
            self.bytes > 0
                && self.bytes <= 8 << 20
                && digest(&self.sha256)
                && self.alt.len() <= 512
                && self.path.len() <= 512
                && self.path.split('/').all(build::safe_name)
                && self
                    .path
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b))
                && matches!(
                    self.path.rsplit('.').next(),
                    Some("jpg" | "png" | "jpeg" | "webp")
                ),
        )
    }
    pub fn raster(&self, bytes: &[u8]) -> Option<image::DynamicImage> {
        self.validate().ok()?;
        if self.bytes != bytes.len() as u64 || sha(bytes) != self.sha256 {
            return None;
        }
        let format = image::guess_format(bytes).ok()?;
        if !matches!(
            format,
            image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP
        ) {
            return None;
        }
        let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), format);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        limits.max_alloc = Some(64 << 20);
        reader.limits(limits);
        reader.decode().ok()
    }
    pub fn label<'a>(&'a self, fallback: &'a str) -> &'a str {
        if self.alt.trim().is_empty() {
            fallback
        } else {
            &self.alt
        }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Product {
    pub id: String,
    pub repository_id: u64,
    pub owner: String,
    pub repo: String,
    pub keys: Vec<Key>,
    pub platform_publishers: Publishers,
    pub name: String,
    pub category: Category,
    pub description: String,
    pub media: Vec<Media>,
    pub releases: Vec<Listing>,
    pub featured_rank: Option<u32>,
}
impl Product {
    pub fn validate(&self) -> Result<Registration> {
        check(
            !self.name.trim().is_empty()
                && self.name.len() <= 256
                && self.description.len() <= 65536
                && self.media.len() <= 32,
        )?;
        for m in &self.media {
            m.validate()?
        }
        Registration::from_product(self)
    }
}

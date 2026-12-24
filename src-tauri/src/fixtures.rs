#[cfg(not(debug_assertions))]
compile_error!("Fixtures cannot be included in a release build");

use std::path::Path;
pub const KEY: &str = "SizEqR4/yrtyZGTGHvJoKQW5EsLFD42CKCBGVplP0r8=";
pub const TITLE: &str = "MG Launcher · Isolated test profile";
pub struct Profile(std::path::PathBuf);
impl Profile {
    pub fn new(identifier: &str) -> std::io::Result<Self> {
        if identifier != "com.malevolentgods.launcher.fixtures" {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        #[cfg(feature = "desktop-test")]
        {
            let id = std::env::var("MG_DESKTOP_TEST_ID")
                .ok()
                .and_then(|s| s.parse::<uuid::Uuid>().ok())
                .ok_or(std::io::ErrorKind::InvalidInput)?;
            let dir = std::env::temp_dir()
                .canonicalize()?
                .join(format!("mg-desktop-{id}"));
            if dir.canonicalize()? != dir {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
            Ok(Self(dir))
        }
        #[cfg(not(feature = "desktop-test"))]
        Ok(Self(session()?))
    }
    pub fn allows(&self, dest: &Path, key: &str) -> bool {
        key == KEY
            && dest
                .canonicalize()
                .is_ok_and(|p| self.0.canonicalize().is_ok_and(|base| p.starts_with(base)))
    }
    pub fn root(&self) -> &Path {
        &self.0
    }
}
#[test]
fn isolated_only() {
    assert!(Profile::new("live").is_err());
    let live: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.preview.conf.json")).unwrap();
    assert!(Profile::new(live["identifier"].as_str().unwrap()).is_err());
    let tmp = tempfile::tempdir().unwrap();
    let p = Profile(tmp.path().to_owned());
    let other = tempfile::tempdir().unwrap();
    let library = other.path().join("developer-v1");
    std::fs::create_dir(&library).unwrap();
    assert!(!p.allows(&library, KEY));
    #[cfg(unix)]
    {
        let link = p.root().join("link");
        std::os::unix::fs::symlink(&library, &link).unwrap();
        assert!(!p.allows(&link, KEY));
    }
    assert!(p.allows(p.root(), KEY));
    assert!(!p.allows(p.root(), "other"));
    assert!(!p.allows(p.root().parent().unwrap(), KEY));
}

/// Keep one disposable profile per development workspace across app restarts.
pub fn session() -> std::io::Result<std::path::PathBuf> {
    use std::fs;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../artifacts/fixtures");
    let manifest = fs::read(dir.join("manifest.json"))?;
    let id_file = dir.join(format!("session-{}", catalog::sha(&manifest)));
    let id = if id_file.try_exists()? {
        fs::read_to_string(&id_file)?
            .parse::<uuid::Uuid>()
            .map_err(|_| std::io::ErrorKind::InvalidData)?
    } else {
        let id = uuid::Uuid::new_v4();
        fs::write(&id_file, id.to_string())?;
        id
    };
    let path = std::env::temp_dir()
        .canonicalize()?
        .join(format!("mg-launcher-{id}"));
    if !path.try_exists()? {
        let builder = &mut fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&path)?;
    }
    if path.symlink_metadata()?.is_symlink() || path.canonicalize()? != path {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    Ok(path)
}

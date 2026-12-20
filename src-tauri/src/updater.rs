//! An inert, fixture-only Tauri-format update. Never opens a URL or starts an installer.
use base64::{Engine, engine::general_purpose::STANDARD};
use manager::store::{Error, Result};
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;
use std::{collections::BTreeMap, fs, path::Path};
const PUBLIC: &str =
    "untrusted comment: fixture only\nRWRNR1VQREFURUUIoHqpQXB/PrLblMiJeoCywRl0drbeITrCc999hsT/";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Artifact {
    url: String,
    signature: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Feed {
    version: String,
    notes: String,
    pub_date: String,
    platforms: BTreeMap<String, Artifact>,
}
pub struct Offer {
    pub version: String,
    pub notes: String,
    pub digest: String,
}
pub fn check(current: &str) -> Result<Option<Offer>> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../artifacts/fixtures");
    read(&base, current, PUBLIC)
}
fn bounded(p: &Path) -> Result<Vec<u8>> {
    use std::io::Read;
    if !p.symlink_metadata()?.is_file() {
        return Err(Error::Conflict);
    }
    let mut data = vec![];
    fs::File::open(p)?.take(65537).read_to_end(&mut data)?;
    if data.len() > 65536 {
        return Err(Error::Conflict);
    }
    Ok(data)
}
fn read(base: &Path, current: &str, key: &str) -> Result<Option<Offer>> {
    let raw = bounded(&base.join("launcher-v1.json"))?;
    let feed: Feed = serde_json::from_slice(&raw).map_err(|_| Error::Conflict)?;
    let version = feed
        .version
        .parse::<catalog::Version>()
        .map_err(|_| Error::Conflict)?;
    if version
        <= current
            .parse::<catalog::Version>()
            .map_err(|_| Error::Conflict)?
    {
        return Ok(None);
    }
    if feed.platforms.len() != 2 || !feed.pub_date.ends_with('Z') {
        return Err(Error::Conflict);
    }
    let public = PublicKey::decode(key).map_err(|_| Error::Conflict)?;
    for target in ["darwin-aarch64", "windows-x86_64"] {
        let part = feed.platforms.get(target).ok_or(Error::Conflict)?;
        let name = format!("{target}.txt");
        if part.url != format!("https://fixtures.invalid/{name}") {
            return Err(Error::Conflict);
        }
        let payload = bounded(&base.join(&name))?;
        let bytes = STANDARD
            .decode(&part.signature)
            .map_err(|_| Error::Conflict)?;
        let sig = Signature::decode(std::str::from_utf8(&bytes).map_err(|_| Error::Conflict)?)
            .map_err(|_| Error::Conflict)?;
        public
            .verify(&payload, &sig, false)
            .map_err(|_| Error::Conflict)?;
        let fields = sig.trusted_comment().split('\t').collect::<Vec<_>>();
        if fields.len() != 3
            || fields[1] != format!("file:{name}")
            || fields[2] != format!("version:{}", feed.version)
        {
            return Err(Error::Conflict);
        }
    }
    Ok(Some(Offer {
        version: feed.version,
        notes: feed.notes,
        digest: catalog::sha(&raw),
    }))
}
#[test]
#[ignore = "requires synthetic launcher vectors"]
fn invalid_updater_inputs() {
    let d = tempfile::tempdir().unwrap();
    let base = d.path();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../artifacts/fixtures");
    for n in [
        "launcher-v1.json",
        "darwin-aarch64.txt",
        "windows-x86_64.txt",
    ] {
        fs::copy(src.join(n), base.join(n)).unwrap();
    }
    assert!(read(base, "1.0.0", PUBLIC).unwrap().is_none());
    assert!(read(base, "0.1.0", &PUBLIC.replace("oHqp", "dHqp")).is_err());
    let path = base.join("launcher-v1.json");
    let feed = fs::read_to_string(&path).unwrap();
    for wrong in [
        "{}".into(),
        feed.replace("0.2.0", "2.0.0"),
        feed.replace("windows-x86_64", "other"),
        feed.replace("fixtures.invalid", "localhost"),
    ] {
        fs::write(&path, wrong).unwrap();
        assert!(read(base, "0.1.0", PUBLIC).is_err())
    }
    fs::write(&path, feed).unwrap();
    fs::write(base.join("windows-x86_64.txt"), b"changed").unwrap();
    assert!(read(base, "0.1.0", PUBLIC).is_err());
}

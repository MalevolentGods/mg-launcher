//! The plugin checks and downloads from a fixed local service. The approved
//! fixture payload is inert and never passed to a platform installer.
use base64::{Engine, engine::general_purpose::STANDARD};
use manager::store::{Error, Result};
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;
#[cfg(test)]
use std::fs;
use std::path::Path;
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
struct Platforms {
    #[serde(rename = "darwin-aarch64")]
    mac: Artifact,
    #[serde(rename = "windows-x86_64")]
    windows: Artifact,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Feed {
    version: String,
    notes: String,
    pub_date: String,
    platforms: Platforms,
}
pub struct Offer {
    pub version: String,
    pub notes: String,
    pub digest: String,
    pub payload: Vec<u8>,
    pub manifest: serde_json::Value,
}
pub fn check(current: &str) -> Result<Option<Offer>> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../artifacts/fixtures");
    read(&base, current, PUBLIC)
}
fn bounded(p: &Path) -> Result<Vec<u8>> {
    use std::io::Read;
    let mut data = vec![];
    platform::roots::read_unique(p)?
        .take(65537)
        .read_to_end(&mut data)?;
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
    if !feed.pub_date.ends_with('Z')
        || time::OffsetDateTime::parse(
            &feed.pub_date,
            &time::format_description::well_known::Rfc3339,
        )
        .is_err()
    {
        return Err(Error::Conflict);
    }
    let public = PublicKey::decode(key).map_err(|_| Error::Conflict)?;
    let mut selected = None;
    for (target, part) in [
        ("darwin-aarch64", &feed.platforms.mac),
        ("windows-x86_64", &feed.platforms.windows),
    ] {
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
        if target == TARGET {
            selected = Some(payload);
        }
        let fields = sig.trusted_comment().split('\t').collect::<Vec<_>>();
        if fields.len() != 3
            || fields[1] != format!("file:{name}")
            || fields[2] != format!("version:{}", feed.version)
        {
            return Err(Error::Conflict);
        }
    }
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&raw).map_err(|_| Error::Conflict)?;
    for target in ["darwin-aarch64", "windows-x86_64"] {
        manifest["platforms"][target]["url"] = format!("{ORIGIN}/{target}.txt").into();
    }
    Ok(Some(Offer {
        payload: selected.ok_or(Error::Conflict)?,
        manifest,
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
    let alias = base.join("alias");
    for name in [
        "launcher-v1.json",
        "windows-x86_64.txt",
        "darwin-aarch64.txt",
    ] {
        fs::hard_link(base.join(name), &alias).unwrap();
        assert!(
            read(base, "0.1.0", PUBLIC).is_err(),
            "accepted linked {name}"
        );
        fs::remove_file(&alias).unwrap();
    }
    let feed = fs::read_to_string(&path).unwrap();
    for wrong in [
        "{}".into(),
        feed.replace("2026-12-20T00:00:00Z", "badZ"),
        feed.replace(
            "\"platforms\":{",
            r#""platforms":{"darwin-aarch64":{"url":"","signature":""},"#,
        ),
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

const ORIGIN: &str = "http://127.0.0.1:1432";
const TARGET: &str = if cfg!(windows) {
    "windows-x86_64"
} else {
    "darwin-aarch64"
};
pub fn client<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> tauri_plugin_updater::Result<tauri_plugin_updater::Updater> {
    use tauri_plugin_updater::UpdaterExt;
    app.updater_builder()
        .target(TARGET)
        .pubkey(STANDARD.encode(PUBLIC))
        .no_proxy()
        .timeout(std::time::Duration::from_secs(5))
        .configure_client(|c| c.redirect(reqwest::redirect::Policy::none()))
        .endpoints(vec![
            format!("{ORIGIN}/launcher-v1.json")
                .parse()
                .expect("fixture URL"),
        ])?
        .build()
}

pub async fn fetch(
    client: &tauri_plugin_updater::Updater,
    offer: &Offer,
    apply: bool,
) -> Result<()> {
    let update = client
        .check()
        .await
        .map_err(|_| Error::Io(std::io::ErrorKind::NotConnected.into()))?
        .ok_or(Error::Conflict)?;
    if update.raw_json != offer.manifest
        || update.version != offer.version
        || update.download_url.as_str() != format!("{ORIGIN}/{TARGET}.txt")
    {
        return Err(Error::Conflict);
    }
    if apply {
        let data = update
            .download(|_, _| {}, || {})
            .await
            .map_err(|_| Error::Conflict)?;
        if data != offer.payload {
            return Err(Error::Conflict);
        }
    }
    Ok(())
}

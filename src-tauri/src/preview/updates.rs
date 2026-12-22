//! The webview can request a check or accept a particular signed offer.
//! It cannot supply a URL, package, signature or install path.
use super::{Library, Result, download};
use catalog::envelope::{Envelope, public_key};
use serde::Deserialize;
use serde_json::{Value, json};
use tauri::Manager;
use tauri_plugin_updater::{Updater, UpdaterExt};

const FEED: &str = "https://malevolentgods.github.io/mg-catalog/launcher.json";
const KEY: &str = "+trZh95S7dbRzr9oUb7vdl822IWhSJ6dGjkKCo5IN84=";
const KIND: &str = "mg.launcher.preview.v1";
const TARGET: &str = if cfg!(windows) {
    "windows-x86_64"
} else {
    "darwin-aarch64"
};
const FILE: &str = if cfg!(windows) {
    "MG-Launcher-Windows-x64-Setup.exe"
} else {
    "MG-Launcher-macOS-arm64.app.tar.gz"
};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    CheckLauncher,
    UpdateLauncher { offer: String },
}

fn read(bytes: &[u8], client: &Updater) -> Result<Option<tauri_plugin_updater::Update>> {
    let envelope: Envelope = serde_json::from_slice(bytes)?;
    let payload = envelope.authenticate(KIND, &public_key(KEY)?, 65536)?;
    let release: Value = serde_json::from_slice(&payload)?;
    let Some(update) = client.restore_update(release)? else {
        return Ok(None);
    };
    let expected = format!(
        "https://github.com/MalevolentGods/mg-catalog/releases/download/v{}/{FILE}",
        update.version
    );
    if update.download_url.as_str() != expected {
        return Err("Unexpected launcher package location".into());
    }
    Ok(Some(update))
}

pub async fn handle(
    window: &tauri::WebviewWindow,
    library: &Library,
    action: Action,
) -> Result<Value> {
    let app = window.app_handle();
    let current = app.package_info().version.to_string();
    let client = app
        .updater_builder()
        .target(TARGET)
        .endpoints(vec![FEED.parse()?])?
        .build()?;
    let mut raw = vec![];
    download(FEED, 96 << 10, &mut raw).await?;
    let digest = catalog::sha(&raw);
    let next = read(&raw, &client)?;
    match action {
        Action::CheckLauncher => Ok(json!({"current":current,"update":next.map(|u|json!({
            "version":u.version,"notes":u.body,"offer":digest
        }))})),
        Action::UpdateLauncher { offer } => {
            let update = next
                .filter(|_| offer == digest)
                .ok_or("Release changed. Check again before updating.")?;
            // Serialize activation with all game operations, including installs and removals.
            let _guard = library
                .db
                .try_lock()
                .map_err(|_| "Finish the current game operation first.")?;
            if cfg!(debug_assertions)
                || app.config().identifier != "com.malevolentgods.launcher.preview"
            {
                return Err("Update the packaged developer preview only.".into());
            }
            #[cfg(target_os = "macos")]
            if !std::env::current_exe()?
                .ends_with("MG Launcher Preview.app/Contents/MacOS/mg-launcher")
            {
                return Err(
                    "Run the application from its original MG Launcher Preview.app bundle.".into(),
                );
            }
            let mut bytes = vec![];
            download(update.download_url.as_str(), 128 << 20, &mut bytes).await?;
            // restore_update requires a signature binding the artifact to this exact version.
            // install verifies it before native replacement and exits on Windows.
            update.install(bytes)?;
            app.restart()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};
    use tauri::test::{mock_builder, mock_context, noop_assets};

    #[test]
    fn only_accept_an_offer_reference() {
        assert!(
            serde_json::from_value::<Action>(
                json!({"action":"updateLauncher","offer":"x","url":"https://example.com"})
            )
            .is_err()
        );
        assert!(serde_json::from_value::<Action>(json!({"action":"updateLauncher"})).is_err());
    }

    #[test]
    #[ignore = "requires staged release artifacts in MG_PREVIEW_RELEASE"]
    fn release_pair() -> Result<()> {
        let dir = PathBuf::from(std::env::var_os("MG_PREVIEW_RELEASE").unwrap());
        let raw = fs::read(dir.join("launcher.json"))?;
        let config: Value = serde_json::from_str(include_str!("../../tauri.preview.conf.json"))?;
        let scratch = tempfile::tempdir()?;
        let appdir = scratch.path().join("MG Launcher Preview.app");
        let bin = appdir.join("Contents/MacOS/mg-launcher");
        fs::create_dir_all(bin.parent().unwrap())?;
        fs::write(&bin, b"previous")?;
        let library = scratch.path().join("library.sqlite");
        fs::write(&library, b"personal state")?;
        let previous =
            std::env::var("MG_PREVIEW_PREVIOUS").unwrap_or_else(|_| "0.1.0-preview.1".to_owned());
        for prior in [
            previous.as_str(),
            config["version"].as_str().unwrap(),
            "9.0.0",
        ] {
            let mut context = mock_context(noop_assets());
            context.package_info_mut().version = prior.parse()?;
            context.config_mut().plugins = serde_json::from_value(config["plugins"].clone())?;
            let app = mock_builder()
                .plugin(tauri_plugin_updater::Builder::new().build())
                .build(context)?;
            let build = |target: &str| {
                app.updater_builder()
                    .target(target)
                    .executable_path(&bin)
                    .endpoints(vec![FEED.parse().unwrap()])
                    .unwrap()
                    .build()
                    .unwrap()
            };
            let client = build(TARGET);
            let mut forged: Envelope = serde_json::from_slice(&raw)?;
            forged.payload.replace_range(0..1, "A");
            assert!(read(&serde_json::to_vec(&forged)?, &client).is_err());
            if prior != previous {
                assert!(read(&raw, &client)?.is_none());
                continue;
            }
            let offer = read(&raw, &client)?.unwrap();
            assert_eq!(offer.version, config["version"]);
            assert!(offer.install(b"corrupt").is_err());
            assert_eq!(fs::read(&bin)?, b"previous");
            let bytes = fs::read(dir.join(FILE))?;
            offer.verify(&bytes)?;
            let mut mismatch = offer.raw_json.clone();
            mismatch["version"] = json!("9.9.9");
            assert!(
                client
                    .restore_update(mismatch)?
                    .unwrap()
                    .verify(&bytes)
                    .is_err()
            );
            #[cfg(target_os = "macos")]
            {
                let win = build("windows-x86_64")
                    .restore_update(offer.raw_json.clone())?
                    .unwrap();
                win.verify(&fs::read(dir.join("MG-Launcher-Windows-x64-Setup.exe"))?)?;
                offer.install(&bytes)?;
                assert!(fs::metadata(&bin)?.len() > 1_000_000);
                assert!(
                    std::process::Command::new("/usr/bin/codesign")
                        .args(["--verify", "--deep", "--strict"])
                        .arg(&appdir)
                        .status()?
                        .success()
                );
            }
            assert_eq!(fs::read(&library)?, b"personal state");
        }
        Ok(())
    }
}

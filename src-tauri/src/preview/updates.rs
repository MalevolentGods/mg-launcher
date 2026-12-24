//! The webview can request a check or accept a particular signed offer.
//! It cannot supply a URL, package, signature or install path.
use super::{Library, Result, download};
use catalog::envelope::{Envelope, public_key};
use serde::Deserialize;
use serde_json::{Value, json};
use tauri::Manager;
use tauri_plugin_updater::{Updater, UpdaterExt};

const FEED: &str = "https://malevolentgods.github.io/mg-catalog/launcher-v2.json";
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
    CheckLauncher {},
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
        "https://github.com/MalevolentGods/mg-launcher/releases/download/v{}/{FILE}",
        update.version
    );
    if update.download_url.as_str() != expected {
        return Err("Unexpected launcher package location".into());
    }
    Ok(Some(update))
}

fn accepted(raw: &[u8], offer: &str, client: &Updater) -> Result<tauri_plugin_updater::Update> {
    if catalog::sha(raw) != offer {
        return Err("Release changed. Check again before updating.".into());
    }
    read(raw, client)?.ok_or_else(|| "This update is no longer available.".into())
}

async fn preflight(library: &Library) -> Result<()> {
    let db = library.db.lock().await;
    // Live maintenance and replacements can have journals too. Use the
    // same distinction as Downloads, then wait for active readers below.
    if manager::queue::Queue::Live(&db)
        .snapshot()?
        .iter()
        .any(|op| op["phase"] == "recovering")
    {
        return Err("Complete recovery before updating the launcher.".into());
    }
    Ok(())
}

async fn quiesce(library: &Library) -> Result<tokio::sync::RwLockWriteGuard<'_, ()>> {
    // Recovery may have become necessary during the download.
    preflight(library).await?;
    // Queue the writer before waking socket watchers. Tokio blocks new
    // readers while the writer waits for verification and replacement.
    let write = library.barrier.write();
    tokio::pin!(write);
    let pause = async {
        let db = library.db.lock().await;
        db.execute(
            "UPDATE mg_jobs SET state='paused',speed=0 WHERE state IN ('queued','downloading')
            AND operation IN (SELECT id FROM mg_operations WHERE phase='prepared')",
            [],
        )?;
        drop(db);
        library.changed().await;
        Ok::<_, rusqlite::Error>(())
    };
    let (guard, paused) = tokio::join!(biased; &mut write,pause);
    paused?;
    let db = library.db.lock().await;
    // An in-flight confirmation could finish after the first sweep.
    let changed = db.execute(
        "UPDATE mg_jobs SET state='paused',speed=0 WHERE state IN ('queued','downloading')
        AND operation IN (SELECT id FROM mg_operations WHERE phase='prepared')",
        [],
    )?;
    let blocked=db.prepare("SELECT 1 FROM mg_operations o LEFT JOIN mg_jobs j ON o.id=j.operation WHERE phase='prepared' AND (j.state IS NULL OR j.state NOT IN ('paused','waiting','failed')) UNION ALL SELECT 1 FROM mg_game_cleanup")?.exists([]);
    drop(db);
    if changed > 0 {
        library.changed().await;
    }
    if blocked? {
        return Err("Complete recovery before updating the launcher.".into());
    }
    Ok(guard)
}

pub async fn handle(
    window: &tauri::WebviewWindow,
    library: &Library,
    action: Action,
) -> Result<Value> {
    let app = window.app_handle();
    let current = app.package_info().version.to_string();
    // Tauri stores the runtime version as parsed semver. Keep the original
    // release identity auditable and compare it before accepting any update.
    let release: Value = serde_json::from_str(include_str!("../../tauri.preview.conf.json"))?;
    if release["version"] != current || release["identifier"] != app.config().identifier {
        return Err("Launcher release identity mismatch".into());
    }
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
        Action::CheckLauncher {} => Ok(json!({"current":current,"update":next.map(|u|json!({
            "version":u.version,"notes":u.body,"offer":digest
        }))})),
        Action::UpdateLauncher { offer } => {
            let _activation = library
                .activation
                .try_lock()
                .map_err(|_| "Launcher update already in progress.")?;
            let update = next
                .filter(|_| offer == digest)
                .ok_or("Release changed. Check again before updating.")?;
            if cfg!(debug_assertions)
                || app.config().identifier != "com.malevolentgods.launcher.preview"
            {
                return Err("Launcher updates require the installed application.".into());
            }
            #[cfg(target_os = "macos")]
            if !std::env::current_exe()?
                .ends_with("MG Launcher Preview.app/Contents/MacOS/mg-launcher")
            {
                return Err(
                    "Run the application from its original MG Launcher Preview.app bundle.".into(),
                );
            }
            preflight(library).await?;
            let mut bytes = vec![];
            download(update.download_url.as_str(), 128 << 20, &mut bytes).await?;
            update.verify(&bytes)?;
            let _guard = quiesce(library).await?;
            let mut latest = vec![];
            download(FEED, 96 << 10, &mut latest).await?;
            let update = accepted(&latest, &offer, &client)?;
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

    #[tokio::test]
    async fn activation_waits_for_live_work_and_rechecks_for_recovery() -> Result<()> {
        for (action, interrupted) in [
            ("verify", false),
            ("repair", false),
            ("restore", false),
            ("update", false),
            ("update", true),
        ] {
            let tmp = tempfile::tempdir()?;
            let lib = Library::new(tmp.path().into())?;
            let reader = lib.barrier.read().await;
            let id = {
                let db = lib.db.lock().await;
                let tx = db.unchecked_transaction()?;
                let id = manager::queue::begin(&tx, "games:test", "Test", action)?;
                tx.execute("UPDATE mg_operations SET guidance=NULL WHERE id=?", [&id])?;
                if action == "update" {
                    tx.execute("INSERT INTO mg_jobs(operation,request,selection,binding,expires,state,total)
                        VALUES(?,'req','{}','x',1,'replacing',4)", [&id])?;
                }
                if matches!(action, "restore" | "update") {
                    tx.execute(
                        "INSERT INTO mg_game_cleanup VALUES('test',?,'v1',x'01','1','1')",
                        [&id],
                    )?;
                }
                tx.commit()?;
                id
            };
            let finish = async {
                // The waiting writer must prevent new work before we finish.
                assert!(lib.barrier.try_read().is_err());
                let db = lib.db.lock().await;
                let tx = db.unchecked_transaction()?;
                if interrupted {
                    tx.execute(
                        "UPDATE mg_operations SET guidance='Interrupted' WHERE id=?",
                        [&id],
                    )?;
                } else {
                    tx.execute("DELETE FROM mg_game_cleanup WHERE operation=?", [&id])?;
                    manager::queue::finish(&tx, &id, true)?;
                }
                tx.commit()?;
                drop(reader);
                Result::Ok(())
            };
            let (result, finished) = tokio::join!(biased; quiesce(&lib), finish);
            finished?;
            assert_eq!(result.is_err(), interrupted, "{action}");
            if interrupted {
                assert!(preflight(&lib).await.is_err());
            }
        }
        Ok(())
    }

    #[tokio::test]
    async fn activation_pauses_transfers_and_blocks_on_unrecovered_work() -> Result<()> {
        let root = tempfile::tempdir()?;
        let lib = Library::new(root.path().into())?;
        {
            let db = lib.db.lock().await;
            let tx = db.unchecked_transaction()?;
            let id = manager::queue::begin(&tx, "games:test", "Test", "install")?;
            tx.execute("INSERT INTO mg_jobs(operation,request,selection,binding,expires,state,total) VALUES(?,'req','{}','x',1,'downloading',4)",[id])?;
            tx.commit()?;
        }
        let read = lib.barrier.read().await;
        let (guard, ()) = tokio::join!(biased;quiesce(&lib), async {
            assert!(lib.barrier.try_read().is_err());
            lib.db.lock().await.execute("UPDATE mg_jobs SET state='queued'",[]).unwrap();
            drop(read);
        });
        assert_eq!(lib.changes.lock().await.revision, 2);
        let guard = guard?;
        assert!(lib.barrier.try_read().is_err());
        drop(guard);
        drop(lib);
        let lib = Library::new(root.path().into())?;
        {
            let db = lib.db.lock().await;
            assert!(
                db.prepare("SELECT 1 FROM mg_jobs WHERE state='paused'")?
                    .exists([])?
            );
            let tx = db.unchecked_transaction()?;
            manager::queue::begin(&tx, "games:other", "Other", "uninstall")?;
            tx.commit()?;
        }
        lib.db
            .lock()
            .await
            .execute("UPDATE mg_jobs SET state='downloading'", [])?;
        assert!(preflight(&lib).await.is_err());
        assert!(
            lib.db
                .lock()
                .await
                .prepare("SELECT 1 FROM mg_jobs WHERE state='downloading'")?
                .exists([])?
        );
        assert!(quiesce(&lib).await.is_err());
        assert!(lib.barrier.try_read().is_ok());
        Ok(())
    }

    #[test]
    #[ignore = "requires staged release artifacts in MG_PREVIEW_RELEASE"]
    fn release_pair() -> Result<()> {
        let dir = PathBuf::from(std::env::var_os("MG_PREVIEW_RELEASE").unwrap());
        let raw = fs::read(dir.join("launcher-v2.json"))?;
        let config: Value = serde_json::from_str(include_str!("../../tauri.preview.conf.json"))?;
        let scratch = tempfile::tempdir()?;
        let appdir = scratch.path().join("MG Launcher Preview.app");
        let bin = appdir.join("Contents/MacOS/mg-launcher");
        #[cfg(target_os = "macos")]
        if let Some(zip) = std::env::var_os("MG_PREVIEW_PRIOR_ZIP") {
            assert!(
                std::process::Command::new("/usr/bin/ditto")
                    .args(["-x", "-k"])
                    .arg(zip)
                    .arg(scratch.path())
                    .status()?
                    .success()
            );
            assert!(bin.is_file());
            assert!(
                std::process::Command::new("/usr/bin/codesign")
                    .args(["--verify", "--deep", "--strict"])
                    .arg(&appdir)
                    .status()?
                    .success()
            );
        }
        if !bin.exists() {
            fs::create_dir_all(bin.parent().unwrap())?;
            fs::write(&bin, b"previous")?;
        }
        let original = catalog::sha(&fs::read(&bin)?);

        let profile = scratch.path().join("profile");
        let library = profile.join("library.sqlite");
        {
            let lib = Library::new(profile.clone())?;
            lib.db
                .try_lock()?
                .execute("INSERT INTO opts VALUES('pilot',1)", [])?;
        }
        let before = fs::read(&library)?;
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
            assert!(accepted(&raw, "obsolete", &client).is_err());
            let offer = accepted(&raw, &catalog::sha(&raw), &client)?;
            assert_eq!(offer.version, config["version"]);
            assert!(offer.install(b"corrupt").is_err());
            assert_eq!(catalog::sha(&fs::read(&bin)?), original);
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
                assert_ne!(catalog::sha(&fs::read(&bin)?), original);
                assert!(fs::metadata(&bin)?.len() > 1_000_000);
                assert!(
                    std::process::Command::new("/usr/bin/codesign")
                        .args(["--verify", "--deep", "--strict"])
                        .arg(&appdir)
                        .status()?
                        .success()
                );
            }
            assert_eq!(fs::read(&library)?, before);
            assert!(super::super::enabled(
                &*Library::new(profile.clone())?.db.try_lock()?,
                "pilot"
            )?);
        }
        Ok(())
    }

    // Test-only artifact signatures. The live envelope and production keys
    // are exercised independently by release_pair.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires two locally signed macOS candidate packages"]
    fn candidate_chain() -> Result<()> {
        let dir = PathBuf::from(std::env::var_os("MG_TEST_CHAIN").unwrap());
        let scratch = tempfile::tempdir()?;
        let bundle = "MG Launcher Preview.app";
        let executable = "Contents/MacOS/mg-launcher";
        let appdir = scratch.path().join(bundle);
        let bin = appdir.join(executable);
        let prior = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../artifacts/v0.1.0-preview.7/MG-Launcher-macOS-arm64.zip");
        assert!(
            std::process::Command::new("/usr/bin/ditto")
                .args(["-x", "-k"])
                .arg(prior)
                .arg(scratch.path())
                .status()?
                .success()
        );
        let root = scratch
            .path()
            .join("Library/Application Support/test/developer-v1");
        fs::create_dir_all(&root)?;
        {
            let db = rusqlite::Connection::open(root.join("library.sqlite"))?;
            db.execute_batch(super::super::storage::BASE)?;
            db.execute_batch("INSERT INTO opts VALUES('aegean-cities',1);")?;
        }
        let mut config: Value =
            serde_json::from_str(include_str!("../../tauri.preview.conf.json"))?;
        let key = fs::read_to_string(dir.join("mock.key.pub"))?;
        assert_ne!(config["plugins"]["updater"]["pubkey"], key.trim());
        config["plugins"]["updater"]["pubkey"] = json!(key.trim());
        for n in [8, 9] {
            let mut context = mock_context(noop_assets());
            context.package_info_mut().version = format!("0.1.0-preview.{}", n - 1).parse()?;
            context.config_mut().plugins = serde_json::from_value(config["plugins"].clone())?;
            let app = mock_builder()
                .plugin(tauri_plugin_updater::Builder::new().build())
                .build(context)?;
            let client = app
                .updater_builder()
                .target(TARGET)
                .executable_path(&bin)
                .endpoints(vec![FEED.parse()?])?
                .build()?;
            let version = format!("0.1.0-preview.{n}");
            let bytes = fs::read(dir.join(format!("{n}.tar.gz")))?;
            let sig = fs::read_to_string(dir.join(format!("{n}.tar.gz.sig")))?;
            let manifest = json!({"version":version,"platforms":{(TARGET):{"url":format!("https://github.com/MalevolentGods/mg-launcher/releases/download/v{version}/{FILE}"),"signature":sig.trim()}}});
            let offer = client
                .restore_update(manifest)?
                .ok_or("Missing next update")?;
            offer.verify(&bytes)?;
            offer.install(&bytes)?;
            assert!(
                std::process::Command::new("/usr/bin/codesign")
                    .args(["--verify", "--deep", "--strict"])
                    .arg(&appdir)
                    .status()?
                    .success()
            );
            assert_eq!(
                catalog::sha(&fs::read(&bin)?),
                catalog::sha(&fs::read(
                    dir.join(n.to_string()).join(bundle).join(executable)
                )?)
            );
            assert_eq!(
                fs::read_dir(scratch.path())?
                    .flatten()
                    .filter(|f| f.path().extension().is_some_and(|e| e == "app"))
                    .count(),
                1
            );
            let lib = Library::new(root.clone())?;
            let db = lib.db.try_lock()?;
            assert!(super::super::enabled(&db, "aegean-cities")?);
            if n == 8 {
                db.execute(
                    "INSERT INTO mg_preferences(product,favorite) VALUES('games:aegean-cities',1)",
                    [],
                )?;
            }
            assert!(db.prepare("SELECT 1 FROM mg_preferences WHERE product='games:aegean-cities' AND favorite=1")?.exists([])?);
        }
        Ok(())
    }
}

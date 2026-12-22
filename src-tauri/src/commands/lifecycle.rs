use super::library::Desktop;
use crate::protocol::Failure;
use serde_json::{Value, json};
use std::{fs, path::Path};
use uuid::Uuid;
const GAIN: &str = "fixture-gain";
const SCORE: &str = "fixture-score";
const UTILITY: &str = "fixture-utility";
async fn call(d: &Desktop, json: Value) -> Result<Value, Failure> {
    d.handle(serde_json::from_value(json).unwrap()).await
}
async fn item(d: &Desktop, id: &str) -> Value {
    call(d, json!({"command":"details","productId":id}))
        .await
        .unwrap()
}
async fn preview(d: &Desktop, id: &str, a: &str, s: Value) -> Result<Value, Failure> {
    call(
        d,
        json!({"command":"preview","action":a,"productId":id,"selection":s}),
    )
    .await
}
async fn submit(d: &Desktop, q: &Value) -> Result<Value, Failure> {
    call(
        d,
        json!({"command":"confirm","quoteId":q["quoteId"],"requestId":Uuid::new_v4()}),
    )
    .await
}
async fn change(d: &Desktop, id: &str, a: &str, s: Value) {
    let q = preview(d, id, a, s).await.unwrap();
    submit(d, &q).await.unwrap();
}
async fn pref(d: &Desktop, id: &str, change: Value) {
    call(d,json!({"command":"setPreference","productId":id,"revision":item(d,id).await["revision"],"change":change})).await.unwrap();
}
async fn verify(d: &Desktop, id: &str) {
    call(d, json!({"command":"verify","productId":id}))
        .await
        .unwrap();
}
fn bin(p: &Path, name: &str) -> std::path::PathBuf {
    p.join("Library").join(if cfg!(windows) {
        format!("{name}-bin/{name}.exe")
    } else {
        format!("{name}.app/Contents/MacOS/{name}")
    })
}
#[tokio::test]
#[ignore = "fixture service controls catalog and network"]
async fn lifecycle() {
    let id = std::env::var("MG_JOURNEY").unwrap();
    Uuid::parse_str(id.strip_prefix("mg-journey-").unwrap()).unwrap();
    let profile = std::env::temp_dir().canonicalize().unwrap().join(id);
    let phase = std::env::var("MG_PHASE").unwrap();
    if matches!(
        phase.as_str(),
        "remove-gain" | "maintenance" | "parts" | "pause" | "opt" | "remove-start"
    ) {
        fs::create_dir(&profile).unwrap();
    }
    let mut desktop = Desktop::open(profile.clone()).unwrap();
    if phase == "interrupt-launcher" {
        let before = library_fingerprint(&desktop, &profile).await;
        drop(desktop);
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "commands::lifecycle::lifecycle",
                "--nocapture",
            ])
            .env("MG_PHASE", "crash-launcher")
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(86));
        let reopened = Desktop::open(profile.clone()).unwrap();
        let db = rusqlite::Connection::open(profile.join("library.db")).unwrap();
        let unchanged: bool = db
            .query_row(
                "SELECT version='0.1.0' AND NOT EXISTS(SELECT 1 FROM fixture_package)
             FROM fixture_launcher WHERE id=1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(unchanged);
        assert_eq!(before, library_fingerprint(&reopened, &profile).await);
        println!("Recovered the populated profile after abrupt launcher exit");
        return;
    }
    let _app = if matches!(
        phase.as_str(),
        "reject-launcher" | "crash-launcher" | "manual" | "reopen-library"
    ) {
        let mut context = tauri::test::mock_context(tauri::test::noop_assets());
        let config: Value =
            serde_json::from_str(include_str!("../../tauri.fixtures.conf.json")).unwrap();
        context.config_mut().plugins = serde_json::from_value(config["plugins"].clone()).unwrap();
        let app = tauri::test::mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(context)
            .unwrap();
        desktop = desktop.with_updater(crate::updater::client(app.handle()).unwrap());
        Some(app)
    } else {
        None
    };
    let d = &desktop;
    if phase == "reopen-library" {
        let db = rusqlite::Connection::open(profile.join("library.db")).unwrap();
        let (version, hash, package): (String, String, Vec<u8>) = db
            .query_row(
                "SELECT version,digest,payload FROM fixture_package",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(version, "0.2.0");
        assert_eq!(hash, catalog::sha(&package));
        assert_eq!(
            package,
            crate::updater::check("0.1.0").unwrap().unwrap().payload
        );
        let before = fs::read_to_string(profile.join("handoff.sha256")).unwrap();
        assert_eq!(library_fingerprint(d, &profile).await, before);
        assert!(
            call(d, json!({"command":"checkLauncher"}))
                .await
                .unwrap()
                .is_null()
        );
        let score = item(d, SCORE).await;
        assert_eq!(score["favorite"], true);
        assert_eq!(score["pin"], "2.0.0");
        assert_eq!(score["backup"], "1.0.0");
        assert_eq!(score["automatic"], true);
        println!(
            "Populated library and retained archives unchanged across simulated launcher update"
        );
        return;
    }
    if phase == "crash-launcher" {
        let offer = call(d, json!({"command":"checkLauncher"})).await.unwrap();
        let result = call(
            d,
            json!({"command":"applyLauncher","updateId":offer["updateId"]}),
        )
        .await;
        panic!("Expected abrupt exit, got {result:?}");
    }
    let refresh = call(d, json!({"command":"refresh"})).await;
    assert_eq!(
        refresh.is_err(),
        matches!(
            phase.as_str(),
            "rollback" | "interrupt" | "rescue" | "settled"
        ),
        "{refresh:?}"
    );
    let presets = profile.join("Library/Content/Gain-presets");
    let personal = presets.join("My preset.json");
    if !matches!(
        phase.as_str(),
        "remove-start"
            | "remove-gain"
            | "recover-gain"
            | "remove-interrupt"
            | "remove-retry"
            | "remove-blocked"
            | "remove-reopen"
            | "maintenance"
            | "parts"
            | "pause"
            | "resume"
            | "opt"
            | "approve"
            | "decline"
            | "reject-launcher"
            | "manual"
    ) {
        assert_eq!(fs::read(&personal).unwrap(), b"personal");
    }
    match phase.as_str() {
        "remove-gain" => {
            change(d, GAIN, "install", json!({"components":["presets"]})).await;
            pref(d, GAIN, json!({"type":"favorite","value":true})).await;
            pref(d, GAIN, json!({"type":"automatic","value":true})).await;
            pref(d, GAIN, json!({"type":"pinCurrent"})).await;
            fs::write(&personal, b"personal").unwrap();
            let bundle = profile.join("Library/Plugins/Gain.vst3");
            fs::write(
                profile.join("expected"),
                manager::transaction::observe(&bundle).unwrap().unwrap(),
            )
            .unwrap();
            let q = preview(d, GAIN, "uninstall", json!({})).await.unwrap();
            assert!(
                submit(d, &q).await.is_err(),
                "late shadow allowed uninstall"
            );
            assert_eq!(item(d, GAIN).await["health"], "recovering");
            assert!(!bundle.exists());
            return;
        }
        "recover-gain" => {
            let snap = call(d, json!({"command":"snapshot"})).await.unwrap();
            let op = snap["operations"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["phase"] == "recovering")
                .unwrap();
            let retry = json!({"command":"control","operationId":op["id"],"action":"retry"});
            let bundle = profile.join("Library/Plugins/Gain.vst3");
            let shadow = profile.join("Alternate/Plugins/Gain.vst3");
            assert!(call(d, retry.clone()).await.is_err());
            assert!(!bundle.exists());
            assert_eq!(fs::read(shadow.join("neighbor")).unwrap(), b"unowned");
            fs::rename(shadow, profile.join("saved-neighbor")).unwrap();
            call(d, retry.clone()).await.unwrap();
            assert_eq!(
                manager::transaction::observe(&bundle).unwrap().unwrap(),
                fs::read_to_string(profile.join("expected")).unwrap()
            );
            assert_eq!(item(d, GAIN).await["pin"], "1.0.0");
            assert_eq!(call(d, retry).await.unwrap(), op["id"]);
            let state = item(d, GAIN).await;
            assert!(state["installed"].is_null() && state["pin"].is_null());
            assert_eq!(state["favorite"], true);
            assert_eq!(state["automatic"], true);
            assert!(!bundle.exists());
            assert_eq!(fs::read(&personal).unwrap(), b"personal");
            assert_eq!(
                fs::read(profile.join("saved-neighbor/neighbor")).unwrap(),
                b"unowned"
            );
            println!("Late plugin shadow blocked uninstall and restart recovery until cleared");
            return;
        }
        "remove-start" => {
            for id in [UTILITY, SCORE] {
                change(d, id, "install", json!({})).await;
            }
            pref(d, UTILITY, json!({"type":"favorite","value":true})).await;
            pref(d, UTILITY, json!({"type":"pinCurrent"})).await;
            pref(d, UTILITY, json!({"type":"automatic","value":true})).await;
            pref(d, SCORE, json!({"type":"favorite","value":true})).await;
            fs::write(profile.join("Library/notes.txt"), b"private").unwrap();
            let path = bin(&profile, "Utility");
            let original = fs::read(&path).unwrap();
            let _cancelled = preview(d, UTILITY, "uninstall", json!({})).await.unwrap();
            let db = rusqlite::Connection::open(profile.join("library.db")).unwrap();
            // Simulate another registered owner with a conflicting file claim.
            // Restore the fixture database before testing interrupted removal.
            db.execute_batch("PRAGMA foreign_keys=ON;
            CREATE TEMP TABLE claim AS SELECT a.root,a.normalized,a.generation
            FROM active_ownership a JOIN installations i USING(generation)
            WHERE i.product='fixture-utility' LIMIT 1;
            INSERT INTO owned SELECT i.generation,'portable',o.root,o.relative,o.normalized,
             o.kind,o.bytes,o.digest,o.mode,o.link FROM owned o JOIN claim USING(root,normalized,generation)
             CROSS JOIN installations i WHERE i.product='fixture-score';
            UPDATE active_ownership SET generation=(SELECT generation FROM installations WHERE product='fixture-score')
             WHERE (root,normalized) IN (SELECT root,normalized FROM claim);").unwrap();
            assert!(
                preview(d, UTILITY, "uninstall", json!({})).await.is_err(),
                "conflicting owner accepted"
            );
            assert!(preview(d, UTILITY, "repair", json!({})).await.is_err());
            db.execute_batch("UPDATE active_ownership SET generation=(SELECT generation FROM claim)
              WHERE (root,normalized) IN (SELECT root,normalized FROM claim);
              DELETE FROM owned WHERE generation=(SELECT generation FROM installations WHERE product='fixture-score')
              AND (root,normalized) IN (SELECT root,normalized FROM claim);").unwrap();
            assert_eq!(fs::read(&path).unwrap(), original);
            let library = profile.join("Library");
            let disconnected = profile.join("Disconnected");
            fs::rename(&library, &disconnected).unwrap();
            fs::create_dir(&library).unwrap();
            assert!(preview(d, UTILITY, "repair", json!({})).await.is_err());
            assert!(preview(d, UTILITY, "uninstall", json!({})).await.is_err());
            assert_eq!(fs::read_dir(&library).unwrap().count(), 0);
            fs::remove_dir(&library).unwrap();
            fs::rename(disconnected, library).unwrap();
            fs::rename(&path, profile.join("original")).unwrap();
            fs::create_dir(&path).unwrap();
            fs::write(path.join("personal"), b"keep").unwrap();
            assert!(preview(d, UTILITY, "repair", json!({})).await.is_err());
            assert_eq!(fs::read(path.join("personal")).unwrap(), b"keep");
            fs::rename(&path, profile.join("personal-folder")).unwrap();
            fs::rename(profile.join("original"), &path).unwrap();
            assert_eq!(fs::read(&path).unwrap(), original);
            fs::write(profile.join("expected"), catalog::sha(&original)).unwrap();
            return;
        }
        "remove-interrupt" => {
            let q = preview(d, UTILITY, "uninstall", json!({})).await.unwrap();
            assert!(submit(d, &q).await.is_err());
            assert_eq!(item(d, UTILITY).await["health"], "recovering");
            assert!(!bin(&profile, "Utility").exists());
            return;
        }
        "remove-reopen" => {
            let p = item(d, UTILITY).await;
            assert!(p["installed"].is_null() && p["backup"].is_null() && p["pin"].is_null());
            assert_eq!(p["favorite"], true);
            assert_eq!(p["automatic"], true);
            assert!(!bin(&profile, "Utility").exists());
            assert!(preview(d, UTILITY, "uninstall", json!({})).await.is_err());
            change(d, UTILITY, "install", json!({})).await;
            let op = fs::read_to_string(profile.join("old-removal")).unwrap();
            let retry = json!({"command":"control","operationId":op,"action":"retry"});
            let _ = call(d, retry).await;
            verify(d, UTILITY).await;
            let p = item(d, UTILITY).await;
            assert_eq!(p["installed"], "1.0.0");
            assert_eq!(p["health"], "ready");
            assert!(p["pin"].is_null());
            assert_eq!(item(d, SCORE).await["favorite"], true);
            assert_eq!(
                fs::read(profile.join("Library/notes.txt")).unwrap(),
                b"private"
            );
            println!("Verified restart and stale uninstall retry after reinstall");
            return;
        }
        "remove-blocked" | "remove-retry" => {
            let snap = call(d, json!({"command":"snapshot"})).await.unwrap();
            let op = snap["operations"]
                .as_array()
                .unwrap()
                .iter()
                .find(|op| op["phase"] == "recovering")
                .unwrap();
            let retry = json!({"command":"control","operationId":op["id"],"action":"retry"});
            assert!(call(d, retry.clone()).await.is_err());
            let saved = profile.join("old-removal");
            verify(d, SCORE).await;
            assert_eq!(item(d, SCORE).await["health"], "ready");
            assert_eq!(item(d, UTILITY).await["pin"], "1.0.0");
            assert_eq!(
                fs::read(profile.join("Library/notes.txt")).unwrap(),
                b"private"
            );
            if phase == "remove-blocked" {
                fs::write(saved, op["id"].as_str().unwrap()).unwrap();
                assert!(!bin(&profile, "Utility").exists());
                return;
            }
            assert_eq!(op["id"], fs::read_to_string(saved).unwrap());
            fs::remove_file(profile.join("fixture-utility.busy")).unwrap();
            call(d, retry.clone()).await.unwrap();
            let path = bin(&profile, "Utility");
            assert_eq!(
                catalog::sha(&fs::read(&path).unwrap()),
                fs::read_to_string(profile.join("expected")).unwrap()
            );
            assert_eq!(item(d, UTILITY).await["pin"], "1.0.0");
            assert_eq!(call(d, retry).await.unwrap(), op["id"]);
            let p = item(d, UTILITY).await;
            assert!(p["installed"].is_null() && p["pin"].is_null() && !path.exists());
            assert_eq!(p["favorite"], true);
            assert_eq!(item(d, SCORE).await["health"], "ready");
            println!("Conflicting ownership, replacement root and interrupted uninstall passed");
            return;
        }
        "maintenance" => {
            let db = rusqlite::Connection::open(profile.join("library.db")).unwrap();
            for (id, name) in [(SCORE, "Score"), (UTILITY, "Utility"), (GAIN, "Gain")] {
                let selection = if id == GAIN {
                    json!({"components":["presets","portable"]})
                } else {
                    json!({})
                };
                change(d, id, "install", selection.clone()).await;
                let executable = bin(&profile, name);
                let digest = catalog::sha(&fs::read(&executable).unwrap());
                let state = if id == GAIN {
                    personal.clone()
                } else {
                    profile.join(format!("Library/.{name}.state"))
                };
                fs::write(&state, b"1").unwrap();
                let before = catalog::sha(&fs::read(&state).unwrap());
                fs::remove_file(&executable).unwrap();
                let report = call(d, json!({"command":"verify","productId":id}))
                    .await
                    .unwrap();
                assert_eq!(report["missing"].as_array().unwrap().len(), 1);
                assert!(
                    call(
                        d,
                        json!({"command":"launch","productId":id,"componentId":"portable"})
                    )
                    .await
                    .is_err()
                );
                change(d, id, "repair", json!({})).await;
                assert_eq!(item(d, id).await["installed"], "1.0.0");
                assert_eq!(catalog::sha(&fs::read(&executable).unwrap()), digest);
                assert_eq!(catalog::sha(&fs::read(&state).unwrap()), before);
                let probe = std::process::Command::new(&executable).output().unwrap();
                assert!(
                    probe.status.success()
                        && String::from_utf8_lossy(&probe.stdout).contains("1.0.0")
                );
                let saved = fs::read(&state).unwrap();
                assert_eq!(
                    saved,
                    match id {
                        SCORE => b"2",
                        UTILITY => b"0",
                        _ => b"1",
                    }
                );
                pref(d, id, json!({"type":"favorite","value":true})).await;
                pref(d, id, json!({"type":"pinCurrent"})).await;
                let generation = || {
                    db.query_row(
                        "SELECT generation FROM installations WHERE product=?",
                        [id],
                        |r| r.get::<_, String>(0),
                    )
                    .unwrap()
                };
                let original = generation();
                let stale = preview(d, id, "uninstall", json!({})).await.unwrap();
                assert_eq!(catalog::sha(&fs::read(&executable).unwrap()), digest);
                change(d, id, "uninstall", json!({})).await;
                assert!(!executable.exists());
                assert_eq!(fs::read(&state).unwrap(), saved);
                assert!(
                    call(
                        d,
                        json!({"command":"launch","productId":id,"componentId":"portable"})
                    )
                    .await
                    .is_err()
                );
                let assert_clean = || {
                    for table in [
                        "generations",
                        "installations",
                        "backups",
                        "active_ownership",
                        "saved_archives",
                        "payloads",
                        "transfers",
                    ] {
                        assert_eq!(
                            db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                                .get::<_, i64>(0))
                                .unwrap(),
                            0,
                            "{table}"
                        );
                    }
                    assert_eq!(
                        fs::read_dir(profile.join("library.payloads"))
                            .unwrap()
                            .count(),
                        0
                    );

                    assert!(
                        !db.prepare("SELECT 1 FROM components UNION ALL SELECT 1 FROM owned")
                            .unwrap()
                            .exists([])
                            .unwrap()
                    );
                    assert!(
                        !db.prepare("PRAGMA foreign_key_check")
                            .unwrap()
                            .exists([])
                            .unwrap()
                    );
                };
                assert_clean();
                if id == GAIN {
                    let occupied = presets.join("Unity.json");
                    assert!(!occupied.exists());
                    let pending = preview(d, id, "install", selection.clone()).await.unwrap();
                    fs::write(&occupied, b"my own preset").unwrap();
                    assert!(submit(d, &pending).await.is_err());
                    assert!(preview(d, id, "install", selection.clone()).await.is_err());
                    assert_eq!(fs::read(&occupied).unwrap(), b"my own preset");
                    assert_eq!(fs::read(&state).unwrap(), saved);
                    assert_clean();
                    fs::rename(occupied, profile.join("user-copy.json")).unwrap();
                }
                change(d, id, "install", selection).await;
                let fresh = generation();
                assert_ne!(fresh, original);
                assert!(
                    submit(d, &stale).await.is_err(),
                    "Old uninstall accepted for {id}"
                );
                assert_eq!(generation(), fresh);
                verify(d, id).await;
                let current = item(d, id).await;
                assert_eq!(current["health"], "ready");
                assert_eq!(current["favorite"], true);
                assert!(current["pin"].is_null() && current["backup"].is_null());
                assert_eq!(catalog::sha(&fs::read(&executable).unwrap()), digest);
                assert_eq!(fs::read(&state).unwrap(), saved);
                change(d, id, "uninstall", json!({})).await;
                assert_clean();
                assert!(!executable.exists());
                assert_eq!(fs::read(&state).unwrap(), saved);
                println!("Verified clean reinstall and stale removal refusal for {id}");
                println!(
                    "Verified repair, launch and removal of {id} · executable {digest} · preserved {}",
                    catalog::sha(&saved)
                );
            }
            return;
        }
        "opt" => {
            change(d, SCORE, "install", json!({})).await;
            pref(d, SCORE, json!({"type":"automatic","value":true})).await;
            fs::write(profile.join("fixture-score.approval"), b"destination").unwrap();
            return;
        }
        "approve" => {
            let p = item(d, SCORE).await;
            assert!(p["approval"]["id"].is_string());
            assert_eq!(p["installed"], "1.0.0");
            call(
                d,
                json!({"command":"control","operationId":p["approval"]["id"],"action":"cancel"}),
            )
            .await
            .unwrap();
            return;
        }
        "decline" => {
            let p = item(d, SCORE).await;
            assert!(p["approval"].is_null());
            assert_eq!(p["installed"], "1.0.0");
            assert_eq!(p["automatic"], true);
            return;
        }
        "reject-launcher" => {
            let before = library_fingerprint(d, &profile).await;
            let offer = call(d, json!({"command":"checkLauncher"})).await.unwrap();
            let result = call(
                d,
                json!({"command":"applyLauncher","updateId":offer["updateId"]}),
            )
            .await;
            let code = result.unwrap_err().code;
            assert!(matches!(code, crate::protocol::Code::IntegrityFailure));
            let db = rusqlite::Connection::open(profile.join("library.db")).unwrap();
            let unchanged: bool = db.query_row("SELECT version='0.1.0' AND NOT EXISTS(SELECT 1 FROM fixture_package) FROM fixture_launcher WHERE id=1", [], |row| row.get(0)).unwrap();
            assert!(unchanged);
            assert_eq!(library_fingerprint(d, &profile).await, before);
            return;
        }
        "manual" => {
            change(d, SCORE, "update", json!({})).await;
            assert_eq!(item(d, SCORE).await["installed"], "2.0.0");
            pref(d, SCORE, json!({"type":"favorite","value":true})).await;
            pref(d, SCORE, json!({"type":"pinCurrent"})).await;
            change(d, GAIN, "install", json!({"components":["presets","docs"]})).await;
            fs::write(&personal, "personal").unwrap();
            let first = call(d, json!({"command":"checkLauncher"})).await.unwrap();
            let offer = call(d, json!({"command":"checkLauncher"})).await.unwrap();
            let fingerprint = library_fingerprint(d, &profile).await;
            assert!(
                call(
                    d,
                    json!({"command":"applyLauncher","updateId":first["updateId"]})
                )
                .await
                .is_err()
            );
            assert_eq!(
                call(
                    d,
                    json!({"command":"applyLauncher","updateId":offer["updateId"]})
                )
                .await
                .unwrap(),
                "simulated"
            );
            assert_eq!(library_fingerprint(d, &profile).await, fingerprint);
            fs::write(profile.join("handoff.sha256"), fingerprint).unwrap();
            return;
        }
        "pause" => {
            let q1 = preview(d, SCORE, "install", json!({})).await.unwrap();
            let q2 = preview(d, UTILITY, "install", json!({})).await.unwrap();
            let controls = async {
                for _ in 0..80 {
                    tokio::time::sleep(std::time::Duration::from_millis(35)).await;
                    let snap = call(d, json!({"command":"snapshot"})).await.unwrap();
                    let ops = snap["operations"].as_array().unwrap();
                    if ops.len() == 2 && ops.iter().all(|o| o["bytes"].as_u64().unwrap_or(0) > 0) {
                        let offer = call(d, json!({"command":"checkLauncher"})).await.unwrap();
                        let blocked = call(
                            d,
                            json!({"command":"applyLauncher","updateId":offer["updateId"]}),
                        )
                        .await
                        .unwrap_err();
                        assert!(matches!(blocked.code, crate::protocol::Code::Busy));
                        for op in ops {
                            call(d,json!({"command":"control","operationId":op["id"],"action":if op["productId"]==SCORE{"pause"}else{"cancel"}})).await.unwrap();
                        }
                        return;
                    }
                }
                panic!("missing download progress")
            };
            let _ = tokio::join!(submit(d, &q1), submit(d, &q2), controls);
            assert!(!bin(&profile, "Score").exists() && !bin(&profile, "Utility").exists());
            let records = call(d, json!({"command":"snapshot"})).await.unwrap();
            let offer = call(d, json!({"command":"checkLauncher"})).await.unwrap();
            let applied = call(
                d,
                json!({"command":"applyLauncher","updateId":offer["updateId"]}),
            )
            .await
            .unwrap();
            assert_eq!(applied, "simulated");
            fs::write(
                profile.join("paused-operations.json"),
                serde_json::to_vec(&records["operations"]).unwrap(),
            )
            .unwrap();
            return;
        }
        "resume" => {
            let snap = call(d, json!({"command":"snapshot"})).await.unwrap();
            let before: Value =
                serde_json::from_slice(&fs::read(profile.join("paused-operations.json")).unwrap())
                    .unwrap();
            assert_eq!(snap["operations"], before);
            assert!(
                call(d, json!({"command":"checkLauncher"}))
                    .await
                    .unwrap()
                    .is_null()
            );
            let ops = snap["operations"].as_array().unwrap();
            let paused = ops.iter().find(|op| op["phase"] == "paused").unwrap();
            call(
                d,
                json!({"command":"control","operationId":paused["id"],"action":"resume"}),
            )
            .await
            .unwrap();
            assert!(bin(&profile, "Score").is_file() && !bin(&profile, "Utility").exists());
            return;
        }
        "parts" => {
            call(d, json!({"command":"openLibrary"})).await.unwrap();
            assert!(
                serde_json::from_value::<crate::protocol::Request>(
                    json!({"command":"openLibrary","path":"Alternate"})
                )
                .is_err()
            );
            let folder = |component: &str| json!({"command":"openFolder","productId":GAIN,"componentId":component});
            assert!(call(d, folder("vst3")).await.is_err());
            assert!(
                preview(d, GAIN, "install", json!({"scope":"system"}))
                    .await
                    .is_err()
            );
            let shadow = profile.join("Alternate/Plugins/Other.vst3");
            fs::create_dir(&shadow).unwrap();
            assert!(preview(d, GAIN, "install", json!({})).await.is_err());
            fs::remove_dir(shadow).unwrap();
            let selection = json!({"components":["vst3","presets"]});
            let q = preview(d, GAIN, "install", selection.clone())
                .await
                .unwrap();
            assert_eq!(q["components"], json!(["vst3", "presets"]));
            assert_eq!(q["elevation"], false);
            submit(d, &q).await.unwrap();
            assert!(profile.join("Library/Plugins/Gain.vst3").is_dir());
            assert!(presets.join("Half.json").is_file());
            call(d, folder("vst3")).await.unwrap();
            call(d, folder("presets")).await.unwrap();
            assert!(call(d, folder("docs")).await.is_err());
            assert!(call(d, folder("unknown")).await.is_err());
            #[cfg(unix)]
            {
                let moved = presets.with_extension("away");
                fs::rename(&presets, &moved).unwrap();
                std::os::unix::fs::symlink(&moved, &presets).unwrap();
                let denied = call(d, folder("presets")).await.is_err();
                fs::remove_file(&presets).unwrap();
                fs::rename(&moved, &presets).unwrap();
                assert!(denied);
            }
            fs::write(&personal, "personal").unwrap();
            assert!(!bin(&profile, "Gain").exists());
            let docs = profile.join("Library/Content/Gain-docs");
            change(
                d,
                GAIN,
                "components",
                json!({"components":["presets","docs"]}),
            )
            .await;
            assert!(docs.join("Guide.txt").is_file());
            change(d, GAIN, "components", selection).await;
            assert!(!docs.exists());
            change(
                d,
                GAIN,
                "components",
                json!({"components":["presets","portable"]}),
            )
            .await;
            call(
                d,
                json!({"command":"launch","productId":GAIN,"componentId":"portable"}),
            )
            .await
            .unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            change(d, GAIN, "components", json!({"components":["presets"]})).await;
            assert!(!bin(&profile, "Gain").exists());
            assert_eq!(item(d, GAIN).await["installed"], "1.0.0");
            for id in [SCORE, UTILITY] {
                change(d, id, "install", json!({})).await;
            }
            pref(d, SCORE, json!({"type":"automatic","value":true})).await;
            pref(d, GAIN, json!({"type":"pinCurrent"})).await;
        }
        "two" => {
            assert_eq!(item(d, SCORE).await["installed"], "2.0.0");
            for id in [GAIN, UTILITY] {
                assert_eq!(item(d, id).await["installed"], "1.0.0");
            }
            let stale = preview(d, UTILITY, "update", json!({})).await.unwrap();
            pref(d, UTILITY, json!({"type":"favorite","value":true})).await;
            assert!(submit(d, &stale).await.is_err());
            pref(d, GAIN, json!({"type":"unpin"})).await;
            let marker = profile.join("fixture-gain.busy");
            fs::write(&marker, "host").unwrap();
            let q = preview(d, GAIN, "update", json!({})).await.unwrap();
            let op = submit(d, &q).await.unwrap();
            for (state, reason) in [
                ("host", "simulated music app is using Gain"),
                ("scanner", "scanner"),
                ("unknown", "verify"),
            ] {
                if state != "host" {
                    fs::write(&marker, state).unwrap();
                    assert_eq!(
                        call(
                            d,
                            json!({"command":"control","operationId":op,"action":"retry"})
                        )
                        .await
                        .unwrap(),
                        op
                    );
                }
                let snap = call(d, json!({"command":"snapshot"})).await.unwrap();
                let row = snap["operations"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|v| v["id"] == op)
                    .unwrap();
                assert_eq!(row["phase"], "waiting");
                assert!(row["guidance"].as_str().unwrap().contains(reason), "{row}");
                assert_eq!(row["bytes"], 0);
                assert_eq!(item(d, GAIN).await["installed"], "1.0.0");
                assert_eq!(item(d, UTILITY).await["health"], "ready");
            }
            fs::remove_file(marker).unwrap();
            call(
                d,
                json!({"command":"control","operationId":op,"action":"retry"}),
            )
            .await
            .unwrap();
            change(d, UTILITY, "update", json!({})).await;
        }
        "three" => {
            for id in [GAIN, UTILITY] {
                assert_eq!(item(d, id).await["installed"], "2.0.0");
                change(d, id, "update", json!({})).await;
            }
            assert!(!bin(&profile, "Gain").exists());
            assert_eq!(item(d, SCORE).await["backup"], "2.0.0");
            change(d, UTILITY, "restore", json!({"releaseId":201})).await;
            assert_eq!(item(d, UTILITY).await["pin"], "1.0.0");
            assert_eq!(item(d, UTILITY).await["backup"], "3.0.0");
        }
        "rollback" => {
            let db = rusqlite::Connection::open(profile.join("library.db")).unwrap();
            let lookup = "SELECT generation FROM backups WHERE product='fixture-gain'";
            let generation: String = db.query_row(lookup, [], |r| r.get(0)).unwrap();
            let token: String = db
                .query_row(
                    "SELECT token FROM saved_archives WHERE generation=? AND component='presets'",
                    [&generation],
                    |r| r.get(0),
                )
                .unwrap();
            let path = profile
                .join("library.payloads")
                .join(format!("{token}.part"));
            let original = fs::read(&path).unwrap();
            let live = profile.join("Library/Plugins/Gain.vst3");
            let before = manager::transaction::observe(&live).unwrap().unwrap();
            let stale = preview(d, GAIN, "restore", json!({})).await.unwrap();
            fs::write(&path, vec![0u8; original.len()]).unwrap();
            assert!(submit(d, &stale).await.is_err());
            assert_eq!(
                manager::transaction::observe(&live).unwrap().unwrap(),
                before
            );
            assert_eq!(item(d, GAIN).await["installed"], "3.0.0");
            assert_eq!(fs::read(&personal).unwrap(), b"personal");
            assert!(preview(d, GAIN, "restore", json!({})).await.is_err());
            assert!(item(d, GAIN).await["backup"].is_null());
            fs::write(&path, original).unwrap();
            drop(db);

            for (version, other) in [("2.0.0", "3.0.0"), ("3.0.0", "2.0.0")] {
                change(d, GAIN, "restore", json!({})).await;
                let p = item(d, GAIN).await;
                assert_eq!(p["installed"], version);
                assert_eq!(p["pin"], version);
                assert_eq!(p["backup"], other);
                verify(d, GAIN).await;
                assert_eq!(item(d, GAIN).await["health"], "ready");
                assert_eq!(fs::read(&personal).unwrap(), b"personal");
            }
            assert!(
                preview(d, GAIN, "restore", json!({"releaseId":301}))
                    .await
                    .is_err()
            );
        }
        "damage" => {
            for id in [UTILITY, GAIN, SCORE] {
                let path = match id {
                    UTILITY => bin(&profile, "Utility"),
                    GAIN => presets.join("Half.json"),
                    _ => bin(&profile, "Score"),
                };
                if id == UTILITY {
                    fs::remove_file(&path).unwrap()
                } else {
                    fs::write(&path, "damaged").unwrap()
                }
                verify(d, id).await;
                assert_eq!(item(d, id).await["health"], "damaged");
                if id == SCORE {
                    assert!(preview(d, id, "repair", json!({})).await.is_err());
                    continue;
                }
                change(d, id, "repair", json!({})).await;
                assert_eq!(item(d, id).await["health"], "ready");
            }
        }
        "interrupt" => {
            let quote = preview(d, SCORE, "restore", json!({})).await.unwrap();
            assert!(submit(d, &quote).await.is_err());
            assert_eq!(item(d, SCORE).await["health"], "recovering");
            assert_eq!(item(d, UTILITY).await["health"], "ready");
            let probe = std::process::Command::new(bin(&profile, "Utility"))
                .output()
                .unwrap();
            assert!(
                probe.status.success() && String::from_utf8_lossy(&probe.stdout).contains("1.0.0")
            );
            assert_eq!(item(d, SCORE).await["backup"], "2.0.0");
        }
        "rescue" => {
            let snap = call(d, json!({"command":"snapshot"})).await.unwrap();
            let op = snap["operations"]
                .as_array()
                .unwrap()
                .iter()
                .find(|op| op["phase"] == "recovering")
                .unwrap();
            assert_eq!(op["actions"], json!(["retry"]));
            let offer = call(d, json!({"command":"checkLauncher"})).await.unwrap();
            let blocked = call(
                d,
                json!({"command":"applyLauncher","updateId":offer["updateId"]}),
            )
            .await
            .unwrap_err();
            assert!(matches!(blocked.code, crate::protocol::Code::Busy));
            let retry = json!({"command":"control","operationId":op["id"],"action":"retry"});
            assert!(call(d, retry.clone()).await.is_err());
            fs::remove_file(profile.join("fixture-score.busy")).unwrap();
            call(d, retry.clone()).await.unwrap();
            assert_eq!(item(d, SCORE).await["health"], "damaged");
            assert_eq!(fs::read(bin(&profile, "Score")).unwrap(), b"damaged");

            // A second retry must reuse this operation after the interrupted
            // journal has been completely reversed.
            assert_eq!(call(d, retry).await.unwrap(), op["id"]);
            let db = rusqlite::Connection::open(profile.join("library.db")).unwrap();
            let reversed:i64=db.query_row("SELECT reversed_steps FROM prior_attempts WHERE operation=? AND phase='failed'",[op["id"].as_str().unwrap()],|r|r.get(0)).unwrap();
            assert!(reversed > 0);
            let p = item(d, SCORE).await;
            assert_eq!(p["installed"], "2.0.0");
            assert_eq!(p["backup"], "2.0.0");
            assert_eq!(p["pin"], "2.0.0");
            assert_eq!(p["automatic"], true);
            for id in [UTILITY, GAIN] {
                let _cancelled = preview(d, id, "uninstall", json!({})).await.unwrap();
                assert!(item(d, id).await["installed"].is_string());
                change(d, id, "uninstall", json!({})).await;
            }
        }
        "cleanup" => {
            let binary = bin(&profile, "Score");
            let game_data = profile.join("Library/.Score.state");
            fs::write(&game_data, b"1337").unwrap();
            fs::remove_file(&binary).unwrap();
            verify(d, SCORE).await;
            change(d, SCORE, "repair", json!({})).await;
            assert_eq!(item(d, SCORE).await["installed"], "2.0.0");
            assert_eq!(fs::read(&game_data).unwrap(), b"1337");
            let launch = std::process::Command::new(&binary).output().unwrap();
            assert!(launch.status.success());
            assert_eq!(fs::read(&game_data).unwrap(), b"1338");
            let removal = preview(d, SCORE, "uninstall", json!({})).await.unwrap();
            assert_eq!(removal["bytes"], 0);
            assert_eq!(removal["backup"], "2.0.0");
            submit(d, &removal).await.unwrap();
            assert!(!binary.exists());
            assert_eq!(fs::read(game_data).unwrap(), b"1338");
            assert_eq!(item(d, SCORE).await["automatic"], true);
        }
        "settled" => {
            for id in [GAIN, UTILITY] {
                let p = item(d, id).await;
                assert!(p["installed"].is_null() && p["backup"].is_null() && p["pin"].is_null());
            }
            assert_eq!(item(d, UTILITY).await["favorite"], true);
            assert!(!presets.join("Half.json").exists());
            assert!(!profile.join("Library/Plugins/Gain.vst3").exists());
            assert_eq!(item(d, SCORE).await["pin"], "2.0.0");
            let path = bin(&profile, "Score");
            fs::write(&path, "damaged again").unwrap();
            verify(d, SCORE).await;
            change(d, SCORE, "restore", json!({})).await;
            assert_eq!(item(d, SCORE).await["health"], "ready");
        }
        _ => panic!("unknown phase"),
    }
    assert_eq!(fs::read(&personal).unwrap(), b"personal");
    println!("Passed {phase} in disposable profile");
}

#[tokio::test]
#[ignore = "requires synthetic launcher vectors"]
async fn updater_rehearsal() {
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().canonicalize().unwrap();
    let d = Desktop::open(profile.clone()).unwrap();
    let check = json!({"command":"checkLauncher"});
    let offer = call(&d, check.clone()).await.unwrap();
    assert_eq!(offer["version"], "0.2.0");
    let apply = json!({"command":"applyLauncher","updateId":offer["updateId"]});
    assert!(
        call(
            &d,
            json!({"command":"applyLauncher","updateId":Uuid::new_v4()})
        )
        .await
        .is_err()
    );
    call(&d, apply).await.unwrap();
    drop(d);
    let d = Desktop::open(profile).unwrap();
    assert!(call(&d, check).await.unwrap().is_null());
}

// Include preferences, component selections, queue, paths, active files,
// personal neighbors and every retained payload. Persist only a digest.
async fn library_fingerprint(d: &Desktop, profile: &Path) -> String {
    let snapshot = call(d, json!({"command":"snapshot"})).await.unwrap();
    let trees = ["Library", "Alternate", "library.payloads"].map(|name| {
        manager::transaction::observe(&profile.join(name))
            .unwrap()
            .unwrap()
    });
    catalog::sha(&serde_json::to_vec(&(snapshot, trees)).unwrap())
}

#[tokio::test]
#[ignore = "tests/fixtures/stress.ts supplies a private profile and loopback service"]
async fn regression_cycle() {
    let id = std::env::var("MG_REGRESSION_ID")
        .unwrap()
        .parse::<Uuid>()
        .unwrap();
    let profile = std::env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("mg-regression-{id}"));
    let phase = std::env::var("MG_PHASE").unwrap();
    let desktop = Desktop::open(profile.clone()).unwrap();
    let d = &desktop;
    call(d, json!({"command":"refresh"})).await.unwrap();
    let folder = profile.join("Library");
    let personal = folder.join("personal.txt");
    let version = match phase.as_str() {
        "install" => 1,
        "interrupted" | "retry" => 2,
        "upgrade" => 3,
        _ => panic!("unknown regression phase"),
    };
    let action = if version == 1 { "install" } else { "update" };
    if version == 1 {
        fs::write(&personal, b"keep me").unwrap();
    }
    assert_eq!(fs::read(&personal).unwrap(), b"keep me");
    if phase == "interrupted" {
        // Neither a disappearing root nor a change of available space may consume a stale preview.
        let before = fs::read(bin(&profile, "Score")).unwrap();
        let q = preview(d, SCORE, action, json!({})).await.unwrap();
        let peak = q["peak"].as_u64().unwrap();
        d.limit_space(Some(peak - 1)).await;
        assert!(matches!(
            preview(d, SCORE, action, json!({})).await.unwrap_err().code,
            crate::protocol::Code::InsufficientSpace
        ));
        assert!(submit(d, &q).await.is_err());
        d.limit_space(Some(peak)).await;
        let q = preview(d, SCORE, action, json!({})).await.unwrap();
        d.limit_space(None).await;
        let missing = profile.join("offline-root");
        fs::rename(&folder, &missing).unwrap();
        assert!(submit(d, &q).await.is_err());
        assert!(preview(d, SCORE, action, json!({})).await.is_err());
        assert!(!folder.exists());
        fs::rename(&missing, &folder).unwrap();
        let snapshot = call(d, json!({"command":"snapshot"})).await.unwrap();
        assert_eq!(snapshot["operations"].as_array().unwrap().len(), 3);
        let q = preview(d, SCORE, action, json!({})).await.unwrap();
        assert!(submit(d, &q).await.is_err());
        assert_eq!(fs::read(bin(&profile, "Score")).unwrap(), before);
        assert_eq!(item(d, SCORE).await["installed"], "1.0.0");
        assert_eq!(fs::read(&personal).unwrap(), b"keep me");
        println!("REGRESSION verified {phase}");
        return;
    }
    let score = async {
        if phase == "retry" {
            let state = call(d, json!({"command":"snapshot"})).await.unwrap();
            let op = state["operations"]
                .as_array()
                .unwrap()
                .iter()
                .find(|op| op["productId"] == SCORE && op["phase"] == "failed")
                .unwrap();
            let receipt = call(
                d,
                json!({"command":"control","operationId":op["id"],"action":"retry"}),
            )
            .await
            .unwrap();
            assert_eq!(receipt, op["id"]);
        } else {
            change(d, SCORE, action, json!({})).await;
        }
    };
    let parts = if version == 1 {
        json!({"components":["vst3","presets"]})
    } else {
        json!({})
    };
    tokio::join!(
        score,
        change(d, UTILITY, action, json!({})),
        change(d, GAIN, action, parts)
    );
    let state = call(d, json!({"command":"snapshot"})).await.unwrap();
    let operations = state["operations"].as_array().unwrap();
    assert_eq!(operations.len(), version * 3);
    assert!(operations.iter().all(|op| op["phase"] == "complete"));
    for product in [SCORE, UTILITY, GAIN] {
        verify(d, product).await;
        let p = item(d, product).await;
        assert_eq!(p["installed"], format!("{version}.0.0"));
        assert_eq!(p["health"], "ready");
        if version > 1 {
            assert_eq!(p["backup"], format!("{}.0.0", version - 1));
        }
    }
    assert_eq!(fs::read(&personal).unwrap(), b"keep me");
    println!("REGRESSION verified {phase}");
}

// Measure the long-lived fixture command process, excluding the webview and Cargo.
fn resident_bytes() -> u64 {
    use std::process::Command;
    let pid = std::process::id();
    #[cfg(windows)]
    let sample = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!("(Get-Process -Id {pid}).WorkingSet64"),
        ])
        .output()
        .unwrap();
    #[cfg(not(windows))]
    let sample = Command::new("/bin/ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    assert!(sample.status.success());
    let n = std::str::from_utf8(&sample.stdout)
        .unwrap()
        .trim()
        .parse::<u64>()
        .unwrap();
    assert!(n > 0);
    if cfg!(windows) { n } else { n * 1024 }
}

fn disk_bytes(dir: &Path) -> u64 {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let ty = entry.file_type().unwrap();
            if ty.is_dir() {
                disk_bytes(&entry.path())
            } else {
                assert!(ty.is_file());
                entry.metadata().unwrap().len()
            }
        })
        .sum()
}

#[tokio::test]
#[ignore = "tests/fixtures/soak.ts supplies version two and a disposable profile"]
async fn repeated_lifecycle() {
    let rig = tempfile::Builder::new()
        .prefix("mg-soak-")
        .tempdir()
        .unwrap();
    let profile = rig.path().canonicalize().unwrap();
    let d = Desktop::open(profile.clone()).unwrap();
    call(&d, json!({"command":"refresh"})).await.unwrap();
    let library = profile.join("Library");
    let personal = library.join("notes.txt");
    fs::write(&personal, b"preserve").unwrap();
    let baseline = manager::transaction::observe(&library).unwrap();
    pref(&d, UTILITY, json!({"type":"favorite","value":true})).await;
    let db = rusqlite::Connection::open_with_flags(
        profile.join("library.db"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let mut peak = disk_bytes(&profile);
    let start = std::time::Instant::now();
    let cycles = match std::env::var("MG_SOAK_CYCLES").as_deref() {
        Ok("120") => 120,
        _ => 24,
    };
    for cycle in 1..=cycles {
        change(&d, UTILITY, "install", json!({})).await;
        assert_eq!(item(&d, UTILITY).await["installed"], "2.0.0");
        change(&d, UTILITY, "restore", json!({"releaseId":201})).await;
        assert_eq!(item(&d, UTILITY).await["pin"], "1.0.0");
        pref(&d, UTILITY, json!({"type":"unpin"})).await;
        change(&d, UTILITY, "update", json!({})).await;
        let updated = item(&d, UTILITY).await;
        assert_eq!(updated["installed"], "2.0.0");
        assert_eq!(updated["backup"], "1.0.0");
        peak = peak.max(disk_bytes(&profile));
        change(&d, UTILITY, "restore", json!({})).await;
        verify(&d, UTILITY).await;
        let restored = item(&d, UTILITY).await;
        assert_eq!(restored["installed"], "1.0.0");
        assert_eq!(restored["health"], "ready");
        change(&d, UTILITY, "uninstall", json!({})).await;
        let removed = item(&d, UTILITY).await;
        assert!(
            removed["installed"].is_null()
                && removed["backup"].is_null()
                && removed["pin"].is_null()
        );
        assert_eq!(removed["favorite"], true);
        assert_eq!(fs::read(&personal).unwrap(), b"preserve");
        assert_eq!(
            manager::transaction::observe(&library).unwrap(),
            baseline,
            "Library changed after cycle {cycle}"
        );
        assert_eq!(
            fs::read_dir(profile.join("library.payloads"))
                .unwrap()
                .count(),
            0
        );
        for table in [
            "installations",
            "backups",
            "active_ownership",
            "generations",
            "payloads",
            "transfers",
        ] {
            let count: i64 = db
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(count, 0, "{table} cycle {cycle}");
        }
        let count: i64 = db
            .query_row(
                "SELECT count(*) FROM operations WHERE phase='complete'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, cycle * 5);
        let disk = disk_bytes(&profile);
        peak = peak.max(disk);
        if cycle == 1 || cycle % 4 == 0 {
            let database = fs::metadata(profile.join("library.db")).unwrap().len();
            let mut sidecars = 0;
            for suffix in ["-wal", "-shm", "-journal"] {
                let file = profile.join(format!("library.db{suffix}"));
                if file.try_exists().unwrap() {
                    sidecars += file.metadata().unwrap().len();
                }
            }
            println!(
                "SOAK {cycle} {} {disk} {peak} {} {database} {sidecars}",
                resident_bytes(),
                start.elapsed().as_millis()
            );
        }
    }
    drop(db);
    drop(d);
    let reopened = Desktop::open(profile.clone()).unwrap();
    assert!(item(&reopened, UTILITY).await["installed"].is_null());
    assert_eq!(item(&reopened, UTILITY).await["favorite"], true);
    drop(reopened);
    rig.close().unwrap();
    assert!(!profile.exists());
    println!("SOAK verified cleanup");
}

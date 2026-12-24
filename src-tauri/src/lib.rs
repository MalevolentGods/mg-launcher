#[cfg(not(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")
)))]
compile_error!("MG Launcher requires Apple Silicon macOS or Windows x64 MSVC");

#[cfg(any(feature = "fixtures", feature = "preview", test))]
mod catalog_view;
#[cfg(feature = "fixtures")]
pub mod commands;
#[cfg(feature = "fixtures")]
pub mod fixtures;
#[cfg(feature = "fixtures")]
mod updater;
#[cfg(all(feature = "preview", feature = "fixtures"))]
compile_error!("Preview and test profiles must be separate");
#[cfg(feature = "preview")]
mod preview;

pub fn run() {
    #[cfg(feature = "desktop-test")]
    review::mark("entry");
    #[cfg(target_os = "windows")]
    assert!(
        windows_version::OsVersion::current().build >= 22000,
        "MG Launcher requires Windows 11 or later"
    );
    let context = tauri::generate_context!();
    #[cfg(feature = "preview")]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--version")) {
        println!("{}", context.package_info().version);
        return;
    }
    let builder = tauri::Builder::default();
    #[cfg(feature = "fixtures")]
    let builder = builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::library::dispatch,
            commands::library::subscribe
        ]);
    #[cfg(feature = "preview")]
    let builder = builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            preview::dispatch,
            preview::subscribe
        ]);
    builder
        .setup(|app| {
            #[cfg(feature = "desktop-test")]
            review::mark("setup");
            let config = &app.config().app.windows[0];
            let builder = tauri::WebviewWindowBuilder::from_config(app, config)?
                .on_navigation(local)
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny);
            #[cfg(feature = "fixtures")]
            let builder = {
                use tauri::Manager;
                let profile = fixtures::Profile::new(&app.config().identifier)?;
                let desktop = commands::library::Desktop::open(profile.root().to_owned())?;
                app.manage(desktop.with_updater(updater::client(app.handle())?));
                // Only supervised fixtures receive a mid-session catalog change.
                if let Ok(scenario @ ("gain" | "score" | "utility" | "recovery")) =
                    std::env::var("MG_SMOKE_SESSION").as_deref()
                {
                    let gain = scenario == "gain";
                    let handle = app.handle().clone();
                    let marker = profile.root().join(if gain {
                        "fixture-gain.busy"
                    } else {
                        "smoke-update"
                    });
                    tauri::async_runtime::spawn(async move {
                        let tick = std::time::Duration::from_millis(200);
                        while !marker.is_file() {
                            tokio::time::sleep(tick).await;
                        }
                        let desktop = handle.state::<commands::library::Desktop>();
                        let _ = desktop.handle(protocol::Request::Refresh {}).await;
                        if !gain {
                            return;
                        }
                        while marker.is_file() {
                            tokio::time::sleep(tick).await;
                        }
                        let _ = desktop.gain_host_released().await;
                    });
                }
                builder.title(fixtures::TITLE)
            };
            // Only the separate debug exercise binary drives the rendered UI.
            #[cfg(feature = "desktop-test")]
            let builder = {
                use tauri::Manager;
                review::mark("profile");
                let phase = std::env::var("MG_DESKTOP_PHASE")?;
                let builder = if matches!(phase.as_str(), "walk" | "score" | "utility" | "recovery")
                {
                    builder.visible(false).focused(false)
                } else if phase == "review-small" {
                    builder.inner_size(800., 560.)
                } else {
                    builder
                };
                let driver = include_str!("../../tests/fixtures/desktop-driver.js");
                builder
                    .initialization_script(format!(
                        "window.mgPhase={};\n{driver}",
                        serde_json::to_string(&phase)?
                    ))
                    .on_document_title_changed(|window, title| {
                        if let Some(result) = title.strip_prefix("MGTEST ") {
                            if let Some(name) = result.strip_prefix("SHOT ") {
                                review::snapshot(window, name);
                                return;
                            }
                            if matches!(result, "READY warm" | "READY populated") {
                                review::mark("ready");
                            }
                            println!("Desktop {result}");
                            if result.starts_with("READY ") {
                                return;
                            }
                            #[cfg(windows)]
                            println!("PeakWorkingSetBytes {}", peak_working_set());
                            window.app_handle().exit(if result.starts_with("PASS") {
                                0
                            } else {
                                1
                            });
                        }
                    })
            };
            #[cfg(all(feature = "desktop-test", windows))]
            let builder = builder.visible(false).focused(false);
            #[cfg(feature = "preview")]
            let builder = {
                use tauri::Manager;
                app.manage(std::sync::Arc::new(
                    preview::Library::new(app.path().app_local_data_dir()?.join("developer-v1"))
                        .map_err(std::io::Error::other)?,
                ));
                builder
            };
            builder.build()?;
            #[cfg(feature = "desktop-test")]
            review::mark("window");
            Ok(())
        })
        .run(context)
        .expect("Unable to start MG Launcher");
}
fn local(url: &tauri::Url) -> bool {
    if !url.username().is_empty()
        || url.password().is_some()
        || !matches!(url.path(), "/" | "/index.html")
    {
        return false;
    }
    let origin = (url.scheme(), url.host_str(), url.port());
    matches!(
        origin,
        ("tauri", Some("localhost"), None) | ("http", Some("tauri.localhost"), None)
    ) || (cfg!(all(debug_assertions, not(feature = "custom-protocol")))
        && origin == ("http", Some("127.0.0.1"), Some(1420)))
}
#[test]
fn rejects_navigation() {
    for url in [
        "https://example.org",
        "http://tauri.localhost.example.org",
        "file:///etc/hosts",
        "tauri://localhost/script.js",
        "http://a@tauri.localhost",
    ] {
        assert!(!local(&url.parse().unwrap()))
    }
    assert!(local(&"tauri://localhost/".parse().unwrap()))
}
pub mod protocol;
#[cfg(feature = "desktop-test")]
mod review;

#[cfg(all(windows, feature = "desktop-test"))]
fn peak_working_set() -> usize {
    use windows_sys::Win32::System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };
    let mut counters = PROCESS_MEMORY_COUNTERS::default();
    counters.cb = std::mem::size_of_val(&counters) as u32;
    // SAFETY: the pseudo-handle refers to this process and the buffer
    // remains writable for the full byte count for the duration of the call.
    let ok =
        unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &raw mut counters, counters.cb) };
    if ok == 0 {
        return 0;
    }
    counters.PeakWorkingSetSize
}

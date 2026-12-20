#[cfg(not(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")
)))]
compile_error!("MG Launcher requires Apple Silicon macOS or Windows x64 MSVC");

#[cfg(feature = "fixtures")]
pub mod commands;
#[cfg(feature = "fixtures")]
pub mod fixtures;
pub fn run() {
    #[cfg(target_os = "windows")]
    assert!(
        windows_version::OsVersion::current().build >= 22000,
        "MG Launcher requires Windows 11 or later"
    );
    let builder = tauri::Builder::default();
    #[cfg(feature = "fixtures")]
    let builder = builder.invoke_handler(tauri::generate_handler![
        commands::library::dispatch,
        commands::library::subscribe
    ]);
    builder
        .setup(|app| {
            let config = &app.config().app.windows[0];
            let builder = tauri::WebviewWindowBuilder::from_config(app, config)?
                .on_navigation(local)
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny);
            #[cfg(feature = "fixtures")]
            let builder = {
                use tauri::Manager;
                let profile = fixtures::Profile::new(&app.config().identifier)?;
                app.manage(commands::library::Desktop::open(profile.root().to_owned())?);
                builder.title(fixtures::TITLE)
            };
            builder.build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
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

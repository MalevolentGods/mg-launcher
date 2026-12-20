fn main() {
    let manifest = tauri_build::AppManifest::new().commands(&["dispatch", "subscribe"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("invalid desktop permissions");
}

//! Fixed, debug-only snapshots of our own test WebView.
use tauri::WebviewWindow;

// Monotonic milestones in the test binary only. The parent independently
// times process spawn through the ready signal, including OS launch cost.
static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
pub fn mark(stage: &str) {
    let start = START.get_or_init(std::time::Instant::now);
    if matches!(
        std::env::var("MG_DESKTOP_PHASE").as_deref(),
        Ok("warm" | "populated")
    ) {
        println!("MGSTART {stage} {}", start.elapsed().as_micros());
    }
}
pub fn capturing() -> bool {
    matches!(
        std::env::var("MG_DESKTOP_PHASE").as_deref(),
        Ok("review" | "review-small")
    )
}
pub fn snapshot(window: WebviewWindow, name: &str) {
    if !matches!(
        name,
        "discover"
            | "library"
            | "install"
            | "components"
            | "settings"
            | "active"
            | "downloads"
            | "failed"
            | "installed"
            | "locations"
            | "updates"
            | "batch"
            | "history"
            | "updated"
            | "empty"
            | "partial"
            | "pinned"
            | "rollback"
            | "uninstall"
            | "damaged"
            | "repair"
            | "repaired"
            | "recovery"
            | "recovered"
            | "offline"
            | "update"
    ) {
        return;
    }
    let tag = name.to_owned();
    let next = window.clone();
    let done = move |data: String| {
        println!("MGSHOT {tag} {data}");
        let _ = next.eval("window.mgCaptured=true");
    };
    window
        .with_webview(move |view| {
            #[cfg(target_os = "macos")]
            {
                use base64::{Engine, engine::general_purpose::STANDARD};
                use objc2_web_kit::WKWebView;
                // SAFETY: with_webview supplies the app-owned WKWebView on the main thread.
                let wk = unsafe { &*view.inner().cast::<WKWebView>() };
                let callback = block2::RcBlock::new(
                    move |image: *mut objc2_app_kit::NSImage, _error: *mut _| {
                        // SAFETY: WebKit retains the snapshot for the callback duration.
                        let bytes =
                            unsafe { image.as_ref() }.and_then(|img| img.TIFFRepresentation());
                        done(
                            bytes
                                .map(|data| STANDARD.encode(data.to_vec()))
                                .unwrap_or_default(),
                        );
                    },
                );
                // SAFETY: WebKit copies the completion block before returning.
                unsafe { wk.takeSnapshotWithConfiguration_completionHandler(None, &callback) };
            }
            #[cfg(windows)]
            {
                use webview2_com::CallDevToolsProtocolMethodCompletedHandler as Handler;
                use windows::core::w;
                let handler = Handler::create(Box::new(move |status, json| {
                    status?;
                    let parsed =
                        serde_json::from_str::<serde_json::Value>(&json).unwrap_or_default();
                    done(parsed["data"].as_str().unwrap_or_default().to_owned());
                    Ok(())
                }));
                // SAFETY: access only the test window's controller on the UI thread.
                unsafe {
                    view.controller()
                        .CoreWebView2()
                        .unwrap()
                        .CallDevToolsProtocolMethod(
                            w!("Page.captureScreenshot"),
                            w!("{}"),
                            &handler,
                        )
                        .unwrap();
                }
            }
        })
        .unwrap();
}

//! MG Launcher native provider module.
pub mod download;
pub mod http;
pub mod pages;
pub mod resume;

// Keep the instrumented UI harness independent of the interactive catalog.
#[cfg(feature = "fixtures")]
const LOOPBACK: &str = if cfg!(feature = "desktop-test") {
    "http://127.0.0.1:1433"
} else {
    "http://127.0.0.1:1432"
};

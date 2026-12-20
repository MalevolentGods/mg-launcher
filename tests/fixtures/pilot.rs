// A test executable that persists one value beside its installation directory.
// No access to real preferences, documents or system plugin folders.
use std::{env, fs, path::PathBuf};
const PRODUCT: &str = env!("MG_PILOT");
const VERSION: &str = env!("MG_VERSION");
fn state_file() -> PathBuf {
    let path = env::current_exe().unwrap();
    let parent = path
        .ancestors()
        .nth(if cfg!(windows) { 2 } else { 4 })
        .unwrap();
    parent.join(format!(".{PRODUCT}.state"))
}
fn main() {
    let path = state_file();
    let old = fs::read_to_string(&path)
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let score = PRODUCT == "Score";
    let value = if score {
        old.saturating_add(1)
    } else {
        1 - old.min(1)
    };
    if path.symlink_metadata().is_ok_and(|m| !m.is_file()) {
        return;
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&tmp).unwrap();
    std::io::Write::write_all(&mut file, value.to_string().as_bytes()).unwrap();
    drop(file);
    fs::rename(tmp, &path).unwrap();
    println!("{PRODUCT} {VERSION} {value}");
    if env::var_os("MG_TEST_PROBE").is_some() {
        if env::var("MG_PHASE").as_deref() == Ok("offline") {
            for _ in 0..400 {
                if path.with_extension("closed").is_file() {
                    fs::File::create_new(path.with_extension("survived")).unwrap();
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(25))
            }
        }
        return;
    }
    let caption = if score {
        format!("Score · {VERSION}\nPoints collected: {value}")
    } else {
        format!("Utility · {VERSION}\nDark mode: {}", value == 1)
    };
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("/usr/bin/osascript")
            .args([
                "-e",
                "on run argv",
                "-e",
                "display dialog (item 1 of argv) buttons {\"Close\"} default button 1",
                "-e",
                "end run",
                &caption,
            ])
            .status();
    }
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(handle: usize, text: *const u16, title: *const u16, kind: u32) -> i32;
        }
        let text: Vec<_> = caption.encode_utf16().chain(Some(0)).collect();
        let title: Vec<_> = PRODUCT.encode_utf16().chain(Some(0)).collect();
        // SAFETY: both strings are terminated and stay live during the dialog.
        unsafe {
            MessageBoxW(0, text.as_ptr(), title.as_ptr(), 0);
        }
    }
}

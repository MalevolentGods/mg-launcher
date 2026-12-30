use std::{
    io,
    path::Path,
    process::{Child, Command, Stdio},
};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
pub fn launch(bundle: &Path, entry: &str) -> io::Result<Child> {
    prepare_launch(bundle, entry, None)?.spawn()
}

fn configure(child: &mut Command, connect: Option<(&str, Option<&str>)>) {
    child
        .env_remove("MG_CONNECT_INVITE")
        .env_remove("MG_CONNECT_AUTOHOST")
        .env_remove("MG_CONNECT_URL")
        .env_remove("MG_CONNECT_GRANT");
    if let Some((url, grant)) = connect {
        child.env("MG_CONNECT_URL", url);
        if let Some(token) = grant {
            child.env("MG_CONNECT_GRANT", token);
        }
    }
}

#[test]
fn local_launch_clears_inherited_connect_settings() {
    let mut child = Command::new("fixture");
    let endpoint = "wss://connect.example";
    for (mode, expected) in [
        (Some((endpoint, Some("fixture"))), (true, true)),
        (None, (false, false)),
        (Some((endpoint, None)), (true, false)),
    ] {
        configure(&mut child, mode);
        let present = |name: &str| {
            child
                .get_envs()
                .any(|(key, value)| key == name && value.is_some())
        };
        assert_eq!(
            (present("MG_CONNECT_URL"), present("MG_CONNECT_GRANT")),
            expected
        );
    }
}

#[test]
fn local_child_has_no_connect_environment() {
    // Use the test executable as a portable child without mutating the parent environment.
    const PROBE: &str = "MG_TEST_LOCAL_LAUNCH_CHILD";
    if std::env::var_os(PROBE).is_some() {
        assert!(std::env::var_os("MG_CONNECT_URL").is_none());
        assert!(std::env::var_os("MG_CONNECT_GRANT").is_none());
        return;
    }
    let mut child = Command::new(std::env::current_exe().unwrap());
    child
        .args(["--exact", "launch::local_child_has_no_connect_environment"])
        .env(PROBE, "1")
        .env("MG_CONNECT_URL", "wss://connect.example")
        .env("MG_CONNECT_GRANT", "fixture");
    configure(&mut child, None);
    assert!(child.status().unwrap().success());
}

/// Prepare the checked command so callers can arbitrate cancellation immediately before spawn.
pub fn prepare_launch(
    bundle: &Path,
    entry: &str,
    connect: Option<(&str, Option<&str>)>,
) -> io::Result<Command> {
    let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
    if !bundle.is_absolute() || !catalog::build::relative(entry) {
        return Err(denied());
    }
    let base = bundle.canonicalize()?;
    let path = base.join(entry);
    if path.canonicalize()? != path || !path.symlink_metadata()?.is_file() {
        return Err(denied());
    }
    #[cfg(target_os = "macos")]
    if !entry.starts_with("Contents/MacOS/") || !base.extension().is_some_and(|ext| ext == "app") {
        return Err(denied());
    }
    #[cfg(windows)]
    if !entry.to_ascii_lowercase().ends_with(".exe") {
        return Err(denied());
    }
    ensure_idle(std::slice::from_ref(&path))?;
    let mut child = Command::new(&path);
    configure(&mut child, connect);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        child.creation_flags(0x00000200 | 0x08000000);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        child.process_group(0);
    }
    child
        .current_dir(path.parent().ok_or_else(denied)?)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(child)
}

/// Compare only against the exact pilot binaries. This does not inspect DAW
/// modules and must never authorize edits to host-discoverable plugin roots.
pub fn ensure_idle(paths: &[std::path::PathBuf]) -> io::Result<()> {
    let mut system = System::new();
    let count = system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    if count == 0
        || system
            .processes()
            .values()
            .filter_map(|p| p.exe())
            .any(|exe| {
                paths.iter().any(|path| {
                    path == exe
                        || (cfg!(windows)
                            && exe.file_name() == path.file_name()
                            && exe.canonicalize().is_ok_and(|p| p == *path))
                })
            })
    {
        return Err(io::ErrorKind::ResourceBusy.into());
    }
    Ok(())
}

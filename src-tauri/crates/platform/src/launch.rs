use std::{
    io,
    path::Path,
    process::{Child, Command, Stdio},
};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
pub fn launch(bundle: &Path, entry: &str) -> io::Result<Child> {
    launch_connected(bundle, entry, None)
}

pub fn launch_connected(
    bundle: &Path,
    entry: &str,
    connect: Option<(&str, &str)>,
) -> io::Result<Child> {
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
    child
        .env_remove("MG_CONNECT_URL")
        .env_remove("MG_CONNECT_GRANT");
    if let Some((url, grant)) = connect {
        child
            .env("MG_CONNECT_URL", url)
            .env("MG_CONNECT_GRANT", grant);
    }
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
        .stderr(Stdio::null())
        .spawn()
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

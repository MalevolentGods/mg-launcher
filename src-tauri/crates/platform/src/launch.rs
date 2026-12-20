use std::{
    io,
    path::Path,
    process::{Child, Command, Stdio},
};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
pub fn launch(bundle: &Path, entry: &str) -> io::Result<Child> {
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
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    if system.processes().values().any(|p| p.exe() == Some(&path)) {
        return Err(io::ErrorKind::ResourceBusy.into());
    }
    let mut child = Command::new(&path);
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

use object::{Architecture, BinaryFormat, Object};
use std::{io, path::Path, process::Command};
fn native(bytes: &[u8]) -> bool {
    let Ok(file) = object::File::parse(bytes) else {
        return false;
    };
    if !matches!(
        file.kind(),
        object::ObjectKind::Executable | object::ObjectKind::Dynamic
    ) {
        return false;
    }
    #[cfg(target_os = "macos")]
    return file.architecture() == Architecture::Aarch64 && file.format() == BinaryFormat::MachO;
    #[cfg(windows)]
    return file.architecture() == Architecture::X86_64 && file.format() == BinaryFormat::Pe;
}
pub fn architecture(bytes: &[u8]) -> bool {
    #[cfg(target_os = "macos")]
    {
        use object::read::macho::{FatArch, MachOFatFile32, MachOFatFile64};
        if let Ok(f) = MachOFatFile32::parse(bytes) {
            return f.arches().iter().any(|a| a.data(bytes).is_ok_and(native));
        }
        if let Ok(f) = MachOFatFile64::parse(bytes) {
            return f.arches().iter().any(|a| a.data(bytes).is_ok_and(native));
        }
    }
    native(bytes)
}
pub fn verify(bundle: &Path, entry: &str, publishers: &[String]) -> io::Result<()> {
    let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
    if !catalog::build::relative(entry) || publishers.is_empty() {
        return Err(denied());
    }
    let base = bundle.canonicalize()?;
    let binary = base.join(entry);
    let meta = binary.symlink_metadata()?;
    if !meta.is_file()
        || !binary.canonicalize()?.starts_with(&base)
        || meta.len() > 512 << 20
        || !architecture(&std::fs::read(&binary)?)
    {
        return Err(denied());
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o111 == 0 || !entry.starts_with("Contents/MacOS/") {
            return Err(denied());
        }
        let executable = Command::new("/usr/bin/plutil")
            .args(["-extract", "CFBundleExecutable", "raw", "-o", "-"])
            .arg(base.join("Contents/Info.plist"))
            .output()?;
        if !executable.status.success()
            || format!(
                "Contents/MacOS/{}",
                String::from_utf8_lossy(&executable.stdout).trim()
            ) != entry
        {
            return Err(denied());
        }
        let verify = Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(&base)
            .output()?;
        let info = Command::new("/usr/bin/codesign")
            .args(["-dv", "--verbose=4"])
            .arg(&base)
            .output()?;
        let gate = Command::new("/usr/sbin/spctl")
            .args(["--assess", "--type", "execute"])
            .arg(&base)
            .output()?;
        if !gate.status.success()
            || !verify.status.success()
            || !info.status.success()
            || !String::from_utf8_lossy(&info.stderr).lines().any(|s| {
                s.strip_prefix("TeamIdentifier=")
                    .is_some_and(|team| publishers.iter().any(|id| id == team))
            })
        {
            return Err(denied());
        }
    }
    #[cfg(windows)]
    {
        let exe = std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or_else(denied)?)
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let result=Command::new(exe).args(["-NoProfile","-NonInteractive","-Command",r#"$s=Get-AuthenticodeSignature -LiteralPath $env:MG_IMAGE; if($s.Status -ne 'Valid'){exit 1}; [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($s.SignerCertificate.RawData)).Replace('-','').ToLowerInvariant()"#]).env("MG_IMAGE",&binary).output()?;
        if !result.status.success()
            || !publishers
                .iter()
                .any(|id| id == String::from_utf8_lossy(&result.stdout).trim())
        {
            return Err(denied());
        }
    }
    Ok(())
}

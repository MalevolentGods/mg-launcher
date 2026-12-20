use std::{
    fs::{File, OpenOptions},
    io,
    path::{Path, PathBuf},
};
use uuid::Uuid;

pub struct Root {
    id: Uuid,
    base: PathBuf,
    handle: File,
    identity: (u64, u64),
}
#[cfg(unix)]
fn identity(f: &File) -> io::Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let m = f.metadata()?;
    Ok((m.dev(), m.ino()))
}
#[cfg(windows)]
fn identity(f: &File) -> io::Result<(u64, u64)> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: f pins the handle and info is writable for the entire call.
    if unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((
        info.dwVolumeSerialNumber as u64,
        (info.nFileIndexHigh as u64) << 32 | info.nFileIndexLow as u64,
    ))
}
fn open_dir(path: &Path) -> io::Result<File> {
    let reject = || io::Error::from(io::ErrorKind::PermissionDenied);
    if !path.is_absolute() || path.parent().is_none() {
        return Err(reject());
    }
    for dir in path.ancestors() {
        let meta = dir.symlink_metadata()?;
        if !meta.is_dir() || meta.is_symlink() {
            return Err(reject());
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return Err(reject());
            }
        }
    }
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.custom_flags(0x02000000 | 0x00200000);
    }
    opts.open(path)
}
impl Root {
    pub fn portable(path: &Path) -> io::Result<Self> {
        if path.symlink_metadata()?.is_symlink() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let base = path.canonicalize()?;
        let handle = open_dir(&base)?;
        let identity = identity(&handle)?;
        Ok(Self {
            id: Uuid::new_v4(),
            base,
            handle,
            identity,
        })
    }
    pub fn reconnect(id: Uuid, path: &Path, expected: (u64, u64)) -> io::Result<Self> {
        let mut r = Self::portable(path)?;
        if r.identity != expected || r.base != path {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        r.id = id;
        Ok(r)
    }
    pub fn id(&self) -> Uuid {
        self.id
    }
    pub fn identity(&self) -> (u64, u64) {
        self.identity
    }
    pub fn check(&self) -> io::Result<&Path> {
        if identity(&self.handle)? != self.identity
            || identity(&open_dir(&self.base)?)? != self.identity
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(&self.base)
    }
}

pub fn unique_file(f: &File) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if f.metadata()?.nlink() != 1 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: handle and output live through the call.
        if unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut info) } == 0
            || info.nNumberOfLinks != 1
            || info.dwFileAttributes & 0x400 != 0
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    Ok(())
}
pub fn move_exclusive(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::CString;
        let a = CString::new(from.as_os_str().as_encoded_bytes())?;
        let b = CString::new(to.as_os_str().as_encoded_bytes())?;
        // SAFETY: both C strings are live and NUL terminated.
        if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_EXCL) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW};
        let wide = |p: &Path| {
            p.as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect::<Vec<_>>()
        };
        let (a, b) = (wide(from), wide(to));
        // SAFETY: allocated wide paths are NUL terminated. Replacement is disabled.
        if unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), MOVEFILE_WRITE_THROUGH) } == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

/// Open a private database or lock without following a linked leaf.
pub fn private_file(path: &Path) -> io::Result<File> {
    let mut options = File::options();
    options.read(true).write(true);
    match path.symlink_metadata() {
        Ok(meta) if meta.is_file() => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            options.create_new(true);
        }
        _ => return Err(io::ErrorKind::PermissionDenied.into()),
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = open_unique(path, options)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(file)
}

/// Read an existing regular file without creating it or changing its permissions.
pub fn read_unique(path: &Path) -> io::Result<File> {
    if !path.symlink_metadata()?.is_file() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut options = File::options();
    options.read(true);
    open_unique(path, options)
}
fn open_unique(path: &Path, mut options: OpenOptions) -> io::Result<File> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x00200000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    unique_file(&file)?;
    Ok(file)
}

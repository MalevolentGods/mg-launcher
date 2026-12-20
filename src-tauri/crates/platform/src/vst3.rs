//! The isolated profile has one registered effect. Any other entry in its
//! simulated scan directory could shadow it, so unknown entries fail closed.
use crate::roots::Root;
use std::{io, path::Path};
pub fn isolated(root: &Root, owned: bool) -> io::Result<()> {
    let base = root.check()?;
    let tmp = std::env::temp_dir().canonicalize()?;
    let folder = base.join("Plugins");
    if !base.starts_with(&tmp)
        || folder.canonicalize()? != folder
        || folder.symlink_metadata()?.is_symlink()
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    for e in folder.read_dir()? {
        let e = e?;
        if !owned
            || e.file_name() != "Gain.vst3"
            || !e.file_type()?.is_dir()
            || e.path().canonicalize()? != e.path()
        {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
    }
    Ok(())
}
pub fn executable(bundle: &Path, b: &catalog::build::Build) -> io::Result<&'static str> {
    let entry = if cfg!(windows) {
        "Contents/x86_64-win/Gain.vst3"
    } else {
        "Contents/MacOS/Gain"
    };
    if b.target != crate::preflight::NATIVE
        || b.root_name != "Gain.vst3"
        || !b
            .class_ids
            .as_ref()
            .is_some_and(|ids| ids == &["4D47544553544741494E303030303031"])
        || !bundle.join(entry).symlink_metadata()?.is_file()
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(entry)
}

/// A disposable profile has exactly two candidate discovery locations.
/// Recheck both at each move, including during reversal after restart.
pub fn isolated_pair(profile: &Path, selected: &Root, owned: bool) -> io::Result<()> {
    let primary = selected.check()?;
    let library = profile.join("Library");
    let alternate = profile.join("Alternate");
    let other = if primary == library {
        alternate
    } else if primary == alternate {
        library
    } else {
        return Err(io::ErrorKind::PermissionDenied.into());
    };
    isolated(selected, owned)?;
    let peer = Root::portable(&other)?;
    if peer.check()? != other {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    isolated(&peer, false)
}

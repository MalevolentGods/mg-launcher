use catalog::{Invalid, Registration, Release};
use std::{fs::File, path::Path};
/// Reopen only exact advertised local fixture assets. Nothing is executed.
pub fn local(dir: &Path, reg: &Registration, r: &Release) -> Result<usize, Invalid> {
    let checked = r.listing.verify(reg)?;
    if checked.digest != r.digest || checked.version != r.version {
        return Err(Invalid);
    }
    let mut count = 0;
    for c in &checked.descriptor.components {
        for b in c
            .builds
            .iter()
            .filter(|b| b.target == platform::preflight::NATIVE)
        {
            let mut archive = tempfile::tempfile().map_err(|_| Invalid)?;
            for part in &b.parts {
                provider::pages::asset(reg, r.version, &part.asset_name).map_err(|_| Invalid)?;
                let file = dir.join(&part.asset_name);
                if !file
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_file() && m.len() == part.bytes)
                {
                    return Err(Invalid);
                }
                manager::install::write_part(
                    &mut File::open(&file).map_err(|_| Invalid)?,
                    &mut archive,
                    part,
                )
                .map_err(|_| Invalid)?;
            }
            manager::install::verify(&mut archive, b).map_err(|_| Invalid)?;
            let stage = tempfile::tempdir().map_err(|_| Invalid)?;
            let (out, _inv) =
                manager::archive::extract(&mut archive, b, stage.path()).map_err(|_| Invalid)?;
            let bundle = out.path().join(&b.root_name);
            let entry = match c.role {
                catalog::component::Role::Portable => Some(b.entry.as_deref().ok_or(Invalid)?),
                catalog::component::Role::Vst3 => {
                    Some(platform::vst3::executable(&bundle, b).map_err(|_| Invalid)?)
                }
                _ => None,
            };
            if let Some(entry) = entry {
                let path = bundle.join(entry);
                let metadata = path.symlink_metadata().map_err(|_| Invalid)?;
                if !metadata.is_file()
                    || metadata.len() > 512 << 20
                    || !platform::trust::architecture(&std::fs::read(path).map_err(|_| Invalid)?)
                {
                    return Err(Invalid);
                }
            }
            count += 1;
        }
    }
    Ok(count)
}

use catalog::{Invalid, Registration, Release};
use provider::http::{Failure, Provider, Response, Url};
use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Write},
    path::Path,
    sync::atomic::AtomicBool,
};

/// Fixture-only transport maps canonical release URLs to known files.
/// Never interpret an incoming URL as a local path.
struct Files<'a>(HashMap<Url, &'a str>, &'a Path);
impl Provider for Files<'_> {
    async fn transfer(
        &self,
        url: Url,
        limit: u64,
        _: &AtomicBool,
        sink: &mut (dyn Write + Send),
    ) -> Result<Response, Failure> {
        let file = self.1.join(self.0.get(&url).ok_or(Failure::Denied)?);
        let meta = file.symlink_metadata().map_err(|_| Failure::Missing)?;
        if !meta.is_file() || meta.len() != limit {
            return Err(Failure::Denied);
        }
        let mut reader = File::open(file).map_err(|_| Failure::Missing)?.take(limit);
        let bytes = std::io::copy(&mut reader, sink).map_err(|_| Failure::Storage)?;
        Ok(Response {
            bytes,
            status: 200,
            etag: None,
        })
    }
}
pub async fn local(dir: &Path, reg: &Registration, r: &Release) -> Result<usize, Invalid> {
    let mut files = Files(HashMap::new(), dir);
    for part in r
        .descriptor
        .components
        .iter()
        .flat_map(|c| &c.builds)
        .flat_map(|b| &b.parts)
    {
        let url = provider::pages::asset(reg, r.version, &part.asset_name).map_err(|_| Invalid)?;
        files.0.insert(url, &part.asset_name);
    }
    anonymous(&files, reg, r).await
}

/// Validate every component for this worker's platform. Repeat the same
/// checks for previously listed assets. Only the signed listing supplies
/// paths, limits and hashes. A failed read never yields partial approval.
pub async fn anonymous(
    source: &impl Provider,
    reg: &Registration,
    r: &Release,
) -> Result<usize, Invalid> {
    let cancel = AtomicBool::new(false);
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
                let url = provider::pages::asset(reg, r.version, &part.asset_name)
                    .map_err(|_| Invalid)?;
                let response = source
                    .transfer(url, part.bytes, &cancel, &mut archive)
                    .await
                    .map_err(|_| Invalid)?;
                if response.status != 200 || response.bytes != part.bytes {
                    return Err(Invalid);
                }
            }
            // Check the full archive and each ordered part before extraction.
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

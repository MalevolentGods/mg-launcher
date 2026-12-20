//! Stream the final file bytes through the inventory and the ZIP writer together.
use catalog::build::{Build, CHUNK, Part};
use manager::archive::{Entry, Inventory};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read, Seek, Write},
    path::Path,
};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};
fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}
pub fn pack(dir: &Path, output: &mut File, stem: &str, entry: Option<&str>) -> io::Result<Build> {
    let root = dir
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(invalid)?;
    if !catalog::build::safe_name(stem)
        || !catalog::build::safe_name(root)
        || dir.symlink_metadata()?.is_symlink()
    {
        return Err(invalid());
    }
    let mut pending = vec![dir.to_owned()];
    let mut files = vec![];
    while let Some(folder) = pending.pop() {
        for child in folder.read_dir()? {
            let item = child?;
            let path = item.path();
            let kind = item.file_type()?;
            if !item
                .file_name()
                .to_str()
                .is_some_and(catalog::build::safe_name)
            {
                return Err(invalid());
            }
            if kind.is_dir() {
                pending.push(path)
            } else if kind.is_file() {
                files.push(path)
            } else {
                return Err(invalid());
            }
        }
    }
    files.sort();
    if files.is_empty() || files.len() > 100_000 {
        return Err(invalid());
    }
    output.set_len(0)?;
    output.rewind()?;
    let mut zip = ZipWriter::new(&mut *output);
    let mut inv = Inventory { entries: vec![] };
    let mut size = 0u64;
    let options = SimpleFileOptions::default()
        .large_file(true)
        .compression_method(CompressionMethod::Stored);
    let mut buf = vec![0; 256 * 1024];
    for path in files {
        let rel = path
            .strip_prefix(dir)
            .map_err(|_| invalid())?
            .to_str()
            .ok_or_else(invalid)?
            .replace('\\', "/");
        let name = format!("{root}/{rel}");
        let executable = entry == Some(&rel);
        let mut f = File::open(&path)?;
        let len = f.metadata()?.len();
        let mut hash = Sha256::new();
        zip.start_file(
            format!("payload/{name}"),
            options.unix_permissions(if executable { 0o755 } else { 0o644 }),
        )?;
        let mut written = 0;
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
            zip.write_all(&buf[..n])?;
            written += n as u64;
        }
        if len != written {
            return Err(invalid());
        }
        size = size.checked_add(len).ok_or_else(invalid)?;
        inv.entries.push(Entry {
            path: name,
            kind: "file".into(),
            size: len,
            sha256: Some(format!("{:x}", hash.finalize())),
            executable,
            target: None,
        });
    }
    manager::archive::validate_paths(&inv.entries, root, cfg!(target_os = "macos"))?;
    let bytes = serde_json::to_vec(&inv)?;
    if bytes.len() > 16 << 20 {
        return Err(invalid());
    }
    zip.start_file("inventory.json", options.unix_permissions(0o644))?;
    zip.write_all(&bytes)?;
    zip.finish()?.sync_all()?;
    output.rewind()?;
    let len = output.metadata()?.len();
    let mut left = len;
    let mut parts = vec![];
    let mut archive = Sha256::new();
    while left > 0 {
        let index = parts.len() as u32;
        let bytes = left.min(CHUNK);
        let mut part = Sha256::new();
        let mut remaining = bytes;
        while remaining != 0 {
            let n = remaining.min(buf.len() as u64) as usize;
            output.read_exact(&mut buf[..n])?;
            archive.update(&buf[..n]);
            part.update(&buf[..n]);
            remaining -= n as u64;
        }
        let asset_name = if len <= CHUNK {
            format!("{stem}.zip")
        } else {
            format!("{stem}.zip.{index:03}")
        };
        parts.push(Part {
            index,
            asset_name,
            bytes,
            sha256: format!("{:x}", part.finalize()),
        });
        left -= bytes;
    }
    Ok(Build {
        target: platform::preflight::NATIVE,
        min_os: if cfg!(windows) { "11.0" } else { "14.0" }.into(),
        root_name: root.into(),
        entry: entry.map(str::to_owned),
        archive_bytes: len,
        archive_sha256: format!("{:x}", archive.finalize()),
        inventory_sha256: catalog::sha(&bytes),
        file_count: inv.entries.len() as u64,
        unpacked_bytes: size,
        parts,
        class_ids: None,
        rescan_notes: None,
    })
}

/// Produce the exact payload for a separate release signer. Signing and
/// publication are deliberately outside the file packer's authority.
pub fn descriptor(
    registration: &catalog::Registration,
    tag: &str,
    notes: &str,
    components: &[catalog::component::Component],
) -> Result<Vec<u8>, catalog::Invalid> {
    use catalog::{Invalid, Target, Version};
    let version: Version = tag.strip_prefix('v').ok_or(Invalid)?.parse()?;
    if !catalog::valid_id(&registration.id) || notes.len() > catalog::envelope::DESCRIPTOR {
        return Err(Invalid);
    }
    catalog::component::validate(components)?;
    for build in components.iter().flat_map(|component| &component.builds) {
        let publishers = match build.target {
            Target::Mac => &registration.publishers.mac,
            Target::Windows => &registration.publishers.windows,
        };
        if publishers.is_empty() {
            return Err(Invalid);
        }
    }
    let data = catalog::release::Descriptor {
        product_id: registration.id.clone(),
        version: version.to_string(),
        notes: notes.to_owned(),
        components: components.to_vec(),
    };
    let bytes = serde_json::to_vec(&data).map_err(|_| Invalid)?;
    if bytes.len() > catalog::envelope::DESCRIPTOR {
        return Err(Invalid);
    }
    Ok(bytes)
}

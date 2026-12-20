use catalog::build::{Build, relative};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
};
use unicode_normalization::UnicodeNormalization;
use zip::{CompressionMethod, ZipArchive};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub path: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub size: u64,
    pub sha256: Option<String>,
    pub executable: bool,
    pub target: Option<String>,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Inventory {
    pub entries: Vec<Entry>,
}
fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}
fn ensure(ok: bool) -> io::Result<()> {
    if ok { Ok(()) } else { Err(invalid()) }
}
pub fn normalized(path: &str) -> String {
    path.nfc()
        .flat_map(char::to_uppercase)
        .collect::<String>()
        .nfc()
        .collect()
}
pub fn validate_paths(entries: &[Entry], root: &str, mac: bool) -> io::Result<()> {
    ensure(entries.len() <= 100_000 && catalog::build::safe_name(root))?;
    let mut names = HashMap::new();
    let mut directories = HashSet::new();
    let mut exact = HashSet::new();
    let mut links = HashMap::new();
    for e in entries {
        ensure(
            relative(&e.path)
                && e.path.split('/').next() == Some(root)
                && matches!(e.kind.as_str(), "file" | "directory" | "symlink"),
        )?;
        ensure(exact.insert(e.path.as_str()))?;
        let mut name = String::new();
        for part in e.path.split('/') {
            if !name.is_empty() {
                name.push('/')
            }
            name.push_str(part);
            let key = normalized(&name);
            let dir = name != e.path || e.kind == "directory";
            if dir {
                directories.insert(name.clone());
            }
            let value = (name.clone(), dir);
            if let Some(old) = names.insert(key, value.clone()) {
                ensure(old == value)?;
            }
        }
        match e.kind.as_str() {
            "file" => ensure(
                e.target.is_none()
                    && e.sha256.as_ref().is_some_and(|s| {
                        s.len() == 64
                            && s.bytes()
                                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
                    }),
            )?,
            "directory" => {
                ensure(e.target.is_none() && e.sha256.is_none() && !e.executable && e.size == 0)?
            }
            _ => {
                let target = e.target.as_deref().ok_or_else(invalid)?;
                ensure(mac && root.ends_with(".app") || mac && root.ends_with(".vst3"))?;
                ensure(
                    e.path.contains("/Contents/Frameworks/")
                        && e.path.contains(".framework/")
                        && !e.executable
                        && e.sha256.is_none()
                        && relative(target)
                        && target.len() as u64 == e.size,
                )?;
                links.insert(e.path.as_str(), target);
            }
        }
    }
    // Resolve each link, including links in intermediate components, before creating any.
    for path in links.keys() {
        let mut visited = HashSet::new();
        let mut current = path.to_string();
        loop {
            let mut prefix = String::new();
            let mut next = None;
            for segment in current.split('/') {
                if !prefix.is_empty() {
                    prefix.push('/')
                }
                prefix.push_str(segment);
                if let Some(target) = links.get(prefix.as_str()) {
                    ensure(visited.insert(prefix.clone()) && visited.len() <= 64)?;
                    let parent = prefix.rsplit_once('/').ok_or_else(invalid)?.0;
                    next = Some(format!("{parent}/{target}{}", &current[prefix.len()..]));
                    break;
                }
            }
            if let Some(n) = next {
                ensure(relative(&n))?;
                current = n
            } else {
                ensure(exact.contains(current.as_str()) || directories.contains(&current))?;
                break;
            }
        }
    }
    Ok(())
}
// Check the declared count before zip allocates its central index. The reader
// coalesces identical filenames, so compare the resulting count as well.
fn entry_count(file: &mut File) -> io::Result<usize> {
    file.seek(SeekFrom::End(-22))?;
    let mut end = [0; 22];
    file.read_exact(&mut end)?;
    ensure(&end[..4] == b"PK\x05\x06" && end[4..8] == [0; 4] && end[20..] == [0; 2])?;
    let mut n = u16::from_le_bytes([end[10], end[11]]) as u64;
    let mut length = u32::from_le_bytes(end[12..16].try_into().unwrap()) as u64;
    file.seek(SeekFrom::End(-42))?;
    let mut locator = [0; 20];
    file.read_exact(&mut locator)?;
    if &locator[..4] == b"PK\x06\x07" {
        file.seek(SeekFrom::Start(u64::from_le_bytes(
            locator[8..16].try_into().unwrap(),
        )))?;
        let mut ext = [0; 56];
        file.read_exact(&mut ext)?;
        ensure(&ext[..4] == b"PK\x06\x06" && ext[16..24] == [0; 8])?;
        n = u64::from_le_bytes(ext[32..40].try_into().unwrap());
        length = u64::from_le_bytes(ext[40..48].try_into().unwrap());
    }
    ensure(n > 1 && n <= 100001 && length <= 64 << 20)?;
    file.rewind()?;
    Ok(n as usize)
}
fn restricted(meta: Option<u32>, kind: &str) -> bool {
    let m = meta.unwrap_or(0);
    m & 0o7000 == 0
        && match m & 0o170000 {
            0 => true,
            0o100000 => kind == "file",
            0o040000 => kind == "directory",
            0o120000 => kind == "symlink",
            _ => false,
        }
}
/// The caller supplies the authenticated private file, still open after hashing.
/// Extraction can write only to a new private staging directory.
pub fn extract(
    file: &mut File,
    b: &Build,
    parent: &Path,
) -> io::Result<(tempfile::TempDir, Inventory)> {
    let count = entry_count(file)?;
    let mut zip = ZipArchive::new(file)?;
    ensure(zip.len() == count && !zip.has_overlapping_files()?)?;
    let mut bytes = Vec::new();
    {
        let inv = zip.by_name("inventory.json")?;
        ensure(!inv.encrypted() && inv.is_file() && inv.size() <= 16 << 20)?;
        inv.take((16 << 20) + 1).read_to_end(&mut bytes)?;
    }
    ensure(bytes.len() <= 16 << 20 && catalog::sha(&bytes) == b.inventory_sha256)?;
    let inventory: Inventory = serde_json::from_slice(&bytes)?;
    validate_paths(
        &inventory.entries,
        &b.root_name,
        b.target == catalog::Target::Mac,
    )?;
    ensure(inventory.entries.len() + 1 == count)?;
    let mut found = 0;
    let mut size = 0_u64;
    for e in &inventory.entries {
        let name = format!(
            "payload/{}{}",
            e.path,
            if e.kind == "directory" { "/" } else { "" }
        );
        let f = zip.by_name(&name)?;
        ensure(
            f.name_raw() == name.as_bytes()
                && !f.encrypted()
                && f.size() == e.size
                && restricted(f.unix_mode(), &e.kind)
                && matches!(
                    f.compression(),
                    CompressionMethod::Stored | CompressionMethod::Deflated
                ),
        )?;
        if e.kind == "file" {
            ensure(f.is_file() && f.unix_mode().is_some_and(|m| m & 0o111 != 0) == e.executable)?;
            found += 1;
            size = size.checked_add(e.size).ok_or_else(invalid)?;
        } else if e.kind == "symlink" {
            ensure(f.is_symlink())?;
            let mut target = String::new();
            f.take(4097).read_to_string(&mut target)?;
            ensure(e.target.as_ref() == Some(&target))?;
        } else {
            ensure(f.is_dir())?;
        }
    }
    ensure(found == b.file_count && size == b.unpacked_bytes)?;
    if let Some(entry) = &b.entry {
        ensure(inventory.entries.iter().any(|e| {
            e.kind == "file"
                && e.path == format!("{}/{entry}", b.root_name)
                && (e.executable || b.target == catalog::Target::Windows)
        }))?;
    }
    let dir = tempfile::tempdir_in(parent)?;
    for e in &inventory.entries {
        let dest = dir.path().join(&e.path);
        fs::create_dir_all(dest.parent().ok_or_else(invalid)?)?;
        if e.kind == "directory" {
            fs::create_dir_all(&dest)?;
        }
        if e.kind != "file" {
            continue;
        }
        let mut input = zip.by_name(&format!("payload/{}", e.path))?;
        let mut out = File::create_new(&dest)?;
        let mut hash = Sha256::new();
        let mut written = 0u64;
        let mut buf = [0; 65536];
        loop {
            let n = input.read(&mut buf)?;
            if n == 0 {
                break;
            }
            written = written.checked_add(n as u64).ok_or_else(invalid)?;
            ensure(written <= e.size)?;
            hash.update(&buf[..n]);
            out.write_all(&buf[..n])?;
        }
        ensure(
            written == e.size && e.sha256.as_deref() == Some(hex::encode(hash.finalize()).as_str()),
        )?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            out.set_permissions(fs::Permissions::from_mode(if e.executable {
                0o755
            } else {
                0o644
            }))?;
        }
        out.sync_all()?;
    }
    for e in &inventory.entries {
        if let Some(target) = &e.target {
            #[cfg(unix)]
            std::os::unix::fs::symlink(target, dir.path().join(&e.path))?;
            #[cfg(windows)]
            {
                let _ = target;
                return Err(invalid());
            }
        }
    }
    Ok((dir, inventory))
}

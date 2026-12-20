use catalog::{Release, Target, build::Build, component::Component};
use std::collections::HashSet;
pub fn compatible(b: &Build, target: Target, os: [u32; 3]) -> Result<(), &'static str> {
    if b.target != target {
        return Err("Processor or operating system unsupported");
    }
    let mut min = [0; 3];
    for (i, n) in b.min_os.split('.').enumerate() {
        *min.get_mut(i).ok_or("Invalid OS")? = n.parse().map_err(|_| "Invalid OS")?;
    }
    if min > os {
        return Err("A newer operating system is required");
    }
    Ok(())
}
pub fn resolve<'a>(
    release: &'a Release,
    selected: Option<&[String]>,
    target: Target,
    os: [u32; 3],
) -> Result<Vec<(&'a Component, &'a Build)>, &'static str> {
    let cs = &release.descriptor.components;
    let mut ids = HashSet::new();
    if let Some(list) = selected {
        for id in list {
            if !cs.iter().any(|c| &c.id == id) {
                return Err("Selected component unavailable");
            }
            ids.insert(id.clone());
        }
    }
    for c in cs {
        if c.required || selected.is_none() && c.default {
            ids.insert(c.id.clone());
        }
    }
    loop {
        let before = ids.len();
        for c in cs {
            if ids.contains(&c.id) {
                ids.extend(c.requires.iter().cloned())
            }
        }
        if before == ids.len() {
            break;
        }
    }
    if ids.is_empty() {
        return Err("Select a component");
    }
    cs.iter()
        .filter(|c| ids.contains(&c.id))
        .map(|c| {
            let b = c
                .builds
                .iter()
                .find(|b| b.target == target)
                .ok_or("No compatible processor build")?;
            compatible(b, target, os)?;
            Ok((c, b))
        })
        .collect()
}
pub fn peak(b: &Build) -> Option<u64> {
    b.file_count
        .checked_mul(4096)?
        .checked_add(b.unpacked_bytes)?
        .checked_add(b.archive_bytes)?
        .checked_add(1 << 20)
}

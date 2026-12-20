use crate::roots::Root;
use std::{collections::BTreeMap, io};
#[cfg(target_os = "macos")]
pub const NATIVE: catalog::Target = catalog::Target::Mac;
#[cfg(windows)]
pub const NATIVE: catalog::Target = catalog::Target::Windows;
#[derive(Default)]
pub struct Space(BTreeMap<u64, u64>);
impl Space {
    // Remaining transfer, staging, assembly, additional recovery, filesystem overhead.
    pub fn add(&mut self, volume: u64, costs: [u64; 5]) -> io::Result<()> {
        let total = costs
            .into_iter()
            .try_fold(self.required(volume), u64::checked_add)
            .filter(|n| *n < 1 << 53)
            .ok_or(io::ErrorKind::InvalidData)?;
        self.0.insert(volume, total);
        Ok(())
    }
    pub fn required(&self, volume: u64) -> u64 {
        self.0.get(&volume).copied().unwrap_or_default()
    }
    pub fn fits(&self, volume: u64, available: u64) -> bool {
        self.required(volume) <= available
    }
    pub fn check(&self, root: &Root) -> io::Result<()> {
        if !self.fits(root.identity().0, fs2::available_space(root.check()?)?) {
            return Err(io::ErrorKind::StorageFull.into());
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
pub fn os_version() -> [u32; 3] {
    let version = sysinfo::System::os_version().unwrap_or_default();
    let mut numbers = [0; 3];
    for (dest, n) in numbers.iter_mut().zip(version.split('.')) {
        *dest = n.parse().unwrap_or(0)
    }
    numbers
}

#[cfg(windows)]
pub fn os_version() -> [u32; 3] {
    let v = windows_version::OsVersion::current();
    [
        if v.major == 10 && v.build >= 22000 {
            11
        } else {
            v.major
        },
        v.minor,
        v.build,
    ]
}

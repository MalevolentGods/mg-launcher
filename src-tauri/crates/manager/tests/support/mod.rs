#![allow(dead_code)]
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boundary {
    Prepared,
    Intent(usize),
    Moved(usize),
    Flushed(usize),
    Recorded(usize),
    Verified,
    Committed,
    Cleaned,
}

#[derive(Default)]
pub struct Rig {
    pub root: Option<tempfile::TempDir>,
    pub locked: bool,
    pub free: u64,
    pub stop: Option<Boundary>,
}
impl Rig {
    pub fn new() -> Self {
        Self {
            root: Some(tempfile::tempdir().unwrap()),
            free: u64::MAX,
            ..Self::default()
        }
    }
    pub fn path(&self) -> &Path {
        self.root.as_ref().unwrap().path()
    }
    pub fn available(&self, bytes: u64) -> bool {
        !self.locked && bytes <= self.free
    }
    pub fn checkpoint(&self, point: Boundary) {
        assert_ne!(self.stop, Some(point), "simulated interruption");
    }
    pub fn snapshot(&self) -> BTreeMap<PathBuf, String> {
        fn visit(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, String>) {
            for entry in fs::read_dir(dir).unwrap() {
                let entry = entry.unwrap();
                let p = entry.path();
                let kind = entry.file_type().unwrap();
                if kind.is_dir() {
                    visit(root, &p, out)
                } else {
                    let digest = if kind.is_symlink() {
                        format!("link {:?}", fs::read_link(&p).unwrap())
                    } else {
                        hex::encode(Sha256::digest(fs::read(&p).unwrap()))
                    };
                    out.insert(p.strip_prefix(root).unwrap().into(), digest);
                }
            }
        }
        let mut out = BTreeMap::new();
        visit(self.path(), self.path(), &mut out);
        out
    }
}

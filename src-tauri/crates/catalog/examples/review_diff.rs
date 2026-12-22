// Decode screenshots with the same image library already locked for catalog art.
use std::path::Path;

fn compare(old: &Path, new: &Path) -> (u64, u64) {
    let load = |p: &Path| image::open(p).unwrap().into_rgba8();
    let a = load(old);
    let b = load(new);
    assert_eq!(a.dimensions(), b.dimensions(), "{}", new.display());
    let mut changed = 0;
    let mut visible = 0;
    for (x, y) in a.pixels().zip(b.pixels()) {
        if x != y {
            changed += 1;
            if x.0.iter().zip(y.0).any(|(l, r)| l.abs_diff(r) > 12) {
                visible += 1;
            }
        }
    }
    (changed, visible)
}

fn main() {
    let pairs: Vec<[std::path::PathBuf; 2]> = serde_json::from_reader(std::io::stdin()).unwrap();
    let result: Vec<_> = pairs.iter().map(|[a, b]| compare(a, b)).collect();
    println!("{}", serde_json::to_string(&result).unwrap());
}

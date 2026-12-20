//! Generate a local ZIP64 test input without buffering the game or its parts.
use std::{fs::File, path::PathBuf};
fn main() {
    let base = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let (name, entry) = if cfg!(windows) {
        ("Score-bin", "Score.exe")
    } else {
        ("Score.app", "Contents/MacOS/Score")
    };
    let mut out = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(base.join("score.zip"))
        .unwrap();
    let b =
        publisher::package::pack(&base.join(name), &mut out, "large-score", Some(entry)).unwrap();
    b.validate(catalog::component::Role::Portable).unwrap();
    println!("{}", serde_json::to_string(&b).unwrap());
}

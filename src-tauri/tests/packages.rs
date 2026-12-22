#![cfg(feature = "preview")]
use catalog::envelope::{Envelope, public_key};
use std::{fs, path::PathBuf};
#[test]
#[ignore = "takes a local folder of signed packages"]
fn real_packages() {
    let base = PathBuf::from(std::env::var_os("MG_PACKAGES").unwrap());
    let mut count = 0;
    for game in fs::read_dir(base.join("out")).unwrap() {
        let game = game.unwrap().path();
        let key = fs::read_to_string(
            base.join("mg-catalog")
                .join(game.file_name().unwrap())
                .with_extension("pub"),
        )
        .unwrap();
        let der = key.lines().nth(1).unwrap();
        let vk = public_key(&der[16..]).unwrap();
        for dir in fs::read_dir(game).unwrap() {
            let path = dir.unwrap().path();
            let env: Envelope =
                serde_json::from_slice(&fs::read(path.join("mg-release.json")).unwrap()).unwrap();
            let raw = env
                .authenticate("mg.preview.release.v1", &vk, 1 << 20)
                .unwrap();
            let d: serde_json::Value = serde_json::from_slice(&raw).unwrap();
            let builds: Vec<catalog::build::Build> =
                serde_json::from_value(d["builds"].clone()).unwrap();
            for b in builds {
                b.validate(catalog::component::Role::Portable).unwrap();
                let archive = path.join(&b.parts[0].asset_name);
                println!("{}", archive.display());
                assert_eq!(catalog::sha(&fs::read(&archive).unwrap()), b.archive_sha256);
                let (_temp, _) =
                    manager::archive::extract(&mut fs::File::open(archive).unwrap(), &b, &path)
                        .unwrap();
                count += 1;
            }
        }
    }
    assert!(count >= 10);
}

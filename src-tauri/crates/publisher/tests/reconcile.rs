use catalog::{VerifiedRoot, component::Role};
use publisher::{package, reconcile, sign};
use std::fs;
#[test]
fn source_and_history() {
    let v = std::process::Command::new("node")
        .arg("../../../tests/fixtures/catalog.ts")
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&v.stdout).unwrap();
    let snap = VerifiedRoot::verify(
        &serde_json::to_vec(&v["valid"]).unwrap(),
        "catalog",
        v["catalogKey"].as_str().unwrap(),
    )
    .unwrap()
    .complete(&[], None)
    .unwrap();
    let p = &snap.root.data.products[0];
    let r = &p.releases[0];
    let reg = catalog::Registration::from_product(p).unwrap();
    for (repo, tag, draft, pre, ok) in [
        (reg.repository_id, "v3.0.0", false, false, true),
        (999, "v3.0.0", false, false, false),
        (reg.repository_id, "v2.0.0", false, false, false),
        (reg.repository_id, "v3.0.0", true, false, false),
        (reg.repository_id, "v3.0.0", false, true, false),
    ] {
        assert_eq!(
            reconcile::eligible(&reg, repo, tag, draft, pre, r).is_ok(),
            ok
        );
    }
    let mut seen = reconcile::History::default();
    seen.accept(p).unwrap();
    // Model an out-of-order API response with one listing per page.
    let mut source_pages: Vec<_> = p.releases.iter().rev().map(|r| vec![r.clone()]).collect();
    let merged = seen.reconcile(p, Some(&source_pages), &[]).unwrap();
    let ids = |p: &catalog::Product| p.releases.iter().map(|r| r.release_id).collect::<Vec<_>>();
    assert_eq!(ids(&merged), ids(p));
    source_pages.push(vec![r.clone()]);
    assert!(seen.reconcile(p, Some(&source_pages), &[]).is_err());
    assert_eq!(ids(&seen.reconcile(p, None, &[]).unwrap()), ids(p));
    let mut other = snap.root.data.products[1].clone();
    other.repository_id = reg.repository_id;
    assert!(seen.accept(&other).is_err());
    for item in &merged.releases {
        let verified = item.verify(&reg).unwrap();
        for component in &verified.descriptor.components {
            for part in component.builds.iter().flat_map(|b| &b.parts) {
                let mut url =
                    provider::pages::asset(&reg, verified.version, &part.asset_name).unwrap();
                assert!(provider::http::approved(&url, "fixture.invalid"));
                assert_eq!(url.host_str(), Some("github.com"));
                assert!(url.query().is_none() && url.fragment().is_none());
                url.set_username("fixture").unwrap();
                assert!(!provider::http::approved(&url, "fixture.invalid"));
            }
        }
    }
    let mut changed = p.clone();
    changed.repository_id += 1;
    assert!(seen.accept(&changed).is_err());
    let mut duplicate = p.clone();
    duplicate.releases.push(r.clone());
    assert!(seen.accept(&duplicate).is_err());
    let prior = seen.reconcile(p, None, &[]).unwrap();
    assert_eq!(prior.releases.len(), 3);
    let denied = vec![catalog::withdrawal::Withdrawal {
        product_id: p.id.clone(),
        version: "3.0.0".into(),
        target: None,
        reason: "test".into(),
        sequence: 31,
    }];
    assert_eq!(
        seen.reconcile(p, Some(std::slice::from_ref(&p.releases)), &denied)
            .unwrap()
            .releases
            .len(),
        2
    );
    assert_eq!(
        seen.reconcile(p, Some(std::slice::from_ref(&p.releases)), &[])
            .unwrap()
            .releases
            .len(),
        2
    );
    use reconcile::{Candidate, SourcePage, Unavailable::*};
    let mut poll = reconcile::History::default();
    poll.accept(p).unwrap();
    let first = || SourcePage {
        repository_id: reg.repository_id,
        releases: vec![Candidate {
            tag: "v3.0.0".into(),
            draft: false,
            prerelease: false,
            listing: Some(r.clone()),
        }],
        more: true,
    };
    for reason in [RateLimited, Transient, Incomplete] {
        let mut calls = vec![];
        let result = poll
            .enumerate(p, &denied, 4, |source, n| {
                assert_eq!(source, &reg);
                calls.push(n);
                if n == 1 { Ok(first()) } else { Err(reason) }
            })
            .unwrap();
        assert_eq!(
            calls,
            if reason == Transient {
                vec![1, 2, 2, 2]
            } else {
                vec![1, 2]
            }
        );
        assert_eq!(result.deferred, Some(reason));
        assert_eq!(ids(&result.product), ids(p)[1..]);
    }
    let capped = poll.enumerate(p, &[], 1, |_, _| Ok(first())).unwrap();
    assert_eq!(capped.deferred, Some(Incomplete));
    assert_eq!(ids(&capped.product), ids(p)[1..]);
    let mut attempts = 0;
    let result = poll
        .enumerate(p, &[], 4, |_, n| {
            attempts += 1;
            if attempts == 1 {
                return Err(Transient);
            }
            if n == 1 {
                return Ok(first());
            }
            let mut releases = vec![];
            for (tag, draft, prerelease) in [
                ("v2.0.0", true, false),
                ("v1.0.0", false, true),
                ("v01.0.0", false, false),
                ("nightly", false, false),
            ] {
                releases.push(Candidate {
                    tag: tag.into(),
                    draft,
                    prerelease,
                    listing: None,
                });
            }
            releases.push(Candidate {
                tag: "v2.0.0".into(),
                draft: false,
                prerelease: false,
                listing: Some(p.releases[1].clone()),
            });
            Ok(SourcePage {
                repository_id: reg.repository_id,
                releases,
                more: false,
            })
        })
        .unwrap();
    assert_eq!(attempts, 3);
    assert_eq!(result.deferred, None);
    assert_eq!(ids(&result.product), ids(p)[1..2]);
    assert!(poll.enumerate(p, &[], 2, |_, _| Ok(first())).is_err());
    assert!(
        poll.enumerate(p, &[], 2, |_, _| Ok(SourcePage {
            repository_id: 999,
            ..first()
        }))
        .is_err()
    );
    assert_eq!(
        ids(&poll
            .enumerate(p, &[], 2, |_, _| Err(RateLimited))
            .unwrap()
            .product),
        ids(p)[1..2]
    );
    let root = snap.root.data.clone();
    let inline = serde_json::to_vec(&root).unwrap().len();
    assert!(
        sign::pages(&root, inline, 8 << 20, 1024)
            .unwrap()
            .1
            .is_empty()
    );
    let (compact, pages) = sign::pages(&root, inline - 1, 8 << 20, 1024).unwrap();
    assert_eq!(pages.len(), 3);
    let (public, bytes) = sign::fixture(&compact).unwrap();
    let refs = pages.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let verified = VerifiedRoot::verify(&bytes, "fixture-catalog", &public)
        .unwrap()
        .complete(&refs, None)
        .unwrap();
    assert_eq!(verified.releases.len(), 9);
    assert!(sign::pages(&root, inline - 1, 8 << 20, 2).is_err());
    assert!(sign::pages(&root, inline - 1, 100, 1024).is_err());
    assert!(sign::pages(&root, 100, 8 << 20, 1024).is_err());
}
fn roundtrip(size: u64) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("Docs");
    fs::create_dir(&dir).unwrap();
    fs::File::create_new(dir.join("readme.dat"))
        .unwrap()
        .set_len(size)
        .unwrap();
    let mut file = tempfile::tempfile().unwrap();
    let start = std::time::Instant::now();
    let b = package::pack(&dir, &mut file, "docs", None).unwrap();
    b.validate(Role::Docs).unwrap();
    let elapsed = start.elapsed();
    assert_eq!(b.parts.len(), if size > 2 << 30 { 3 } else { 1 });
    use std::io::Seek;
    file.rewind().unwrap();
    let mut received = tempfile::tempfile().unwrap();
    let transfer = std::time::Instant::now();
    for part in &b.parts {
        manager::install::write_part(&mut file, &mut received, part).unwrap();
    }
    received.sync_all().unwrap();
    let seconds = transfer.elapsed().as_secs_f64();
    println!(
        "Part stream {:.3}s · {:.2} MiB/s",
        seconds,
        b.archive_bytes as f64 / 1048576.0 / seconds
    );
    drop(file);
    let mut file = received;
    let verify = std::time::Instant::now();
    manager::install::verify(&mut file, &b).unwrap();
    let (out, _) = manager::archive::extract(&mut file, &b, tmp.path()).unwrap();
    assert_eq!(
        fs::metadata(out.path().join("Docs/readme.dat"))
            .unwrap()
            .len(),
        size
    );
    println!(
        "bytes={} sha256={} parts={} pack={elapsed:?} verify_extract={:?}",
        b.archive_bytes,
        b.archive_sha256,
        b.parts.len(),
        verify.elapsed()
    );
}
#[test]
fn small() {
    roundtrip(1024 * 1024)
}
#[test]
#[ignore = "requires over 4 GiB scratch space"]
fn multipart() {
    roundtrip((2 << 30) + 4096)
}

// Generate signed negative vectors independently of the desktop keys.
#[test]
fn overlapping_signers_and_signed_invalid_artifacts() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use ed25519_dalek::{Signer, SigningKey};
    use publisher::validate;
    let vectors = std::process::Command::new("node")
        .arg("../../../tests/fixtures/catalog.ts")
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&vectors.stdout).unwrap();
    let root = VerifiedRoot::verify(
        &serde_json::to_vec(&v["valid"]).unwrap(),
        "catalog",
        v["catalogKey"].as_str().unwrap(),
    )
    .unwrap()
    .data;
    let p = &root.products[0];
    let listing = &p.releases[0];
    let original = p.validate().unwrap();
    let mut overlap = original.clone();
    let next = SigningKey::from_bytes(&[91; 32]);
    overlap.keys.push(catalog::registration::Key {
        id: "fixture-next".into(),
        public_key: STANDARD.encode(next.verifying_key().as_bytes()),
    });
    let old = listing.verify(&overlap).unwrap();
    assert!(package::descriptor(&original, "3.0.0", "notes", &old.descriptor.components).is_err());
    assert!(
        package::descriptor(
            &original,
            "v3.0.0-beta",
            "notes",
            &old.descriptor.components
        )
        .is_err()
    );
    assert!(
        package::descriptor(
            &original,
            "v3.0.0",
            &"x".repeat(catalog::envelope::DESCRIPTOR),
            &old.descriptor.components
        )
        .is_err()
    );
    let resign = |descriptor: &catalog::release::Descriptor| {
        let mut out = listing.clone();
        let bytes = package::descriptor(
            &original,
            &format!("v{}", descriptor.version),
            &descriptor.notes,
            &descriptor.components,
        )
        .unwrap();
        out.descriptor.key_id = "fixture-next".into();
        out.descriptor.payload = STANDARD.encode(&bytes);
        out.descriptor.signature = STANDARD.encode(
            next.sign(&[b"mg.release.v1\0".as_slice(), &bytes].concat())
                .to_bytes(),
        );
        out
    };
    let new = resign(&old.descriptor);
    assert!(new.verify(&original).is_err());
    assert!(new.verify(&overlap).is_ok());
    let mut retired = overlap.clone();
    retired.keys.remove(0);
    assert!(listing.verify(&retired).is_err());
    assert!(new.verify(&retired).is_ok());
    let mut changed = new.clone();
    changed.descriptor.payload = STANDARD.encode(b"{}");
    assert!(changed.verify(&overlap).is_err());

    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    let mut d = old.descriptor;
    let c = &mut d.components[0];
    let native = c
        .builds
        .iter()
        .find(|b| b.target == platform::preflight::NATIVE)
        .unwrap();
    let dir = base.join(&native.root_name);
    let entry = native.entry.as_deref().unwrap();
    let exe = dir.join(entry);
    fs::create_dir_all(exe.parent().unwrap()).unwrap();
    fs::write(&exe, b"incompatible test data").unwrap();
    let mut zip = fs::File::options()
        .create_new(true)
        .read(true)
        .write(true)
        .open(base.join("test.zip"))
        .unwrap();
    c.builds = vec![package::pack(&dir, &mut zip, "test", Some(entry)).unwrap()];
    drop(zip);
    let release = resign(&d).verify(&overlap).unwrap();
    assert!(
        validate::local(base, &overlap, &release).is_err(),
        "signed content still needs a compatible executable"
    );
    d.components[0].role = Role::Docs;
    d.components[0].builds[0].entry = None;
    let docs = base.join("Guide");
    fs::create_dir(&docs).unwrap();
    fs::write(docs.join("guide.txt"), b"help").unwrap();
    let mut zip = fs::File::options()
        .create_new(true)
        .read(true)
        .write(true)
        .open(base.join("guide.zip"))
        .unwrap();
    d.components[0].builds = vec![package::pack(&docs, &mut zip, "guide", None).unwrap()];
    drop(zip);
    let valid = resign(&d).verify(&overlap).unwrap();
    assert_eq!(validate::local(base, &overlap, &valid).unwrap(), 1);
    d.components[0].builds[0].inventory_sha256 = "0".repeat(64);
    let corrupt = resign(&d).verify(&overlap).unwrap();
    assert!(validate::local(base, &overlap, &corrupt).is_err());
    fs::rename(base.join("guide.zip"), base.join("unavailable")).unwrap();
    assert!(validate::local(base, &overlap, &valid).is_err());
}

mod support;
use manager::archive::{Entry, validate_paths};
use manager::{recovery, store::Store, transaction};
use platform::roots::Root;
use std::fs;
use support::Rig;
fn file_entry(path: &str) -> Entry {
    Entry {
        path: path.into(),
        kind: "file".into(),
        size: 0,
        sha256: Some(catalog::sha(b"")),
        target: None,
        executable: false,
    }
}
#[test]
fn unsafe_archives() {
    for path in [
        "../file",
        "/absolute",
        "A/../../x",
        "C:/run.exe",
        "A/aux",
        "A/ads:abc",
        "A/dir\\file",
        "A/link/../outside",
    ] {
        assert!(
            validate_paths(&[file_entry(path)], "A", false).is_err(),
            "{path}"
        );
    }
    for (a, b) in [
        ("A/B", "A/b"),
        ("A/c", "A/c"),
        ("A/a", "A/a/file"),
        ("A/é", "A/e\u{301}"),
    ] {
        assert!(validate_paths(&[file_entry(a), file_entry(b)], "A", false).is_err());
    }
    let mut link = file_entry("A/Contents/Frameworks/B.framework/Versions/Current");
    link.kind = "symlink".into();
    link.target = Some("../../../../../../outside".into());
    assert!(validate_paths(&[link], "A", true).is_err());
}
#[test]
fn reverse_after_every_crash() {
    for stop in 0..=10 {
        let rig = Rig::new();
        let base = rig.path().join("volume");
        fs::create_dir(&base).unwrap();
        let root = Root::portable(&base).unwrap();
        let dbpath = rig.path().join("library.db");
        for (file, data) in [("live", "old"), ("stage", "new"), ("save", "personal")] {
            fs::write(base.join(file), data).unwrap()
        }
        let mut db = Store::open(&dbpath).unwrap();
        db.remember_portable(&root, "tester").unwrap();
        let op = test_operation(&mut db).unwrap();
        let change = transaction::Change::new(
            &root,
            "live",
            Some("stage"),
            "undo",
            Some(catalog::sha(b"old")),
            Some(catalog::sha(b"new")),
        )
        .unwrap();
        let mut step = 0;
        let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            transaction::apply(
                &mut db,
                &op,
                &[change],
                || Ok(()),
                |_, _| {
                    if step == stop {
                        panic!("crash")
                    }
                    step += 1
                },
                |_| Ok(()),
            )
            .unwrap()
        }));
        assert_eq!(interrupted.is_err(), stop < 9);
        assert_eq!(step, stop.min(9));
        drop(db);
        let mut db = Store::open(&dbpath).unwrap();
        for _ in 0..2 {
            recovery::reconcile(&mut db, &op, "tester", || Ok(())).unwrap();
        }
        let phase: String = db
            .conn()
            .query_row("SELECT phase FROM operations WHERE id=?", [&op], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(phase, if stop >= 8 { "complete" } else { "failed" });
        assert_eq!(
            fs::read(base.join("live")).unwrap(),
            if phase == "complete" { b"new" } else { b"old" }
        );
        assert_eq!(fs::read(base.join("save")).unwrap(), b"personal");
    }
}
fn test_operation(db: &mut Store) -> manager::store::Result<String> {
    let id = uuid::Uuid::new_v4().to_string();
    db.conn().execute("INSERT INTO operations (id,request,quote,product,action,origin,selection,policy_revision,sequence,position,phase) VALUES(?,'request','quote','game','install','manual','[]',0,0,1,'staging')",[&id])?;
    Ok(id)
}

#[test]
fn altered_stage_or_foreign_live_never_replaced() {
    let rig = Rig::new();
    let root = Root::portable(rig.path()).unwrap();
    fs::write(rig.path().join("live"), "foreign").unwrap();
    fs::write(rig.path().join("stage"), "tampered").unwrap();
    let before = rig.snapshot();
    assert!(
        transaction::Change::new(
            &root,
            "live",
            Some("stage"),
            "undo",
            None,
            Some(catalog::sha(b"tampered"))
        )
        .is_err()
    );
    assert!(
        transaction::Change::new(
            &root,
            "live",
            Some("stage"),
            "undo",
            Some(catalog::sha(b"foreign")),
            Some(catalog::sha(b"expected"))
        )
        .is_err()
    );
    fs::hard_link(rig.path().join("live"), rig.path().join("duplicate")).unwrap();
    assert!(transaction::observe(&rig.path().join("live")).is_err());
    fs::remove_file(rig.path().join("duplicate")).unwrap();
    assert_eq!(before, rig.snapshot());
}
#[test]
fn extraction_is_bounded_and_private() {
    use manager::archive::{Inventory, extract};
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    let temp = Rig::new();
    let mut archive = tempfile::tempfile().unwrap();
    let mut zip = zip::ZipWriter::new(&mut archive);
    let mut f = file_entry("A/run.exe");
    f.size = 3;
    f.sha256 = Some(catalog::sha(b"abc"));
    let bytes = serde_json::to_vec(&Inventory { entries: vec![f] }).unwrap();
    for (name, data) in [
        ("inventory.json", bytes.as_slice()),
        ("payload/A/run.exe", b"abc".as_slice()),
    ] {
        zip.start_file(name, SimpleFileOptions::default().large_file(true))
            .unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap();
    let mut build = catalog::build::Build {
        target: catalog::Target::Windows,
        min_os: "11.0".into(),
        root_name: "A".into(),
        archive_bytes: archive.metadata().unwrap().len(),
        unpacked_bytes: 3,
        file_count: 1,
        archive_sha256: "a".repeat(64),
        inventory_sha256: "b".repeat(64),
        parts: vec![],
        entry: Some("run.exe".into()),
        class_ids: None,
        rescan_notes: None,
    };
    let before = temp.snapshot();
    assert!(extract(&mut archive, &build, temp.path()).is_err());
    build.inventory_sha256 = catalog::sha(&bytes);
    build.unpacked_bytes = 2;
    assert!(extract(&mut archive, &build, temp.path()).is_err());
    assert_eq!(before, temp.snapshot());
    build.unpacked_bytes = 3;
    let (stage, _) = extract(&mut archive, &build, temp.path()).unwrap();
    assert_eq!(fs::read(stage.path().join("A/run.exe")).unwrap(), b"abc");
    drop(stage);
    assert_eq!(before, temp.snapshot());
}

#[test]
fn second_component_recovery_is_guarded_and_repeatable() {
    // The parent owns the temporary directory. Exit the child without
    // unwinding Rust destructors or closing SQLite through its normal path.
    if let Ok(stop) = std::env::var("MG_TEST_CRASH_AT") {
        let stop = stop.parse::<usize>().unwrap();
        let base = std::env::current_dir().unwrap().canonicalize().unwrap();
        let tmp = std::env::temp_dir().canonicalize().unwrap();
        assert_eq!(base.parent(), Some(tmp.as_path()));
        assert!(
            base.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("mg-crash-")
        );
        if let Ok(index) = std::env::var("MG_TEST_RECRASH") {
            let index = index.parse::<usize>().unwrap();
            let mut db = Store::open(&base.join("multi.db")).unwrap();
            let op: String = db
                .conn()
                .query_row("SELECT id FROM operations", [], |r| r.get(0))
                .unwrap();
            let mut n = 0;
            recovery::reconcile(&mut db, &op, "tester", || {
                if n == index {
                    std::process::exit(87);
                }
                n += 1;
                Ok(())
            })
            .unwrap();
            panic!("missed recovery guard");
        }
        assert_eq!(base.read_dir().unwrap().count(), 0);
        let mut db = Store::open(&base.join("multi.db")).unwrap();
        let roots = ["first", "second"].map(|folder| {
            let dir = base.join(folder);
            fs::create_dir(&dir).unwrap();
            for (name, value) in [
                ("live", "damaged"),
                ("incoming", "verified"),
                ("user", "mine"),
            ] {
                fs::write(dir.join(name), value).unwrap();
            }
            let root = Root::portable(&dir).unwrap();
            db.remember_portable(&root, "tester").unwrap();
            root
        });
        let op = test_operation(&mut db).unwrap();
        let changes = roots.each_ref().map(|root| {
            transaction::Change::new(
                root,
                "live",
                Some("incoming"),
                "undo",
                Some(catalog::sha(b"damaged")),
                Some(catalog::sha(b"verified")),
            )
            .unwrap()
        });
        let mut n = 0;
        transaction::apply(
            &mut db,
            &op,
            &changes,
            || Ok(()),
            |_, _| {
                if n == stop {
                    std::process::exit(86);
                }
                n += 1;
            },
            |tx| {
                tx.execute("UPDATE library SET revision=40", [])?;
                if stop == 14 {
                    std::process::exit(86);
                }
                Ok(())
            },
        )
        .unwrap();
        panic!("missing crash boundary");
    }
    // 13 is after commit. 14 exits with an open SQLite write transaction.
    // Repeat after either outcome, interrupting each reverse move or cleanup.
    for (stop, recrash) in (0..=14)
        .map(|s| (s, None))
        .chain((0..4).map(|i| (14, Some(i))))
        .chain((0..2).map(|i| (13, Some(i))))
    {
        let committed = stop == 13;
        let rig = tempfile::Builder::new()
            .prefix("mg-crash-")
            .tempdir()
            .unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child
            .current_dir(rig.path())
            .env("MG_TEST_CRASH_AT", stop.to_string())
            .args([
                "--exact",
                "second_component_recovery_is_guarded_and_repeatable",
            ])
            .stdout(std::process::Stdio::null());
        let status = child.status().unwrap();
        assert_eq!(status.code(), Some(86), "boundary {stop}");
        if let Some(index) = recrash {
            assert_eq!(
                child
                    .env("MG_TEST_RECRASH", index.to_string())
                    .status()
                    .unwrap()
                    .code(),
                Some(87)
            );
        }
        let dbpath = rig.path().join("multi.db");
        let roots =
            ["first", "second"].map(|folder| Root::portable(&rig.path().join(folder)).unwrap());
        let mut db = Store::open(&dbpath).unwrap();
        let op: String = db
            .conn()
            .query_row("SELECT id FROM operations", [], |row| row.get(0))
            .unwrap();
        if stop == 8 {
            let missing = rig.path().join("second");
            let disconnected = rig.path().join("missing");
            fs::rename(&missing, &disconnected).unwrap();
            assert!(recovery::reconcile(&mut db, &op, "tester", || Ok(())).is_err());
            fs::rename(&disconnected, &missing).unwrap();
            assert!(
                recovery::reconcile(&mut db, &op, "tester", || Err(
                    manager::store::Error::Conflict
                ))
                .is_err()
            );
        }
        // Reverse in descending order. Lose the first root after the second
        // has been touched, including the post-commit cleanup boundary.
        if stop >= 7 && recrash.is_none() {
            let base = rig.path().canonicalize().unwrap();
            let first = base.join("first");
            let detached = base.join("detached");
            let second = rig.path().join("second");
            let before = transaction::observe(&first).unwrap();
            fs::rename(&first, &detached).unwrap();
            for attempt in 0..3 {
                drop(db);
                db = Store::open(&dbpath).unwrap();
                if attempt == 1 {
                    fs::create_dir(&first).unwrap();
                    fs::write(first.join("live"), "someone else").unwrap();
                }
                assert!(recovery::reconcile(&mut db, &op, "tester", || Ok(())).is_err());
                assert_eq!(transaction::observe(&detached).unwrap(), before);
                if attempt == 0 {
                    assert!(!first.exists());
                } else {
                    assert_eq!(fs::read(first.join("live")).unwrap(), b"someone else");
                    assert_eq!(fs::read_dir(&first).unwrap().count(), 1);
                }
                assert_eq!(
                    fs::read_to_string(second.join("live")).unwrap(),
                    if committed { "verified" } else { "damaged" }
                );
                assert!(!second.join("undo").exists());
                assert_eq!(fs::read(second.join("user")).unwrap(), b"mine");
            }
            fs::rename(&first, rig.path().join("neighbor")).unwrap();
            fs::rename(detached, first).unwrap();
            drop(db);
            db = Store::open(&dbpath).unwrap();
            // Reconnecting the right volume still requires permission.
            assert!(
                recovery::reconcile(&mut db, &op, "tester", || Err(manager::store::Error::Io(
                    std::io::ErrorKind::PermissionDenied.into()
                )))
                .is_err()
            );
            assert_eq!(transaction::observe(&base.join("first")).unwrap(), before);
        }
        for _ in 0..2 {
            drop(db);
            db = Store::open(&dbpath).unwrap();
            recovery::reconcile(&mut db, &op, "tester", || Ok(())).unwrap();
            let phase: String = db
                .conn()
                .query_row("SELECT phase FROM operations WHERE id=?", [&op], |r| {
                    r.get(0)
                })
                .unwrap();
            assert_eq!(phase, if committed { "complete" } else { "failed" });
            assert_eq!(
                db.conn()
                    .query_row("SELECT revision FROM library", [], |r| r.get::<_, i64>(0))
                    .unwrap(),
                if committed { 41 } else { 0 }
            );
            for root in &roots {
                let dir = root.check().unwrap();
                assert_eq!(
                    fs::read_to_string(dir.join("live")).unwrap(),
                    if committed { "verified" } else { "damaged" }
                );
                assert_eq!(fs::read_to_string(dir.join("user")).unwrap(), "mine");
                assert!(!dir.join("undo").exists());
            }
        }
    }
}

#[test]
fn late_ownership_conflicts_stop_moves_and_reversal() {
    for boundary in ["replacing", "outgoing", "incoming", "committed"] {
        let rig = Rig::new();
        let base = rig.path().join("volume");
        fs::create_dir(&base).unwrap();
        let root = Root::portable(&base).unwrap();
        let path = rig.path().join("library.db");
        let mut db = Store::open(&path).unwrap();
        db.remember_portable(&root, "tester").unwrap();
        let op = test_operation(&mut db).unwrap();
        fs::write(base.join("live"), "old").unwrap();
        fs::write(base.join("stage"), "new").unwrap();
        let change = transaction::Change::new(
            &root,
            "live",
            Some("stage"),
            "undo",
            Some(catalog::sha(b"old")),
            Some(catalog::sha(b"new")),
        )
        .unwrap();
        let result = transaction::apply(
            &mut db,
            &op,
            &[change],
            || Ok(()),
            |db, event| {
                if event == boundary {
                    db.conn().execute_batch("
                INSERT INTO generations VALUES('foreign','other','Other','game','1',X'00','[]','[]');
                INSERT INTO installations VALUES('other','foreign','1','ready',1);
                INSERT INTO components SELECT 'foreign','portable',id,'live',NULL,lower(hex(zeroblob(32))),X'00',lower(hex(zeroblob(32))) FROM roots;
                INSERT INTO owned SELECT 'foreign','portable',id,'Live','LIVE','file',3,lower(hex(zeroblob(32))),420,NULL FROM roots;
                INSERT INTO active_ownership SELECT id,'LIVE','foreign' FROM roots;").unwrap();
                }
            },
            |_| Ok(()),
        );
        assert_eq!(result.is_ok(), boundary == "committed", "{boundary}");
        let live = || fs::read_to_string(base.join("live")).ok();
        let expected = match boundary {
            "replacing" => Some("old"),
            "outgoing" => None,
            _ => Some("new"),
        };
        assert_eq!(live().as_deref(), expected);
        drop(db);
        let mut db = Store::open(&path).unwrap();
        if boundary != "replacing" {
            assert!(recovery::reconcile(&mut db, &op, "tester", || Ok(())).is_err());
            assert_eq!(live().as_deref(), expected);
            assert_eq!(fs::read(base.join("undo")).unwrap(), b"old");
        }
        db.conn()
            .execute("DELETE FROM installations WHERE product='other'", [])
            .unwrap();
        recovery::reconcile(&mut db, &op, "tester", || Ok(())).unwrap();
        assert_eq!(
            live().unwrap(),
            if boundary == "committed" {
                "new"
            } else {
                "old"
            }
        );
        assert!(!base.join("undo").exists());
    }
}

#[test]
fn declined_authority_blocks_moves_until_reauthorized() {
    use manager::store::Error;
    // Initial preflight, four renames and the final commit guard.
    for deny_at in 0..6 {
        let rig = tempfile::tempdir().unwrap();
        let path = rig.path().join("library.db");
        let mut db = Store::open(&path).unwrap();
        let roots = ["one", "two"].map(|name| {
            let base = rig.path().join(name);
            fs::create_dir(&base).unwrap();
            for (file, value) in [("live", "old"), ("stage", "new"), ("personal", "keep")] {
                fs::write(base.join(file), value).unwrap();
            }
            let root = Root::portable(&base).unwrap();
            db.remember_portable(&root, "tester").unwrap();
            root
        });
        let changes = roots.each_ref().map(|root| {
            transaction::Change::new(
                root,
                "live",
                Some("stage"),
                "undo",
                Some(catalog::sha(b"old")),
                Some(catalog::sha(b"new")),
            )
            .unwrap()
        });
        let op = test_operation(&mut db).unwrap();
        let denied = || Err(Error::Io(std::io::ErrorKind::PermissionDenied.into()));
        let mut calls = 0;
        let result = transaction::apply(
            &mut db,
            &op,
            &changes,
            || {
                if calls == deny_at {
                    return denied();
                }
                calls += 1;
                Ok(())
            },
            |_, _| {},
            |_| panic!("no commit without authorization"),
        );
        assert!(
            matches!(result,Err(Error::Io(e)) if e.kind()==std::io::ErrorKind::PermissionDenied)
        );
        let state = || {
            roots
                .each_ref()
                .map(|r| transaction::observe(r.check().unwrap()).unwrap())
        };
        let interrupted = state();
        drop(db);
        let mut db = Store::open(&path).unwrap();
        if deny_at > 0 {
            let recovery = recovery::reconcile(&mut db, &op, "tester", denied);
            // A refusal before the first rename leaves nothing to reverse.
            assert_eq!(recovery.is_err(), deny_at > 1);
            assert_eq!(state(), interrupted);
            for _ in 0..2 {
                recovery::reconcile(&mut db, &op, "tester", || Ok(())).unwrap();
            }
        }
        for root in &roots {
            let base = root.check().unwrap();
            assert_eq!(fs::read(base.join("live")).unwrap(), b"old");
            assert_eq!(fs::read(base.join("stage")).unwrap(), b"new");
            assert_eq!(fs::read(base.join("personal")).unwrap(), b"keep");
            assert!(!base.join("undo").exists());
        }
    }
}

use super::*;
use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicU64, Ordering};

const GAMES: &[u8] = include_bytes!("../../../../tests/fixtures/games-signed.json");
fn select(id: &str, index: usize) -> Result<Selection> {
    let data = verify(GAMES)?;
    let r = &data.game(id)?.versions[index];
    Ok(Selection {
        product: format!("games:{id}"),
        tag: r.tag.clone(),
        digest: r.build()?.archive_sha256.clone(),
        automatic: false,
        batch: false,
    })
}
fn seed(root: &Path) -> Result<Library> {
    let lib = Library::new(root.to_owned())?;
    lib.db
        .try_lock()?
        .execute("INSERT INTO feed VALUES(1,?)", [GAMES])?;
    lib.db
        .try_lock()?
        .execute("INSERT INTO opts VALUES('aegean-cities',1)", [])?;
    Ok(lib)
}
fn submit(lib: &Library, s: &Selection) -> Result<Attempt> {
    let db = lib.db.try_lock()?;
    let review = review(&db, &s.product)?;
    Ok(enqueue(&db, &lib.root, Uuid::new_v4(), s, Some(&review))?
        .1
        .unwrap())
}
fn action(lib: &Library, id: &str, name: &str) -> Result<Option<Attempt>> {
    control(&*lib.db.try_lock()?, &lib.root, id.to_string(), name)
}
#[test]
fn game_policy_survives_restart_and_revokes_queued_work() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let id = "heavy-ordnance";
    let old = select(id, 1)?;
    let next = select(id, 0)?;
    let catalog = verify(GAMES)?;
    let game = catalog.game(id)?;
    {
        let lib = seed(tmp.path())?;
        let db = lib.db.try_lock()?;
        db.execute(
            "INSERT INTO installed VALUES(?,?,?)",
            params![id, old.tag, GAMES],
        )?;
        assert!(games::automatic(&db, game)?.is_none());
        games::set_policy(&db, id, GameSetting::Auto, true)?;
    }
    let lib = Library::new(tmp.path().into())?;
    let db = lib.db.try_lock()?;
    let auto = games::automatic(&db, game)?.unwrap();
    assert_eq!(auto.digest, next.digest);
    let job = enqueue(&db, &lib.root, Uuid::new_v4(), &auto, None)?
        .1
        .unwrap();
    job.resolve(&db, &lib.root)?;
    games::set_policy(&db, id, GameSetting::Auto, false)?;
    assert!(!job.valid(&db, "queued")?);
    assert!(job.resolve(&db, &lib.root).is_err());
    let manual = enqueue(&db, &lib.root, Uuid::new_v4(), &next, None)?
        .1
        .unwrap();
    games::set_policy(&db, id, GameSetting::Pin, true)?;
    assert!(!manual.valid(&db, "queued")?);
    assert!(next.plan(&db, &lib.root).is_err());
    games::set_policy(&db, id, GameSetting::Pin, false)?;
    next.plan(&db, &lib.root)?;
    Ok(())
}

#[test]
fn duplicate_confirm_and_changed_policy_cannot_install_twice() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let lib = seed(tmp.path())?;
    let s = select("aegean-cities", 0)?;
    let db = lib.db.try_lock()?;
    let request = Uuid::new_v4();
    let seal = review(&db, &s.product)?;
    let (id, first) = enqueue(&db, &lib.root, request, &s, Some(&seal))?;
    let (again, duplicate) = enqueue(&db, &lib.root, request, &s, Some(&seal))?;
    assert_eq!(id, again);
    assert!(duplicate.is_none());
    assert!(enqueue(&db, &lib.root, request, &select("heavy-ordnance", 0)?, None).is_err());
    assert!(enqueue(&db, &lib.root, Uuid::new_v4(), &s, None).is_err());
    let job = first.unwrap();
    job.transition(&db, "queued", "downloading")?;
    control(&db, &lib.root, id.clone(), "pause")?;
    assert!(!job.valid(&db, "downloading")?);
    let newer = control(&db, &lib.root, id.clone(), "resume")?.unwrap();
    job.failed(&db, "obsolete")?;
    assert!(newer.valid(&db, "queued")?);
    db.execute("UPDATE opts SET beta=0", [])?;
    assert!(newer.resolve(&db, &lib.root).is_err());
    control(&db, &lib.root, id, "cancel")?;
    assert!(enqueue(&db, &lib.root, Uuid::new_v4(), &s, Some(&seal)).is_err());
    Ok(())
}
#[test]
fn restart_retains_ids_and_replacement_refuses_cancel() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let lib = seed(tmp.path())?;
    let job = submit(&lib, &select("aegean-cities", 0)?)?;
    job.transition(&*lib.db.try_lock()?, "queued", "downloading")?;
    drop(lib);
    let lib = Library::new(tmp.path().to_owned())?;
    let items = queue::Queue::Live(&*lib.db.try_lock()?).snapshot()?;
    assert_eq!(items[0]["id"], job.id);
    assert_eq!(items[0]["phase"], "paused");
    let active = action(&lib, &job.id, "resume")?.unwrap();
    active.failed(&*lib.db.try_lock()?, "Close your DAW")?;
    assert_eq!(
        queue::Queue::Live(&*lib.db.try_lock()?).snapshot()?[0]["phase"],
        "waiting"
    );
    let retry = action(&lib, &job.id, "retry")?.unwrap();
    retry.transition(&*lib.db.try_lock()?, "queued", "verifying")?;
    retry.transition(&*lib.db.try_lock()?, "verifying", "replacing")?;
    assert!(action(&lib, &job.id, "cancel").is_err());
    Ok(())
}

#[derive(Default)]
pub(crate) struct Rehearsal {
    hold: bool,
    corrupt: bool,
    offset: AtomicU64,
    checkpoint: tokio::sync::Notify,
}
impl Rehearsal {
    pub(super) async fn transfer(
        &self,
        lib: &Library,
        job: &Attempt,
        plan: &Plan,
        data: &mut Partial<'_>,
    ) -> Result<()> {
        let Some(part) = data.current() else {
            assert_eq!(data.received, plan.build.archive_bytes);
            return Ok(());
        };
        let id = part
            .asset_name
            .strip_prefix("mg-")
            .unwrap()
            .split("-v")
            .next()
            .unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(if plan.build.entry.is_some() {
            "../.tools/live/out"
        } else {
            "../.tools/v4/out"
        });
        let mut file = File::open(root.join(id).join(&plan.tag).join(&part.asset_name))?;
        self.offset.store(data.offset(), Ordering::Relaxed);
        file.seek(SeekFrom::Start(data.offset()))?;
        let mut buf = vec![0; 1 << 20];
        loop {
            let len = file.read(&mut buf)?;
            if len == 0 {
                break;
            }
            if self.corrupt {
                buf[0] ^= 1;
            }
            data.write_chunk(&buf[..len], Some("\"recorded\""))?;
            if self.hold && id == "aegean-cities" {
                lib.checkpoint(job, data, 1024).await?;
                self.checkpoint.notify_one();
                std::future::pending::<()>().await;
            }
        }
        lib.checkpoint(job, data, 0).await
    }
}

#[tokio::test]
#[ignore = "uses locally archived signed game packages"]
async fn signed_archives_pause_switch_restart_and_retry() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut lib = seed(tmp.path())?;
    lib.rehearsal = Some(Rehearsal {
        hold: true,
        ..Default::default()
    });
    let first = submit(&lib, &select("aegean-cities", 1)?)?;
    let first_id = first.id.clone();
    let second = submit(&lib, &select("heavy-ordnance", 0)?)?;
    let second_id = second.id.clone();
    let queued = submit(&lib, &select("star-smuggler", 0)?)?;
    let (stopped, other) = tokio::join!(lib.run_job(first), async {
        tokio::time::timeout(
            std::time::Duration::from_secs(3),
            lib.rehearsal.as_ref().unwrap().checkpoint.notified(),
        )
        .await?;
        assert!(lib.barrier.try_write().is_err());
        assert_eq!(
            lib.catalog_snapshot().await["operations"][0]["bytes"],
            1 << 20
        );
        action(&lib, &first_id, "pause")?;
        action(&lib, &queued.id, "cancel")?;
        lib.run_job(second).await
    });
    other?;
    assert!(stopped.is_err());
    drop(lib);
    let mut lib = Library::new(tmp.path().to_owned())?;
    lib.rehearsal = Some(Default::default());
    lib.run_job(action(&lib, &first_id, "resume")?.unwrap())
        .await?;
    assert_eq!(
        lib.rehearsal
            .as_ref()
            .unwrap()
            .offset
            .load(Ordering::Relaxed),
        1 << 20
    );
    let next = submit(&lib, &select("aegean-cities", 0)?)?;
    let id = next.id.clone();
    lib.rehearsal.as_mut().unwrap().corrupt = true;
    assert!(lib.run_job(next).await.is_err());
    assert_eq!(
        current(&*lib.db.try_lock()?, "aegean-cities")?,
        Some(select("aegean-cities", 1)?.tag)
    );
    lib.rehearsal.as_mut().unwrap().corrupt = false;
    lib.run_job(action(&lib, &id, "retry")?.unwrap()).await?;
    let db = lib.db.try_lock()?;
    let items = queue::Queue::Live(&db).snapshot()?;
    for key in [first_id, second_id, id] {
        assert!(
            items
                .iter()
                .any(|row| row["id"] == key && row["phase"] == "complete")
        );
    }
    assert_eq!(
        current(&db, "aegean-cities")?,
        Some(select("aegean-cities", 0)?.tag)
    );
    assert!(!lib.root.join(select("aegean-cities", 1)?.digest).exists());
    Ok(())
}

#[tokio::test]
#[ignore = "uses locally archived signed VST3 packages"]
async fn signed_plugin_package_and_local_restore() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().canonicalize()?;
    let mut lib = Library::new(root.join("Library/Application Support/test/developer-v1"))?;
    lib.rehearsal = Some(Default::default());
    let lib = Arc::new(lib);
    plugins::dispatch(&lib, plugins::Action::Snapshot {}).await?;
    let raw = include_bytes!("../../../../tests/fixtures/plugins-signed.json");
    plugins::update_feed(&*lib.db.try_lock()?, raw.to_vec())?;
    let data = plugins::read_catalog(&*lib.db.try_lock()?, &lib.root)?;
    let p = data["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == "lattice")
        .unwrap();
    assert!(Path::new(p["path"].as_str().unwrap()).starts_with(&root));
    let selection = |index: usize| jobs::Selection {
        product: "plugins:lattice".into(),
        tag: p["versions"][index]["tag"].as_str().unwrap().into(),
        digest: p["versions"][index]["digest"].as_str().unwrap().into(),
        automatic: false,
        batch: false,
    };
    let first = selection(2);
    lib.run_job(submit(&lib, &first)?).await?;
    let dest = Path::new(p["path"].as_str().unwrap());
    let seal = review(&*lib.db.try_lock()?, &first.product)?;
    lib.maintain(
        first.product.clone(),
        maintenance::Action::Reveal,
        first.digest.clone(),
        seal.clone(),
    )
    .await?;
    fs::rename(dest, root.join("removed-plugin"))?;
    lib.maintain(
        first.product.clone(),
        maintenance::Action::Repair,
        first.digest.clone(),
        seal,
    )
    .await?;
    assert!(dest.exists());
    let mut update = selection(0);
    update.automatic = true;
    assert!(submit(&lib, &update).is_err());
    plugins::dispatch(
        &lib,
        plugins::Action::Setting {
            id: "lattice".into(),
            setting: "auto".into(),
            enabled: true,
        },
    )
    .await?;
    update.automatic = p["versions"][0]["approved"] == true;
    let job = submit(&lib, &update)?;
    let id = job.id.clone();
    plugins::HOST_BUSY.set(true);
    let blocked = lib.run_job(job).await;
    plugins::HOST_BUSY.set(false);
    assert!(blocked.unwrap_err().to_string().contains("Close your DAW"));
    assert!(
        lib.db
            .try_lock()?
            .prepare("SELECT 1 FROM mg_jobs WHERE operation=? AND state='waiting'")?
            .exists([&id])?
    );
    lib.run_job(action(&lib, &id, "retry")?.unwrap()).await?;
    // Even a completely withdrawn product must remain locally manageable.
    lib.db
        .try_lock()?
        .execute("DELETE FROM feed WHERE id=2", [])?;
    let local = plugins::read_catalog(&*lib.db.try_lock()?, &lib.root)?;
    assert_eq!(local["plugins"][0]["versions"], json!([]));
    assert_eq!(local["plugins"][0]["offlineBackup"]["digest"], first.digest);
    plugins::dispatch(
        &lib,
        plugins::Action::Change {
            id: "lattice".into(),
            operation: "restore".into(),
            digest: first.digest.clone(),
        },
    )
    .await?;
    let db = lib.db.try_lock()?;
    let items = queue::Queue::Live(&db).snapshot()?;
    assert_eq!(items.len(), 4);
    assert_eq!(items[1]["action"], "repair");
    assert!(items.iter().all(|r| r["phase"] == "complete"));
    assert_eq!(items[3]["action"], "restore");
    assert_eq!(items[3]["total"], 0);
    assert_eq!(
        items[2]["action"],
        if update.automatic { "auto" } else { "update" }
    );
    let fresh = plugins::read_catalog(&db, &lib.root)?;
    let state = &fresh["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == "lattice")
        .unwrap()["state"];
    assert_eq!(state["active"], first.digest);
    assert_eq!(state["pin"], true);
    Ok(())
}

#[tokio::test]
#[ignore = "uses locally archived signed game packages"]
async fn interrupted_replacement_recovers_the_right_tree() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut lib = seed(tmp.path())?;
    lib.rehearsal = Some(Default::default());
    let old = select("aegean-cities", 1)?;
    let next = select("aegean-cities", 0)?;
    lib.run_job(submit(&lib, &old)?).await?;
    for committed in [false, true] {
        let job = submit(&lib, &next)?;
        // Stop after the file move, either before publishing the new receipt
        // or just before retiring the committed cleanup journal.
        lib.db.try_lock()?.execute_batch(if committed {
            "CREATE TEMP TRIGGER stop BEFORE DELETE ON mg_game_cleanup WHEN (SELECT phase FROM mg_operations WHERE id=OLD.operation)='complete' BEGIN SELECT RAISE(ABORT,'interrupted'); END;"
        }else{
            "CREATE TEMP TRIGGER stop BEFORE INSERT ON installed BEGIN SELECT RAISE(ABORT,'interrupted'); END;"
        })?;
        assert!(lib.run_job(job).await.is_err());
        drop(lib);
        lib = Library::new(tmp.path().to_owned())?;
        lib.rehearsal = Some(Default::default());
        let (keep, remove) = if committed {
            (&next, &old)
        } else {
            (&old, &next)
        };
        let db = lib.db.try_lock()?;
        assert_eq!(current(&db, "aegean-cities")?.as_ref(), Some(&keep.tag));
        assert!(lib.root.join(&keep.digest).exists());
        assert!(!lib.root.join(&remove.digest).exists());
        assert!(!db.prepare("SELECT 1 FROM mg_game_cleanup")?.exists([])?);
    }
    Ok(())
}

#[test]
fn version_three_upgrade_preserves_feed_deadlines_and_jobs() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let lib = seed(tmp.path())?;
    let job = submit(&lib, &select("heavy-ordnance", 0)?)?;
    lib.db.try_lock()?.execute_batch(
        "DROP TABLE mg_cleanup_inventory;
        DROP TABLE mg_game_policy;
        ALTER TABLE mg_feeds DROP COLUMN failures;
        INSERT INTO mg_feeds VALUES(1,123,456);
        UPDATE mg_schema SET version=3;",
    )?;
    drop(lib);
    let lib = Library::new(tmp.path().into())?;
    let db = lib.db.try_lock()?;
    assert!(
        db.prepare("SELECT 1 FROM mg_feeds WHERE success=123 AND retry=456 AND failures=0")?
            .exists([])?
    );
    job.resolve(&db, &lib.root)?;
    Ok(())
}

#[test]
fn upgrade_retains_history_and_expired_work_requires_new_review() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().canonicalize()?;
    let lib = seed(&root)?;
    {
        let db = lib.db.try_lock()?;
        let tx = db.unchecked_transaction()?;
        let id = queue::begin(&tx, "games:prior", "Prior", "uninstall")?;
        queue::finish(&tx, &id, true)?;
        tx.execute_batch("DROP TABLE mg_cleanup_inventory;DROP TABLE mg_game_policy;DROP TABLE mg_saved;DROP TABLE mg_preferences;DROP TABLE mg_feeds;DROP TABLE mg_jobs;UPDATE mg_schema SET version=1;")?;
        tx.commit()?;
    }
    drop(lib);
    let lib = Library::new(root)?;
    let job = submit(&lib, &select("aegean-cities", 0)?)?;
    let db = lib.db.try_lock()?;
    assert_eq!(queue::Queue::Live(&db).snapshot()?.len(), 2);
    db.execute("UPDATE mg_jobs SET expires=0", [])?;
    assert!(job.resolve(&db, &lib.root).is_err());
    let control: Message =
        serde_json::from_value(json!({"command":"control","operationId":job.id,"action":"pause"}))?;
    assert!(matches!(
        control,
        Message::Read(super::super::Read::Control { .. })
    ));
    Ok(())
}

#[tokio::test]
#[ignore = "uses locally archived signed game packages"]
async fn batch_is_atomic_then_repairs_and_restores_after_withdrawal() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut lib = seed(tmp.path())?;
    lib.rehearsal = Some(Default::default());
    let old = select("heavy-ordnance", 1)?;
    let next = select("heavy-ordnance", 0)?;
    lib.run_job(submit(&lib, &old)?).await?;
    let make = |s: &Selection, consent| -> Result<BatchEntry> {
        Ok(BatchEntry {
            product: s.product.clone(),
            tag: s.tag.clone(),
            digest: s.digest.clone(),
            request_id: Uuid::new_v4(),
            consent,
            review: review(&*lib.db.try_lock()?, &s.product)?,
        })
    };
    for entries in [
        vec![make(&next, false)?],
        vec![
            make(&next, true)?,
            make(&select("aegean-cities", 0)?, true)?,
        ],
    ] {
        let db = lib.db.try_lock()?;
        assert!(authorize_batch(&lib, &db, entries).is_err());
        assert_eq!(queue::Queue::Live(&db).snapshot()?.len(), 1);
    }
    let entries = vec![make(&next, true)?];
    let (_, mut jobs) = authorize_batch(&lib, &*lib.db.try_lock()?, entries)?;
    lib.run_job(jobs.pop().unwrap()).await?;
    lib.db.try_lock()?.execute("DELETE FROM feed", [])?;
    let snapshot = lib.catalog_snapshot().await;
    let p = &snapshot["products"][0];
    assert_eq!(p["localBackup"]["digest"], old.digest);
    assert_eq!(p["releases"], json!([]));
    let b = installed(&*lib.db.try_lock()?, "heavy-ordnance")?.unwrap();
    let path = lib
        .root
        .join(&next.digest)
        .join(&b.root_name)
        .join(b.entry.as_ref().unwrap());
    fs::remove_file(&path)?;
    let seal = p["review"].as_str().unwrap().to_owned();
    let repair = lib.maintain(
        next.product.clone(),
        maintenance::Action::Repair,
        next.digest.clone(),
        seal.clone(),
    );
    let (fixed, ()) = tokio::join!(biased;repair,async {
        let db=lib.db.try_lock().expect("repair must release the database");
        let items=queue::Queue::Live(&db).snapshot().unwrap();
        assert_eq!(items[0]["phase"],"verifying");
        assert_eq!(items[0]["actions"],json!([]));
    });
    fixed?;
    assert!(path.is_file());
    lib.check(&b)?;
    fs::write(&path, b"customized")?;
    let outcome = lib
        .maintain(
            next.product.clone(),
            maintenance::Action::Restore,
            old.digest.clone(),
            seal,
        )
        .await?;
    let saved = Path::new(outcome["preserved"].as_str().unwrap());
    assert_eq!(
        fs::read(saved.join(&b.root_name).join(b.entry.as_ref().unwrap()))?,
        b"customized"
    );
    let snapshot = lib.catalog_snapshot().await;
    assert_eq!(snapshot["products"][0]["activeDigest"], old.digest);
    assert_eq!(snapshot["products"][0]["details"]["policy"]["pin"], true);
    assert_eq!(
        snapshot["products"][0]["localBackup"]["digest"],
        next.digest
    );
    Ok(())
}

#[tokio::test]
async fn retry_cleanup_without_catalog_or_installation() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let lib = Library::new(tmp.path().to_owned())?;
    let build = select("heavy-ordnance", 0)?;
    let id = {
        let db = lib.db.try_lock()?;
        let tx = db.unchecked_transaction()?;
        let op = queue::begin(&tx, &build.product, "Withdrawn", "uninstall")?;
        tx.execute(
            "INSERT INTO mg_game_cleanup VALUES('heavy-ordnance',?,?,?,'1','1')",
            params![op, build.tag, GAMES],
        )?;
        queue::finish(&tx, &op, true)?;
        tx.commit()?;
        op
    };
    let snapshot = lib.catalog_snapshot().await;
    assert_eq!(snapshot["products"], json!([]));
    assert_eq!(snapshot["operations"][0]["actions"], json!(["retry"]));
    assert!(
        lib.control(Uuid::new_v4().to_string(), "retry")
            .await
            .is_err()
    );
    assert!(lib.control(id.clone(), "retry").await?.is_none());
    assert_eq!(
        lib.catalog_snapshot().await["operations"][0]["phase"],
        "complete"
    );
    assert!(lib.control(id, "retry").await.is_err());
    Ok(())
}

#[tokio::test]
async fn batch_outcomes_survive_recent_history_truncation() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let lib = Library::new(tmp.path().to_owned())?;
    let mut ids = vec![];
    {
        let db = lib.db.try_lock()?;
        let tx = db.unchecked_transaction()?;
        for i in 0..11 {
            let id = queue::begin(&tx, &format!("games:pilot{i}"), "Pilot", "update")?;
            queue::finish(&tx, &id, true)?;
            ids.push(id);
        }
        tx.commit()?;
    }
    lib.changes.lock().await.batch_ids = ids.clone();
    let snapshot = lib.catalog_snapshot().await;
    assert_eq!(snapshot["operations"].as_array().unwrap().len(), 10);
    for id in ids {
        assert_eq!(snapshot["batchOutcomes"][&id], "complete");
    }
    Ok(())
}

#[tokio::test]
#[ignore = "uses locally archived signed packages in disposable profiles"]
async fn extra_folder_blocks_removal_and_update_before_commit() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut lib = seed(tmp.path())?;
    lib.rehearsal = Some(Default::default());
    let id = "heavy-ordnance";
    let old = select(id, 1)?;
    lib.run_job(submit(&lib, &old)?).await?;
    let extra = lib.root.join(&old.digest).join("empty-cache");
    fs::create_dir(&extra)?;
    let err = lib
        .handle(Request::Uninstall {
            id: id.into(),
            tag: old.tag.clone(),
        })
        .await
        .unwrap_err();
    assert!(err.to_string().contains("empty-cache"));
    let update = submit(&lib, &select(id, 0)?)?;
    let op = update.id.clone();
    let err = lib.run_job(update).await.unwrap_err();
    assert!(err.to_string().contains("empty-cache"));
    action(&lib, &op, "cancel")?;
    drop(lib);

    let lib = Library::new(tmp.path().into())?;
    let db = lib.db.try_lock()?;
    assert_eq!(current(&db, id)?, Some(old.tag));
    assert!(extra.is_dir());
    assert!(!db.prepare("SELECT 1 FROM mg_game_cleanup")?.exists([])?);
    assert!(
        db.prepare("SELECT 1 FROM mg_saved WHERE digest=?")?
            .exists([old.digest])?
    );
    lib.check(&installed(&db, id)?.unwrap())?;
    Ok(())
}

#[tokio::test]
#[ignore = "uses locally archived signed game packages"]
async fn restart_finishes_stranded_uninstall_and_preserves_extra_folders() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut lib = seed(tmp.path())?;
    lib.rehearsal = Some(Default::default());
    let id = "heavy-ordnance";
    let old = select(id, 1)?;
    lib.run_job(submit(&lib, &old)?).await?;
    let path = lib.root.join(&old.digest);
    // Interrupt just after the receipt commit to reproduce an old library.
    lib.db.try_lock()?.execute_batch(
        "CREATE TEMP TRIGGER stop BEFORE INSERT ON mg_cleanup_inventory
         BEGIN SELECT RAISE(ABORT,'interrupted'); END;",
    )?;
    let interrupted = lib
        .handle(Request::Uninstall {
            id: id.into(),
            tag: old.tag.clone(),
        })
        .await
        .unwrap_err();
    assert!(interrupted.to_string().contains("interrupted"));
    let extra = Path::new("empty-cache/nested");
    fs::create_dir_all(path.join(extra))?;
    drop(lib);

    let lib = Library::new(tmp.path().into())?;
    assert!(!path.exists());
    let saved = lib
        .root
        .read_dir()?
        .filter_map(|entry| entry.ok())
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("recovered-")
        })
        .unwrap()
        .path();
    assert!(saved.join(extra).is_dir());
    assert!(!saved.join("inventory.json").exists());
    let db = lib.db.try_lock()?;
    assert!(!db.prepare("SELECT 1 FROM mg_game_cleanup")?.exists([])?);
    assert!(
        !db.prepare("SELECT 1 FROM mg_cleanup_inventory")?
            .exists([])?
    );
    assert_eq!(
        queue::Queue::Live(&db).snapshot()?.last().unwrap()["phase"],
        "complete"
    );
    assert_eq!(old.plan(&db, &lib.root)?.action, "install");
    Ok(())
}

#[tokio::test]
#[ignore = "uses locally archived signed packages in disposable profiles"]
async fn failed_plugin_verify_and_repair_refresh_cached_conflicts() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().canonicalize()?;
    let mut lib = Library::new(root.join("Library/Application Support/test/developer-v1"))?;
    lib.rehearsal = Some(Default::default());
    let lib = Arc::new(lib);
    plugins::dispatch(&lib, plugins::Action::Snapshot {}).await?;
    let raw = include_bytes!("../../../../tests/fixtures/plugins-signed.json");
    plugins::update_feed(&*lib.db.try_lock()?, raw.to_vec())?;
    let product = |view: Value| {
        view["products"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == "plugins:lattice")
            .unwrap()
            .clone()
    };
    let before = product(lib.catalog_snapshot().await);
    let r = &before["details"]["versions"][2];
    let s = Selection {
        product: "plugins:lattice".into(),
        tag: r["tag"].as_str().unwrap().into(),
        digest: r["digest"].as_str().unwrap().into(),
        automatic: false,
        batch: false,
    };
    lib.run_job(submit(&lib, &s)?).await?;
    let installed = product(lib.catalog_snapshot().await);
    let dest = Path::new(installed["details"]["path"].as_str().unwrap());
    assert!(dest.starts_with(&root));
    let extra = dest.join("unexpected");
    let maintain = |action| {
        lib.maintain(
            s.product.clone(),
            action,
            s.digest.clone(),
            installed["review"].as_str().unwrap().into(),
        )
    };
    for (action, missing_record) in [
        (maintenance::Action::Verify, false),
        (maintenance::Action::Repair, false),
        (maintenance::Action::Repair, true),
    ] {
        // Modify only the temporary installation after warming the cache.
        assert_eq!(
            product(lib.catalog_snapshot().await)["details"]["conflict"],
            ""
        );
        fs::write(&extra, b"external change")?;
        if missing_record {
            // Repair can also fail before its worker starts.
            lib.db
                .try_lock()?
                .execute("DELETE FROM mg_saved WHERE product=?", [&s.product])?;
        }
        assert!(maintain(action).await.is_err());
        let now = product(lib.catalog_snapshot().await);
        assert!(
            now["details"]["conflict"]
                .as_str()
                .is_some_and(|s| !s.is_empty())
        );
        assert!(
            !now["actions"]
                .as_array()
                .unwrap()
                .contains(&json!("uninstall"))
        );
        assert_eq!(fs::read(&extra)?, b"external change");
        fs::remove_file(&extra)?;
        maintain(maintenance::Action::Verify).await?;
    }
    assert_eq!(
        product(lib.catalog_snapshot().await)["details"]["conflict"],
        ""
    );
    Ok(())
}

#[tokio::test]
#[ignore = "uses locally archived signed packages in disposable profiles"]
async fn resumed_schema_two_downgrade_pins_despite_switch_label() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let id = "heavy-ordnance";
    let mut lib = seed(tmp.path())?;
    lib.rehearsal = Some(Default::default());
    let older = select(id, 1)?;
    let newer = select(id, 0)?;
    lib.run_job(submit(&lib, &newer)?).await?;
    let job = submit(&lib, &older)?;
    {
        let db = lib.db.try_lock()?;
        // Recreate a schema 2 authorization, which used "switch" for both
        // upgrade and downgrade. Exercise the real migration and resume.
        let mut legacy = older.plan(&db, &lib.root)?;
        assert_eq!(legacy.action, "rollback");
        legacy.action = "switch".into();
        let expires = db.query_row(
            "SELECT expires FROM mg_jobs WHERE operation=?",
            [&job.id],
            |r| r.get(0),
        )?;
        let seal = binding(&db, &older, &legacy, expires)?;
        db.execute(
            "UPDATE mg_jobs SET binding=? WHERE operation=?",
            params![seal, job.id],
        )?;
        db.execute(
            "UPDATE mg_operations SET action='switch' WHERE id=?",
            [&job.id],
        )?;
        db.execute_batch("DROP TABLE mg_cleanup_inventory;DROP TABLE mg_game_policy;DROP TABLE mg_saved;DROP TABLE mg_preferences;DROP TABLE mg_feeds;UPDATE mg_schema SET version=2;")?;
    }
    drop(lib);
    let mut lib = Library::new(tmp.path().into())?;
    lib.rehearsal = Some(Default::default());
    lib.handle(Request::GameSetting {
        id: id.into(),
        setting: GameSetting::Auto,
        enabled: true,
    })
    .await?;
    let resumed = action(&lib, &job.id, "resume")?.unwrap();
    assert_eq!(
        resumed.resolve(&*lib.db.try_lock()?, &lib.root)?.1.action,
        "rollback"
    );
    lib.run_job(resumed).await?;
    let db = lib.db.try_lock()?;
    assert_eq!(current(&db, id)?, Some(older.tag));
    let policy = games::policy(&db, id)?;
    let offer = games::automatic(&db, verify(GAMES)?.game(id)?)?;
    assert!(policy.pin && policy.auto && offer.is_none());
    Ok(())
}

#[test]
fn automatic_uses_authenticated_receipt_when_installed_tag_disappears() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let id = "heavy-ordnance";
    let lib = seed(tmp.path())?;
    let older = select(id, 1)?;
    let newer = select(id, 0)?;
    let db = lib.db.try_lock()?;
    db.execute(
        "INSERT INTO installed VALUES(?,?,?)",
        params![id, older.tag, GAMES],
    )?;
    games::set_policy(&db, id, GameSetting::Auto, true)?;
    let mut game = verify(GAMES)?
        .games
        .into_iter()
        .find(|g| g.id == id)
        .unwrap();
    assert_eq!(games::automatic(&db, &game)?.unwrap().tag, newer.tag);
    // Model a new catalog dropping the installed tag. Keep the authenticated
    // installation and the compatible update from the original input.
    game.versions.retain(|r| r.tag != older.tag);
    assert_eq!(game.versions.len(), 1);
    assert_eq!(installed(&db, id)?.unwrap().archive_sha256, older.digest);
    assert_eq!(games::automatic(&db, &game)?.unwrap().tag, newer.tag);
    game.versions[0].beta = true;
    assert!(games::automatic(&db, &game)?.is_none());
    game.versions[0].beta = false;
    db.execute("UPDATE installed SET receipt=x'00'", [])?;
    assert!(games::automatic(&db, &game).is_err());
    Ok(())
}

#[tokio::test]
async fn automatic_reports_errors_per_game_and_skips_declined_builds_quietly() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let lib = Arc::new(seed(tmp.path())?);
    let id = "heavy-ordnance";
    let old = select(id, 1)?;
    let next = select(id, 0)?;
    {
        let db = lib.db.try_lock()?;
        db.execute(
            "INSERT INTO installed VALUES(?,?,?)",
            params![id, old.tag, GAMES],
        )?;
        games::set_policy(&db, id, GameSetting::Auto, true)?;
    }
    fs::create_dir(lib.root.join(&next.digest))?;
    lib.schedule_game_updates().await?;
    let snapshot = lib.catalog_snapshot().await;
    let row = snapshot["products"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == next.product)
        .unwrap();
    assert!(
        row["details"]["note"]
            .as_str()
            .unwrap()
            .contains("installation folder")
    );
    assert!(snapshot["feeds"][0]["warning"].is_null());
    lib.maintain(
        next.product.clone(),
        maintenance::Action::Decline,
        next.digest.clone(),
        row["review"].as_str().unwrap().into(),
    )
    .await?;
    assert!(lib.changes.lock().await.game_notes.is_empty());
    lib.schedule_game_updates().await?;
    assert!(lib.changes.lock().await.game_notes.is_empty());
    assert_eq!(lib.catalog_snapshot().await["operations"], json!([]));
    lib.maintain(
        next.product.clone(),
        maintenance::Action::Reapprove,
        next.digest.clone(),
        row["review"].as_str().unwrap().into(),
    )
    .await?;
    fs::remove_dir(lib.root.join(&next.digest))?;
    let job = submit(&lib, &next)?;
    lib.schedule_game_updates().await?;
    assert!(lib.changes.lock().await.game_notes.is_empty());
    let operations = lib.catalog_snapshot().await["operations"].clone();
    assert_eq!(operations.as_array().unwrap().len(), 1);
    assert_eq!(operations[0]["id"], job.id);
    Ok(())
}

#[tokio::test]
#[ignore = "uses locally archived signed packages in disposable profiles"]
async fn online_rollback_pins_across_restart() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let id = "heavy-ordnance";
    let mut lib = seed(tmp.path())?;
    lib.rehearsal = Some(Default::default());
    let older = select(id, 1)?;
    let newer = select(id, 0)?;
    lib.run_job(submit(&lib, &newer)?).await?;
    lib.handle(Request::GameSetting {
        id: id.into(),
        setting: GameSetting::Auto,
        enabled: true,
    })
    .await?;
    lib.run_job(submit(&lib, &older)?).await?;
    drop(lib);
    let lib = Library::new(tmp.path().into())?;
    let db = lib.db.try_lock()?;
    assert_eq!(current(&db, id)?, Some(older.tag));
    let p = games::policy(&db, id)?;
    assert!(p.auto && p.pin);
    assert!(games::automatic(&db, verify(GAMES)?.game(id)?)?.is_none());
    Ok(())
}

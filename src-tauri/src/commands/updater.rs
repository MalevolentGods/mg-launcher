use super::*;

impl Session {
    fn launcher_version(&self) -> Result<String> {
        let db = self.db.conn();
        db.execute_batch("CREATE TABLE IF NOT EXISTS fixture_launcher(id INTEGER PRIMARY KEY CHECK(id=1),version TEXT NOT NULL) STRICT;
          INSERT OR IGNORE INTO fixture_launcher VALUES(1,'0.1.0');
          CREATE TABLE IF NOT EXISTS fixture_package(id INTEGER PRIMARY KEY CHECK(id=1),version TEXT NOT NULL,digest TEXT NOT NULL,payload BLOB NOT NULL) STRICT;")?;
        Ok(
            db.query_row("SELECT version FROM fixture_launcher WHERE id=1", [], |r| {
                r.get(0)
            })?,
        )
    }
    fn approved(&self, id: Uuid, digest: &str) -> bool {
        self.offer
            .as_ref()
            .is_some_and(|(known, hash)| *known == id && hash == digest)
    }
    fn idle(&self) -> Result<bool> {
        Ok(!self
            .db
            .conn()
            .prepare(
                "SELECT 1 FROM operations WHERE phase NOT IN
            ('paused','cancelled','failed','complete','waiting')",
            )?
            .exists([])?)
    }
    fn activate(&self, current: &str, offer: &crate::updater::Offer) -> Result<()> {
        // Version and inert package become visible together, including after a crash.
        let db = self.db.conn();
        db.cache_flush()?;
        let tx = db.unchecked_transaction()?;
        if tx.execute(
            "UPDATE fixture_launcher SET version=? WHERE id=1 AND version=?",
            params![offer.version, current],
        )? != 1
        {
            return Err(Error::Conflict);
        }
        #[cfg(test)]
        if std::env::var("MG_PHASE").as_deref() == Ok("crash-launcher") {
            // Force dirty pages to disk and bypass transaction destructors.
            db.cache_flush()?;
            std::process::exit(86);
        }
        tx.execute(
            "INSERT OR REPLACE INTO fixture_package VALUES(1,?,?,?)",
            params![offer.version, catalog::sha(&offer.payload), offer.payload],
        )?;
        tx.commit()?;
        Ok(())
    }
}
impl Desktop {
    pub(super) async fn launcher(&self, apply: Option<Uuid>) -> Reply {
        let current = self.session.lock().await.launcher_version()?;
        let Some(offer) =
            crate::updater::check(&current).map_err(|_| fail(Code::IntegrityFailure))?
        else {
            self.session.lock().await.offer = None;
            return if apply.is_some() {
                Err(fail(Code::StaleQuote))
            } else {
                Ok(Value::Null)
            };
        };
        if let Some(id) = apply {
            let s = self.session.lock().await;
            if !s.approved(id, &offer.digest) {
                return Err(fail(Code::StaleQuote));
            }
            if !s.idle()?
                || self.refreshing.load(Ordering::SeqCst)
                || self.slots.available_permits() != TRANSFER_SLOTS as usize
            {
                return Err(fail(Code::Busy));
            }
        }
        // Network waits never hold the session lock or worker permits.
        if let Some(client) = &self.updater {
            crate::updater::fetch(client, &offer, apply.is_some())
                .await
                .map_err(|e| match e {
                    Error::Io(_) => fail(Code::Offline),
                    _ => fail(Code::IntegrityFailure),
                })?;
        } else if !cfg!(test) {
            return Err(fail(Code::Unsupported));
        }
        let mut s = self.session.lock().await;
        if s.launcher_version()? != current {
            return Err(fail(Code::StaleQuote));
        }
        if let Some(id) = apply {
            if !s.approved(id, &offer.digest) {
                return Err(fail(Code::StaleQuote));
            }
            let _slots = self
                .slots
                .try_acquire_many(TRANSFER_SLOTS)
                .map_err(|_| fail(Code::Busy))?;
            if self.refreshing.load(Ordering::SeqCst) || !s.idle()? {
                return Err(fail(Code::Busy));
            }
            s.activate(&current, &offer)?;
            s.offer = None;
            s.emit();
            return Ok(json!("simulated"));
        }
        let id = Uuid::new_v4();
        s.offer = Some((id, offer.digest));
        Ok(json!({"version":offer.version,"notes":offer.notes,"updateId":id}))
    }
}

use super::*;
impl Session {
    pub(super) fn launcher(&mut self, apply: Option<Uuid>) -> Reply {
        self.db.conn().execute_batch("CREATE TABLE IF NOT EXISTS fixture_launcher(id INTEGER PRIMARY KEY CHECK(id=1),version TEXT NOT NULL) STRICT;INSERT OR IGNORE INTO fixture_launcher VALUES(1,'0.1.0');").map_err(Error::from)?;
        let current: String = self
            .db
            .conn()
            .query_row("SELECT version FROM fixture_launcher", [], |r| r.get(0))
            .map_err(Error::from)?;
        let Some(offer) =
            crate::updater::check(&current).map_err(|_| fail(Code::IntegrityFailure))?
        else {
            self.offer = None;
            return if apply.is_some() {
                Err(fail(Code::StaleQuote))
            } else {
                Ok(Value::Null)
            };
        };
        if let Some(id) = apply {
            if self.offer.as_ref() != Some(&(id, offer.digest)) {
                return Err(fail(Code::StaleQuote));
            }
            // Transfers sync payloads before committing their cursors. Flush
            // SQLite while the session and all worker permits are held.
            let db = self.db.conn();
            db.cache_flush().map_err(Error::from)?;
            let changed = db
                .execute(
                    "UPDATE fixture_launcher SET version=? WHERE id=1 AND version=?
                 AND NOT EXISTS (SELECT 1 FROM operations WHERE phase NOT IN
                 ('paused','cancelled','failed','complete','waiting'))",
                    params![offer.version, current],
                )
                .map_err(Error::from)?;
            if changed != 1 {
                return Err(fail(Code::Busy));
            }
            self.offer = None;
            self.emit();
            return Ok(json!("simulated"));
        }
        let id = Uuid::new_v4();
        self.offer = Some((id, offer.digest));
        Ok(json!({"version":offer.version,"notes":offer.notes,"updateId":id}))
    }
}

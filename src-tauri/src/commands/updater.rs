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
            if self.db.conn().prepare("SELECT 1 FROM operations WHERE phase NOT IN ('paused','cancelled','failed','complete','waiting')").map_err(Error::from)?.exists([]).map_err(Error::from)?{return Err(fail(Code::Busy))}
            self.db
                .conn()
                .execute("UPDATE fixture_launcher SET version=?", [offer.version])
                .map_err(Error::from)?;
            self.offer = None;
            self.emit();
            return Ok(json!("simulated"));
        }
        let id = Uuid::new_v4();
        self.offer = Some((id, offer.digest));
        Ok(json!({"version":offer.version,"notes":offer.notes,"updateId":id}))
    }
}

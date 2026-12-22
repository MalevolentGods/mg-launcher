use super::*;
use manager::{queue, transfer};

use std::time::Instant;
impl Session {
    pub(super) fn valid_attempt(&self, op: Uuid, attempt: i64, phase: &str) -> Result<bool> {
        Ok(self.db.conn().prepare("SELECT 1 FROM queue_state q JOIN operations o ON q.operation=o.id WHERE id=? AND attempt=? AND phase=?")?.exists(params![op.to_string(),attempt,phase])?)
    }
}
impl Desktop {
    pub(super) async fn control(&self, op: Uuid, action: Control) -> Reply {
        if matches!(action, Control::Retry) {
            let integrity = self
                .session
                .lock()
                .await
                .db
                .conn()
                .prepare(
                    "SELECT 1 FROM operations WHERE id=? AND phase='failed' AND error='integrity'",
                )
                .map_err(Error::from)?
                .exists([op.to_string()])
                .map_err(Error::from)?;
            if integrity {
                if self.refreshing.load(Ordering::SeqCst) {
                    return Err(fail(Code::Busy));
                }
                self.refresh().await?;
            }
        }
        let mut s = self.session.lock().await;
        if matches!(action, Control::Cancel) && manager::update::decline(&mut s.db, op)? {
            s.emit();
            return Ok(json!(op));
        }
        let key = op.to_string();
        let (phase, saved, product): (String, String, String) =
            s.db.conn()
                .query_row(
                    "SELECT phase,selection,product FROM operations WHERE id=?",
                    [&key],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .map_err(Error::from)?;
        let name = match action {
            Control::Pause => "pause",
            Control::Resume => "resume",
            Control::Cancel => "cancel",
            Control::Retry => "retry",
        };
        if !queue::actions(&phase).contains(&name) {
            return Err(fail(Code::Conflict));
        }
        if matches!(phase.as_str(), "committed" | "recovering") {
            let profile = s.profile.clone();
            versions::recover(&mut s.db, &profile, &key, &product)?;
            s.emit();
            return Ok(json!(op));
        }
        if matches!(action, Control::Pause | Control::Cancel) {
            let cancel = matches!(action, Control::Cancel);
            s.db.conn()
                .execute(
                    "UPDATE operations SET phase=? WHERE id=?",
                    params![if cancel { "cancelled" } else { "paused" }, key],
                )
                .map_err(Error::from)?;
            if cancel {
                s.db.conn()
                    .execute("DELETE FROM transfers WHERE operation=?", [key])
                    .map_err(Error::from)?;
                transfer::collect(&s.db)?;
            }
            s.emit();
            return Ok(json!(op));
        }
        let (i, b): (Intent, Binding) =
            serde_json::from_str(&saved).map_err(|_| Error::Conflict)?;
        let catalog = FEED.cached(&s.db)?.ok_or(Error::Conflict)?;
        if s.plan(&catalog, &i, versions::Budget::Transfer(op))?
            .binding
            != b
        {
            s.db.conn().execute("UPDATE operations SET phase='cancelled',guidance='Selection changed. Review a new preview.' WHERE id=?",[key]).map_err(Error::from)?;
            s.db.conn()
                .execute("DELETE FROM transfers WHERE operation=?", [op.to_string()])
                .map_err(Error::from)?;
            transfer::collect(&s.db)?;
            s.emit();
            return Err(fail(Code::StaleQuote));
        }
        let attempt =
            s.db.requeue(&key, now() as i64)?
                .ok_or_else(|| fail(Code::Throttled))?;
        s.emit();
        drop(s);
        self.execute(op, i, b, attempt).await
    }
    pub(super) async fn download(
        &self,
        op: Uuid,
        attempt: i64,
        b: &catalog::build::Build,
    ) -> std::result::Result<transfer::Archive, Failure> {
        // A stalled socket must release its queue slot on pause or cancellation.
        let watch = async {
            loop {
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                if !self
                    .session
                    .lock()
                    .await
                    .valid_attempt(op, attempt, "downloading")?
                {
                    return Err(fail(Code::Interrupted));
                }
            }
        };
        tokio::select! {
            result=self.stream_parts(op,attempt,b)=>result,
            stopped=watch=>stopped,
        }
    }
    async fn stream_parts(
        &self,
        op: Uuid,
        attempt: i64,
        b: &catalog::build::Build,
    ) -> std::result::Result<transfer::Archive, Failure> {
        let key = op.to_string();
        let mut data = {
            let s = self.session.lock().await;
            if !s.valid_attempt(op, attempt, "downloading")? {
                return Err(fail(Code::Interrupted));
            }
            transfer::Partial::open(&s.db, &key, b)?
        };
        let mut buffered = Vec::new();
        let mut last = None::<Instant>;
        while let Some(part) = data.current() {
            let mut stream =
                match provider::resume::isolated(part, data.offset(), data.validator.as_deref())
                    .await
                {
                    Ok(stream) => stream,
                    Err(provider::http::Failure::Throttled(delay)) => {
                        let mut s = self.session.lock().await;
                        if s.valid_attempt(op, attempt, "downloading")? {
                            s.db.conn()
                                .execute(
                                    "UPDATE queue_state SET next_try=? WHERE operation=?",
                                    params![
                                        now().saturating_add(delay.clamp(1, 86400)) as i64,
                                        key
                                    ],
                                )
                                .map_err(Error::from)?;
                            s.emit();
                        }
                        return Err(fail(Code::Throttled));
                    }
                    Err(provider::http::Failure::Denied) => {
                        return Err(fail(Code::IntegrityFailure));
                    }
                    Err(_) => return Err(fail(Code::Offline)),
                };
            if stream.offset == 0 && data.offset() != 0 {
                let mut s = self.session.lock().await;
                if !s.valid_attempt(op, attempt, "downloading")? {
                    return Err(fail(Code::Interrupted));
                }
                data.restart(&s.db)?;
                s.progress();
            }
            let initial = data.received;
            let start = Instant::now();
            let mut remaining = part.bytes - stream.offset;
            while let Some(chunk) = stream.next().await.map_err(|_| fail(Code::Interrupted))? {
                remaining = remaining
                    .checked_sub(chunk.len() as u64)
                    .ok_or_else(|| fail(Code::IntegrityFailure))?;
                buffered.extend_from_slice(&chunk);
                let due = last.is_none_or(|t| t.elapsed().as_millis() >= 250);
                // The screenshot service holds the first transfer at 256 KiB.
                // Publish the exact checkpoint even on a split HTTP read.
                #[cfg(feature = "desktop-test")]
                let due = due
                    || (crate::review::capturing()
                        && data.received + buffered.len() as u64 == 256 * 1024);
                if !due && remaining != 0 && buffered.len() < 4 << 20 {
                    continue;
                }
                let mut s = self.session.lock().await;
                if !s.valid_attempt(op, attempt, "downloading")? {
                    return Err(fail(Code::Interrupted));
                }
                data.append(&s.db, &buffered, stream.etag.as_deref())
                    .map_err(|e| match e {
                        Error::Conflict => fail(Code::IntegrityFailure),
                        other => other.into(),
                    })?;
                buffered.clear();
                if due {
                    let speed = ((data.received - initial) as f64
                        / start.elapsed().as_secs_f64().max(0.001))
                        as i64;
                    #[cfg(feature = "desktop-test")]
                    let speed = if crate::review::capturing() {
                        64 * 1024
                    } else {
                        speed
                    };
                    s.db.conn()
                        .execute(
                            "UPDATE queue_state SET speed=? WHERE operation=?",
                            params![speed, key],
                        )
                        .map_err(Error::from)?;
                    last = Some(Instant::now());
                    s.progress();
                }
            }
            if remaining != 0 {
                return Err(fail(Code::Interrupted));
            }
        }
        Ok(data.archive)
    }
}

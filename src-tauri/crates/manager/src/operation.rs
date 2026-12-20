use crate::store::*;
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Queued,
    Downloading,
    Paused,
    Verifying,
    Staging,
    Waiting,
    Prepared,
    Replacing,
    Checking,
    Committed,
    Complete,
    Recovering,
    Failed,
    Cancelled,
}
pub fn transition(from: Phase, to: Phase) -> bool {
    use Phase::*;
    matches!(
        (from, to),
        (Queued, Downloading | Paused | Verifying | Prepared)
            | (Downloading, Paused | Verifying)
            | (Paused, Queued)
            | (Verifying, Staging | Complete)
            | (Staging, Prepared)
            | (
                Queued | Downloading | Paused | Verifying | Staging,
                Waiting | Cancelled | Failed
            )
            | (Waiting, Queued | Cancelled | Recovering)
            | (Prepared, Replacing)
            | (Replacing, Checking)
            | (Checking, Committed)
            | (Prepared | Replacing | Checking, Recovering)
            | (Recovering, Waiting | Failed)
            | (Committed, Complete)
    )
}
impl Store {
    pub fn advance(&mut self, id: &str, from: Phase, to: Phase) -> Result<()> {
        if !transition(from, to) {
            return Err(Error::Conflict);
        }
        let phase = |p: Phase| format!("{p:?}").to_lowercase();
        if self.db.execute(
            "UPDATE operations SET phase=? WHERE id=? AND phase=?",
            rusqlite::params![phase(to), id, phase(from)],
        )? != 1
        {
            return Err(Error::Conflict);
        }
        Ok(())
    }
}

use rusqlite::{OptionalExtension, params};
use uuid::Uuid;
#[derive(Debug)]
pub struct Receipt<'a> {
    pub request: Uuid,
    pub quote: Uuid,
    pub operation: Uuid,
    pub product: &'a str,
    pub action: &'a str,
    pub source: Option<Uuid>,
    pub target: Option<Uuid>,
    pub selection: &'a str,
    pub automatic: bool,
    pub policy_revision: i64,
    pub sequence: i64,
    pub retry_of: Option<Uuid>,
}
impl Store {
    pub fn enqueue(&mut self, r: &Receipt<'_>) -> Result<Uuid> {
        self.enqueue_transfers(r, &[])
    }
    pub fn enqueue_transfers(
        &mut self,
        r: &Receipt<'_>,
        downloads: &[&catalog::build::Build],
    ) -> Result<Uuid> {
        let tx = self.db.transaction()?;
        let request = r.request.to_string();
        let quote = r.quote.to_string();
        if let Some((existing, old_quote)) = tx
            .query_row(
                "SELECT id,quote FROM operations WHERE request=?",
                [&request],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?
        {
            if old_quote != quote {
                return Err(Error::Conflict);
            }
            return existing.parse().map_err(|_| Error::Conflict);
        }
        if r.action == "uninstall" {
            if !downloads.is_empty() {
                return Err(Error::Conflict);
            }
            crate::uninstall::authorize(&tx, r)?;
        }
        let retry = r.retry_of.map(|id| id.to_string());
        if let Some(previous) = &retry
            && !tx.prepare("SELECT 1 FROM operations WHERE id=? AND product=? AND action=? AND phase='failed'")?
                .exists(params![previous, r.product, r.action])?{
            return Err(Error::Conflict)
        }
        let origin = if r.automatic { "automatic" } else { "manual" };
        tx.execute("INSERT INTO operations(id,request,quote,product,action,origin,source,target,selection,policy_revision,sequence,retry_of,phase,position)
 VALUES(?,?,?,?,?,?,?,?,?,?,?,?,'queued',(SELECT coalesce(max(position),0)+1 FROM operations))",params![r.operation.to_string(),request,quote,r.product,r.action,origin,r.source.map(|id|id.to_string()),r.target.map(|id|id.to_string()),r.selection,r.policy_revision,r.sequence,retry])?;
        tx.execute(
            "INSERT INTO queue_state(operation,total) VALUES(?,?)",
            params![
                r.operation.to_string(),
                downloads.iter().map(|b| b.archive_bytes).sum::<u64>() as i64
            ],
        )?;
        for part in downloads {
            tx.execute(
                "INSERT INTO transfers(operation,digest,expected) VALUES(?,?,?)",
                params![
                    r.operation.to_string(),
                    part.archive_sha256,
                    part.archive_bytes as i64
                ],
            )?;
        }
        tx.commit()?;
        Ok(r.operation)
    }
}

impl Store {
    /// The caller reauthorizes the original binding immediately before this
    /// transition. A journal in recovery can never be retired by a transfer retry.
    pub fn requeue(&mut self, key: &str, now: i64) -> Result<Option<i64>> {
        let tx = self.db.transaction()?;
        let ready = tx
            .prepare("SELECT 1 FROM queue_state WHERE operation=? AND coalesce(next_try,0)<=?")?
            .exists(params![key, now])?;
        if !ready {
            return Ok(None);
        }
        if tx.execute(
            "INSERT INTO prior_attempts
            SELECT o.id,q.attempt,o.phase,o.error,
            coalesce((SELECT sum(received) FROM transfers WHERE operation=o.id),0),
            (SELECT count(*) FROM steps WHERE operation=o.id)
            FROM operations o JOIN queue_state q ON o.id=q.operation
            WHERE o.id=? AND o.phase IN ('failed','paused','waiting')",
            [key],
        )? != 1
        {
            return Err(Error::Conflict);
        }
        // Only a fully reversed operation is marked failed by reconciliation.
        // Its old ordinals must not collide with the next move journal.
        tx.execute("DELETE FROM steps WHERE operation=? AND EXISTS(SELECT 1 FROM operations WHERE id=operation AND phase='failed')",[key])?;
        let attempt=tx.query_row("UPDATE queue_state SET attempt=attempt+1,speed=0,next_try=NULL WHERE operation=? RETURNING attempt",[key],|r|r.get(0))?;
        tx.execute(
            "UPDATE operations SET phase='queued',error=NULL,guidance=NULL WHERE id=?",
            [key],
        )?;
        tx.commit()?;
        Ok(Some(attempt))
    }
}

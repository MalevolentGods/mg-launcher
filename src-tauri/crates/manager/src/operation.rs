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
        let retry = r.retry_of.map(|id| id.to_string());
        if let Some(previous) = &retry
            && !tx.prepare("SELECT 1 FROM operations WHERE id=? AND product=? AND action=? AND phase='failed'")?
                .exists(params![previous, r.product, r.action])?{
            return Err(Error::Conflict)
        }
        let origin = if r.automatic { "automatic" } else { "manual" };
        tx.execute("INSERT INTO operations(id,request,quote,product,action,origin,source,target,selection,policy_revision,sequence,retry_of,phase,position)
 VALUES(?,?,?,?,?,?,?,?,?,?,?,?,'queued',(SELECT coalesce(max(position),0)+1 FROM operations))",params![r.operation.to_string(),request,quote,r.product,r.action,origin,r.source.map(|id|id.to_string()),r.target.map(|id|id.to_string()),r.selection,r.policy_revision,r.sequence,retry])?;
        tx.commit()?;
        Ok(r.operation)
    }
}

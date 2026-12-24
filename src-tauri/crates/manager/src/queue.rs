use crate::store::*;
use serde_json::{Value, json};
pub fn actions(phase: &str) -> &'static [&'static str] {
    match phase {
        "queued" | "downloading" => &["pause", "cancel"],
        "paused" => &["resume", "cancel"],
        "waiting" | "failed" => &["retry", "cancel"],
        "recovering" | "committed" => &["retry"],
        _ => &[],
    }
}
pub const TRANSFER_SLOTS: u32 = 2;

const MANAGED: &str = "SELECT o.id,product,action,phase,position,guidance,coalesce(speed,0),
 CASE WHEN phase='complete' THEN coalesce(q.total,0) ELSE coalesce(sum(received),0) END,coalesce(q.total,0),next_try,coalesce(attempt,0),
 coalesce(o.error='rolled_back',0),
 (SELECT version FROM installations WHERE product=o.product AND generation=o.source AND health='ready')
 FROM operations o LEFT JOIN queue_state q ON o.id=q.operation
 LEFT JOIN transfers t ON t.operation=o.id
 WHERE phase NOT IN ('complete','cancelled') OR position>(SELECT max(position)-10 FROM operations)
 GROUP BY o.id ORDER BY phase IN ('complete','cancelled'),position";

const LIVE: &str = "SELECT o.id,o.product,action,
    CASE WHEN phase='prepared' AND j.state IS NULL AND guidance IS NULL AND action IN ('repair','verify','restore') THEN 'verifying'
    WHEN phase='prepared' AND j.state='replacing' AND guidance IS NULL THEN 'replacing'
    WHEN c.operation IS NOT NULL OR (phase='prepared' AND (j.state IS NULL OR j.state='replacing')) THEN 'recovering'
    WHEN phase='prepared' THEN j.state ELSE phase END,
    position,CASE WHEN phase='complete' AND c.operation IS NOT NULL
      THEN 'Cleanup pending. Close the game and reopen the launcher.' ELSE guidance END,
    coalesce(j.speed,0),coalesce(j.received,0),coalesce(j.total,0),j.retry_at,coalesce(j.attempt,0),0,NULL,name FROM mg_operations o
    LEFT JOIN mg_jobs j ON j.operation=o.id
    LEFT JOIN mg_game_cleanup c ON c.operation=o.id
    WHERE phase='prepared' OR c.operation IS NOT NULL OR position>(SELECT max(position)-10 FROM mg_operations)
    ORDER BY phase!='prepared' AND c.operation IS NULL,position";

pub enum Queue<'a> {
    Managed(&'a Store, fn(&str) -> String),
    Live(&'a rusqlite::Connection),
}
impl Queue<'_> {
    pub fn snapshot(&self) -> Result<Vec<Value>> {
        let mut q = match self {
            Self::Managed(db, _) => db.conn().prepare(MANAGED)?,
            Self::Live(db) => db.prepare(LIVE)?,
        };
        let mut rows = q.query([])?;
        let mut items = vec![];
        while let Some(r) = rows.next()? {
            let phase: String = r.get(3)?;
            let id: String = r.get(1)?;
            let guidance: Option<String> = r.get(5)?;
            let hint = match phase.as_str() {
                "waiting" => "Close the application or scanner, then retry.",
                "recovering" | "committed" => {
                    "Close the app or scanner using these files, then retry recovery. Your update will not restart automatically."
                }
                "failed" => {
                    "Refresh the catalog, then retry. If the problem continues, check the library folder."
                }
                _ => "",
            };
            let (name, controls) = match self {
                Self::Managed(_, lookup) => (lookup(&id), actions(&phase)),
                Self::Live(_) => (r.get::<_, String>(13)?, actions(&phase)),
            };
            let speed = if phase == "downloading" {
                r.get::<_, i64>(6)?
            } else {
                0
            };
            items.push(json!({
            "id":r.get::<_,String>(0)?, "productId":id, "name":name,
            "rolledBack":r.get::<_,bool>(11)?, "restoredVersion":r.get::<_,Option<String>>(12)?,
            "phase":phase, "action":r.get::<_,String>(2)?, "position":r.get::<_,i64>(4)?,
            "guidance":guidance.as_deref().unwrap_or(hint), "speed":speed,
            "bytes":r.get::<_,i64>(7)?, "total":r.get::<_,i64>(8)?,
            "attempt":r.get::<_,i64>(10)?,"retryAt":r.get::<_,Option<i64>>(9)?, "actions":controls
            }));
        }
        Ok(items)
    }
}

// Both writes run on the caller's transaction so product receipts and queue
// state become visible together. The partial unique index arbitrates ownership.
pub fn begin(
    tx: &rusqlite::Transaction<'_>,
    product: &str,
    name: &str,
    action: &str,
) -> Result<String> {
    let id = uuid::Uuid::new_v4().to_string();
    tx.execute("INSERT INTO mg_operations(id,product,name,action,phase,guidance) VALUES(?,?,?,?,'prepared','Recovery pending. Reopen the library to retry.')",rusqlite::params![id,product,name,action])?;
    Ok(id)
}

pub fn finish(tx: &rusqlite::Transaction<'_>, id: &str, complete: bool) -> Result<()> {
    let phase = if complete { "complete" } else { "cancelled" };
    if tx.execute(
        "UPDATE mg_operations SET phase=?,guidance=NULL WHERE id=? AND phase='prepared'",
        [phase, id],
    )? != 1
    {
        return Err(Error::Conflict);
    }
    Ok(())
}

impl Store {
    pub fn valid_attempt(&self, op: uuid::Uuid, attempt: i64, phase: &str) -> Result<bool> {
        Ok(self.conn().prepare("SELECT 1 FROM queue_state q JOIN operations o ON q.operation=o.id WHERE id=? AND attempt=? AND phase=?")?.exists(rusqlite::params![op.to_string(),attempt,phase])?)
    }

    pub fn interrupt(&self, key: &str, phase: &str, cancel: bool) -> Result<()> {
        if !actions(phase).contains(&if cancel { "cancel" } else { "pause" }) {
            return Err(Error::Conflict);
        }
        let tx = self.conn().unchecked_transaction()?;
        if tx.execute(
            "UPDATE operations SET phase=? WHERE id=? AND phase=?",
            [if cancel { "cancelled" } else { "paused" }, key, phase],
        )? != 1
        {
            return Err(Error::Conflict);
        }
        if cancel {
            tx.execute("DELETE FROM transfers WHERE operation=?", [key])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn restart_queue(
        &mut self,
        profile: &std::path::Path,
        mut recover: impl FnMut(&mut Self, &std::path::Path, &str, &str) -> Result<()>,
    ) -> Result<()> {
        let pending=self.conn().prepare("SELECT id,product FROM operations WHERE phase IN ('prepared','replacing','checking','committed','recovering')")?
            .query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        for (op, id) in pending {
            // Each handler retains its own blocked journal for explicit retry.
            let _ = recover(self, profile, &op, &id);
        }
        let tx = self.conn().unchecked_transaction()?;
        tx.execute("DELETE FROM transfers WHERE operation IN (SELECT id FROM operations WHERE phase IN ('complete','cancelled'))",[])?;
        tx.execute("UPDATE operations SET phase='paused',error='interrupted',guidance=coalesce(guidance,'Interrupted. Resume to recheck the selection and saved bytes.') WHERE phase IN ('queued','downloading','verifying','staging')",[])?;
        tx.commit()?;
        crate::transfer::collect(self)?;
        Ok(())
    }
}

/// Capture the installed generation and effective root before quoting work.
/// The caller supplies its product policy and profile-specific root resolver.
pub struct PlanState {
    pub active: Option<crate::backup::Generation>,
    pub backup: Option<crate::backup::Generation>,
    pub root: platform::roots::Root,
    pub online: bool,
    pub healthy: bool,
}

impl Store {
    pub fn plan_state(
        &self,
        id: &str,
        action: &str,
        now: i64,
        supported: impl FnOnce(&str) -> bool,
        location: impl FnOnce(Option<uuid::Uuid>) -> Result<platform::roots::Root>,
    ) -> Result<PlanState> {
        let active = crate::backup::get(self, id, false)?;
        if (action == "install") != active.is_none() || !supported(id) {
            return Err(Error::Conflict);
        }
        let backup = crate::backup::get(self, id, true)?;
        let root = location(active.as_ref().map(|a| a.root))?;
        let online = self.conn().query_row(
            "SELECT status='verified' AND next_due>? FROM library",
            [now],
            |r| r.get(0),
        )?;
        let healthy = match &active {
            None => true,
            Some(g) => crate::verify::generation(self, &root, &g.id.to_string())?.healthy(),
        };
        Ok(PlanState {
            active,
            backup,
            root,
            online,
            healthy,
        })
    }
}

/// Drop a stalled transfer promptly when another attempt replaces it or
/// the user pauses/cancels. The transport and storage lifetime stay external.
pub async fn watch_transfer<T, E, F: Future<Output = std::result::Result<bool, E>>>(
    transfer: impl Future<Output = std::result::Result<T, E>>,
    valid: impl Fn() -> F,
    interrupted: impl FnOnce() -> E,
) -> std::result::Result<T, E> {
    // The transfer may hold a lock that the watcher needs. Keep polling
    // both futures even while the validity query is waiting for that lock.
    let watch = async {
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            if !valid().await? {
                return Err(interrupted());
            }
        }
    };
    tokio::select! {
        result = transfer => result,
        result = watch => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_retains_checkpoints_and_stale_cancel_cannot_remove_them() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let db = Store::open(&tmp.path().join("db"))?;
        let op = uuid::Uuid::new_v4();
        let key = op.to_string();
        db.conn().execute(
            "INSERT INTO operations(id,request,quote,product,action,origin,selection,policy_revision,sequence,position,phase)
             VALUES(?,'req','q','app','install','manual','[]',0,1,1,'downloading')",[&key])?;
        db.conn().execute(
            "INSERT INTO queue_state(operation,attempt,total) VALUES(?,1,4)",
            [&key],
        )?;
        db.conn().execute(
            "INSERT INTO transfers(operation,digest,expected) VALUES(?,'d',4)",
            [&key],
        )?;
        assert!(!db.valid_attempt(op, 0, "downloading")?);
        assert!(db.valid_attempt(op, 1, "downloading")?);
        db.interrupt(&key, "downloading", false)?;
        assert!(db.interrupt(&key, "downloading", true).is_err());
        assert!(db.valid_attempt(op, 1, "paused")?);
        let checkpoint = || {
            db.conn()
                .prepare("SELECT 1 FROM transfers WHERE operation=?")?
                .exists([&key])
        };
        assert!(checkpoint()?);
        db.interrupt(&key, "paused", true)?;
        assert!(!checkpoint()?);
        assert!(db.valid_attempt(op, 1, "cancelled")?);
        Ok(())
    }

    #[tokio::test]
    async fn validity_waiting_on_transfer_lock_does_not_deadlock() {
        let db = tokio::sync::Mutex::new(());
        let check = tokio::sync::Notify::new();
        let transfer = async {
            let _guard = db.lock().await;
            check.notified().await;
            Ok(())
        };
        let valid = || async {
            check.notify_one();
            let _guard = db.lock().await;
            Ok(true)
        };
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(3),
            watch_transfer(transfer, valid, || "interrupted"),
        )
        .await
        .unwrap();
        assert_eq!(result, Ok(()));
    }

    #[tokio::test]
    async fn a_stalled_transfer_releases_when_the_attempt_is_invalidated() {
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(3),
            watch_transfer(
                std::future::pending::<std::result::Result<(), _>>(),
                || async { Ok(false) },
                || "interrupted",
            ),
        )
        .await
        .unwrap();
        assert_eq!(result, Err("interrupted"));
    }
}

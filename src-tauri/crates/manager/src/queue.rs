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
pub fn snapshot(db: &Store) -> Result<Vec<Value>> {
    let mut q = db.conn().prepare(
        "SELECT o.id,product,action,phase,position,guidance,coalesce(speed,0),
 CASE WHEN phase='complete' THEN coalesce(q.total,0) ELSE coalesce(sum(received),0) END,coalesce(q.total,0),next_try,coalesce(attempt,0),
 coalesce(o.error='rolled_back',0),
 (SELECT version FROM installations WHERE product=o.product AND generation=o.source AND health='ready')
 FROM operations o LEFT JOIN queue_state q ON o.id=q.operation
 LEFT JOIN transfers t ON t.operation=o.id
 WHERE phase NOT IN ('complete','cancelled') OR position>(SELECT max(position)-10 FROM operations)
 GROUP BY o.id ORDER BY phase IN ('complete','cancelled'),position",
    )?;
    let mut rows = q.query([])?;
    let mut items = vec![];
    while let Some(r) = rows.next()? {
        let phase: String = r.get(3)?;
        let id: String = r.get(1)?;
        let guidance: Option<String> = r.get(5)?;
        let hint = match phase.as_str() {
            "waiting" => "Close the test host or scanner, then retry.",
            "recovering" | "committed" => {
                "Close the app or scanner using these files, then retry recovery. Your update will not restart automatically."
            }
            "failed" => {
                "Refresh the catalog, then retry. If the problem continues, check the library folder."
            }
            _ => "",
        };
        let name = match id.as_str() {
            "fixture-score" => "Score",
            "fixture-utility" => "Utility",
            "fixture-gain" => "Gain",
            _ => "Product",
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
        "attempt":r.get::<_,i64>(10)?,"retryAt":r.get::<_,Option<i64>>(9)?, "actions":actions(&phase)
        }));
    }
    Ok(items)
}

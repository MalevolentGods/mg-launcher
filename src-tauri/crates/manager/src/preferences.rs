use crate::store::*;
use rusqlite::{OptionalExtension, params};
#[derive(Default, Debug, serde::Serialize)]
pub struct Preference {
    pub favorite: bool,
    pub automatic: bool,
    pub pin: Option<String>,
    pub declined: Option<String>,
    pub revision: i64,
}
#[derive(serde::Deserialize, Debug)]
#[serde(
    rename_all = "camelCase",
    tag = "type",
    content = "value",
    deny_unknown_fields
)]
pub enum Change {
    Favorite(bool),
    Automatic(bool),
    PinCurrent,
    Unpin,
}
impl Store {
    pub fn preference(&self, id: &str) -> Result<Preference> {
        if !catalog::valid_id(id) {
            return Err(Error::Conflict);
        }
        Ok(self
            .db
            .query_row(
                "SELECT favorite,automatic,pin,declined,revision FROM preferences WHERE product=?",
                [id],
                |r| {
                    Ok(Preference {
                        favorite: r.get(0)?,
                        automatic: r.get(1)?,
                        pin: r.get(2)?,
                        declined: r.get(3)?,
                        revision: r.get(4)?,
                    })
                },
            )
            .optional()?
            .unwrap_or_default())
    }
    pub fn change(&mut self, id: &str, rev: i64, change: Change) -> Result<Preference> {
        let mut p = self.preference(id)?;
        if rev != p.revision {
            return Err(Error::Conflict);
        }
        let tx = self.db.transaction()?;
        match change {
            Change::Favorite(v) => p.favorite = v,
            Change::Automatic(v) => {
                if v && !p.automatic {
                    p.declined = None
                }
                p.automatic = v
            }
            Change::Unpin => p.pin = None,
            Change::PinCurrent => {
                p.pin = Some(tx.query_row(
                    "SELECT version FROM installations WHERE product=? AND health='ready'",
                    [id],
                    |r| r.get(0),
                )?)
            }
        }
        tx.execute("INSERT OR IGNORE INTO preferences(product) VALUES(?)", [id])?;
        if tx.execute("UPDATE preferences SET favorite=?,automatic=?,pin=?,declined=?,revision=revision+1 WHERE product=? AND revision=?",params![p.favorite,p.automatic,p.pin,p.declined,id,rev])?!=1{return Err(Error::Conflict)}
        if p.pin.is_some() || !p.automatic {
            tx.execute("DELETE FROM approval_waits WHERE product=?", [id])?;
        }
        tx.execute("UPDATE operations SET phase='cancelled',guidance='Preferences changed. Review a new preview.' WHERE product=? AND phase IN ('queued','downloading','paused','waiting')",[id])?;
        tx.execute("DELETE FROM transfers WHERE operation IN (SELECT id FROM operations WHERE phase='cancelled' AND product=?)",[id])?;
        tx.execute("UPDATE library SET revision=revision+1", [])?;
        tx.commit()?;
        crate::transfer::collect(self)?;
        p.revision += 1;
        Ok(p)
    }
}

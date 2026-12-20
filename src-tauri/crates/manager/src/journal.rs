use crate::store::*;
use rusqlite::params;
pub struct Step<'a> {
    pub operation: &'a str,
    pub ordinal: i64,
    pub root: &'a str,
    pub old_path: Option<&'a str>,
    pub new_path: Option<&'a str>,
    pub recovery: &'a str,
    pub old_inventory: Option<&'a [u8]>,
    pub new_inventory: Option<&'a [u8]>,
}
impl Store {
    pub fn intent(&mut self, s: &Step<'_>) -> Result<()> {
        let intent = match (s.old_inventory, s.new_inventory) {
            (Some(_), Some(_)) => "replace",
            (None, Some(_)) => "place",
            (Some(_), None) => "remove",
            _ => return Err(Error::Conflict),
        };
        if ![s.old_path, s.new_path, Some(s.recovery)]
            .into_iter()
            .flatten()
            .all(catalog::build::relative)
        {
            return Err(Error::Conflict);
        }
        if self.db.execute("INSERT INTO steps(operation,ordinal,root,old_path,new_path,recovery,old_inventory,new_inventory,intent) SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9 WHERE ?2=(SELECT count(*) FROM steps WHERE operation=?1)",params![s.operation,s.ordinal,s.root,s.old_path,s.new_path,s.recovery,s.old_inventory,s.new_inventory,intent])?!=1{return Err(Error::Conflict)}
        Ok(())
    }
    pub fn observed(&mut self, id: &str, ordinal: i64, verified: bool) -> Result<()> {
        if self.db.execute(
            "UPDATE steps SET completed=1,verified=max(verified,?) WHERE operation=? AND ordinal=?",
            params![verified, id, ordinal],
        )? != 1
        {
            return Err(Error::Conflict);
        }
        Ok(())
    }
}

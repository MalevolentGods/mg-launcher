use rusqlite::{Connection, Error, Result, params};
use std::path::Path;
pub struct Claim<'a> {
    pub owner: &'a str,
    pub product: &'a str,
    pub component: &'a str,
    pub class: &'a str,
    pub generation: &'a str,
    pub nonce: &'a str,
    pub digest: &'a str,
}
pub struct Ledger(Connection);
impl Ledger {
    pub fn isolated(root: &Path) -> Result<Self> {
        let temp = std::env::temp_dir()
            .canonicalize()
            .map_err(|_| Error::InvalidPath(root.into()))?;
        let base = root
            .canonicalize()
            .map_err(|_| Error::InvalidPath(root.into()))?;
        if base == temp || !base.starts_with(temp) {
            return Err(Error::InvalidPath(base));
        }
        let path = base.join("fixture-ownership.db");
        if path.is_symlink() {
            return Err(Error::InvalidPath(path));
        }
        let c = Connection::open(path)?;
        c.execute_batch("PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON;
 CREATE TABLE IF NOT EXISTS owners(class TEXT PRIMARY KEY,owner TEXT NOT NULL,product TEXT NOT NULL,component TEXT NOT NULL,generation TEXT,digest TEXT) STRICT;
 CREATE TABLE IF NOT EXISTS journal(nonce TEXT PRIMARY KEY,class TEXT NOT NULL REFERENCES owners, generation TEXT NOT NULL, digest TEXT NOT NULL, prior_generation TEXT,prior_digest TEXT,ack INTEGER NOT NULL DEFAULT 0) STRICT;
 CREATE UNIQUE INDEX IF NOT EXISTS pending_class ON journal(class) WHERE ack=0;")?;
        Ok(Self(c))
    }
    pub fn prepare(&mut self, c: &Claim<'_>, principal: &str, approved: bool) -> Result<()> {
        if !approved
            || principal != c.owner
            || principal.is_empty()
            || c.nonce.is_empty()
            || c.generation.is_empty()
            || !catalog::valid_id(c.product)
            || !catalog::valid_id(c.component)
            || c.class.len() != 32
            || !c.class.bytes().all(|b| b.is_ascii_hexdigit())
            || c.digest.len() != 64
            || !c.digest.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(Error::InvalidQuery);
        }
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let class = c.class.to_ascii_uppercase();
        tx.execute(
            "INSERT OR IGNORE INTO owners(class,owner,product,component) VALUES(?,?,?,?)",
            params![class, c.owner, c.product, c.component],
        )?;
        if tx.execute("INSERT INTO journal(nonce,class,generation,digest,prior_generation,prior_digest) SELECT ?,class,?,?,generation,digest FROM owners WHERE class=? AND owner=? AND product=? AND component=?",params![c.nonce,c.generation,c.digest,class,c.owner,c.product,c.component])?!=1{return Err(Error::InvalidQuery)}
        tx.commit()
    }
    pub fn pending(&self, nonce: &str) -> Result<bool> {
        self.0
            .prepare("SELECT 1 FROM journal WHERE nonce=? AND ack=0")?
            .exists([nonce])
    }
    pub fn acknowledge(&mut self, nonce: &str, principal: &str, observed: &str) -> Result<()> {
        let tx = self.0.transaction()?;
        if tx.execute("UPDATE owners SET generation=j.generation,digest=j.digest FROM journal j WHERE owners.class=j.class AND j.nonce=? AND owners.owner=? AND j.digest=? AND j.ack=0",params![nonce,principal,observed])?!=1{return Err(Error::InvalidQuery)}
        tx.execute("UPDATE journal SET ack=1 WHERE nonce=?", [nonce])?;
        tx.commit()
    }
}

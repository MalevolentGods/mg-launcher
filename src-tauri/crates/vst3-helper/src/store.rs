use rusqlite::{Connection, Error, Result, params};
use std::path::Path;
#[derive(Debug, PartialEq, Eq)]
pub enum Receipt {
    Pending,
    Applied,
}

#[derive(Clone, Copy)]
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
 CREATE UNIQUE INDEX IF NOT EXISTS unique_generation ON journal(class,generation);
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
    /// Resolve a missing reply without repeating a mutation. A historical
    /// receipt cannot attest to a different installation or a newer update.
    pub fn receipt(&self, c: &Claim<'_>, principal: &str) -> Result<Receipt> {
        if principal != c.owner {
            return Err(Error::InvalidQuery);
        }
        self.0.query_row(
            "SELECT j.ack FROM journal j JOIN owners o USING(class)
             WHERE j.nonce=? AND j.class=? AND o.owner=? AND o.product=? AND o.component=?
             AND j.generation=? AND j.digest=?
             AND ((j.ack=1 AND o.generation=j.generation AND o.digest=j.digest)
               OR (j.ack=0 AND o.generation IS j.prior_generation AND o.digest IS j.prior_digest))",
            params![
                c.nonce,
                c.class.to_ascii_uppercase(),
                principal,
                c.product,
                c.component,
                c.generation,
                c.digest
            ],
            |r| {
                Ok(if r.get::<_, bool>(0)? {
                    Receipt::Applied
                } else {
                    Receipt::Pending
                })
            },
        )
    }
    pub fn acknowledge(&mut self, nonce: &str, principal: &str, observed: &str) -> Result<()> {
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let changed = tx.execute(
            "UPDATE owners SET generation=j.generation,digest=j.digest FROM journal j
             WHERE owners.class=j.class AND j.nonce=? AND owners.owner=? AND j.digest=? AND j.ack=0
             AND owners.generation IS j.prior_generation AND owners.digest IS j.prior_digest",
            params![nonce, principal, observed],
        )?;
        if changed != 1
            || tx.execute("UPDATE journal SET ack=1 WHERE nonce=? AND ack=0", [nonce])? != 1
        {
            return Err(Error::InvalidQuery);
        }
        tx.commit()
    }
}

use std::{collections::HashMap, path::PathBuf};
use uuid::Uuid;
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Binding {
    pub product: String,
    pub action: String,
    pub source: Option<Uuid>,
    pub release: u64,
    pub closure: Vec<String>,
    pub digests: Vec<String>,
    pub roots: Vec<Uuid>,
    pub destinations: Vec<PathBuf>,
    pub policy: i64,
    pub sequence: u64,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Denied {
    Access,
    Expired,
    Stale,
    Conflict,
}
#[derive(Default)]
pub struct Authority {
    quotes: HashMap<Uuid, (Binding, u64)>,
    receipts: HashMap<Uuid, (Uuid, Uuid)>,
    active: HashMap<Uuid, Binding>,
}
impl Authority {
    pub fn binding(&self, quote: Uuid) -> Option<&Binding> {
        self.quotes.get(&quote).map(|q| &q.0)
    }
    pub fn preview(&mut self, caller: &str, binding: &Binding, now: u64) -> Result<Uuid, Denied> {
        if caller != "main" || !catalog::valid_id(&binding.product) {
            return Err(Denied::Access);
        }
        self.quotes.retain(|_, (_, expires)| *expires > now);
        if self.quotes.len() >= 256 {
            return Err(Denied::Conflict);
        }
        let id = Uuid::new_v4();
        self.quotes
            .insert(id, (binding.clone(), now.saturating_add(120)));
        Ok(id)
    }
    pub fn confirm(
        &mut self,
        caller: &str,
        quote: Uuid,
        request: Uuid,
        current: &Binding,
        now: u64,
        permitted: bool,
    ) -> Result<Uuid, Denied> {
        if caller != "main" || !permitted {
            return Err(Denied::Access);
        }
        if let Some((old, receipt)) = self.receipts.get(&request) {
            return if *old == quote {
                Ok(*receipt)
            } else {
                Err(Denied::Conflict)
            };
        }
        let (saved, expiry) = self.quotes.get(&quote).ok_or(Denied::Stale)?;
        if now >= *expiry {
            return Err(Denied::Expired);
        }
        if saved != current {
            return Err(Denied::Stale);
        }
        if self.active.values().any(|other| {
            other.product == saved.product
                || other.destinations.iter().any(|a| {
                    saved
                        .destinations
                        .iter()
                        .any(|b| a.starts_with(b) || b.starts_with(a))
                })
        }) {
            return Err(Denied::Conflict);
        }
        let operation = Uuid::new_v4();
        self.active.insert(operation, saved.clone());
        self.receipts.insert(request, (quote, operation));
        self.quotes.remove(&quote);
        Ok(operation)
    }
    pub fn finish(&mut self, id: Uuid) {
        self.active.remove(&id);
    }
}

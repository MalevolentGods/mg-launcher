use catalog::{Invalid, Listing, Product, Registration, Version, withdrawal::Withdrawal};
use std::collections::{HashMap, HashSet};
pub fn eligible(
    reg: &Registration,
    repo: u64,
    tag: &str,
    draft: bool,
    prerelease: bool,
    r: &Listing,
) -> Result<Version, Invalid> {
    if repo != reg.repository_id || draft || prerelease {
        return Err(Invalid);
    }
    let verified = r.verify(reg)?;
    if tag != format!("v{}", verified.version) {
        return Err(Invalid);
    }
    Ok(verified.version)
}
#[derive(Default, Clone)]
pub struct History {
    registrations: HashMap<String, Registration>,
    releases: HashMap<u64, (String, Version, String)>,
    versions: HashMap<(String, Version), u64>,
    retained: HashMap<String, Product>,
    withdrawn: HashSet<(String, String)>,
}
impl History {
    pub fn accept(&mut self, p: &Product) -> Result<(), Invalid> {
        let reg = p.validate()?;
        if self.registrations.get(&p.id).is_some_and(|r| r != &reg)
            || self
                .registrations
                .values()
                .any(|r| r.id != p.id && r.repository_id == p.repository_id)
        {
            return Err(Invalid);
        }
        let mut seen = HashSet::new();
        let mut versions = HashSet::new();
        let mut updates = vec![];
        for listing in &p.releases {
            let r = listing.verify(&reg)?;
            let rid = listing.release_id;
            let identity = (p.id.clone(), r.version, r.digest);
            let key = (p.id.clone(), r.version);
            if !seen.insert(rid)
                || !versions.insert(r.version)
                || self
                    .releases
                    .get(&rid)
                    .is_some_and(|prev| prev != &identity)
                || self.versions.get(&key).is_some_and(|prev| *prev != rid)
            {
                return Err(Invalid);
            }
            updates.push((rid, identity, key));
        }
        for (rid, identity, key) in updates {
            self.releases.insert(rid, identity);
            self.versions.insert(key, rid);
        }
        self.registrations.insert(p.id.clone(), reg);
        self.retained.insert(p.id.clone(), p.clone());
        Ok(())
    }
    /// A failed enumeration retains the previous snapshot. An empty, complete
    /// enumeration confirms removal. A withdrawal persists across both cases.
    pub fn reconcile(
        &mut self,
        registered: &Product,
        pages: Option<&[Vec<Listing>]>,
        withdrawals: &[Withdrawal],
    ) -> Result<Product, Invalid> {
        let reg = self.registrations.get(&registered.id).ok_or(Invalid)?;
        if !reg.matches(registered) {
            return Err(Invalid);
        }
        for w in withdrawals.iter().filter(|w| w.target.is_none()) {
            self.withdrawn
                .insert((w.product_id.clone(), w.version.clone()));
        }
        let mut out = registered.clone();
        out.releases = match pages {
            None => self.retained[&registered.id].releases.clone(),
            Some(pages) => pages.iter().flatten().cloned().collect(),
        };
        self.accept(&out)?;
        out.releases.retain(|r| {
            !self.withdrawn.contains(&(
                registered.id.clone(),
                self.releases[&r.release_id].1.to_string(),
            ))
        });
        out.releases
            .sort_by_key(|v| std::cmp::Reverse(self.releases[&v.release_id].1));
        Ok(out)
    }
}

/// A page supplied by the registered source adapter. The adapter must report
/// incomplete responses as errors, never as a final empty page.
pub struct SourcePage {
    pub repository_id: u64,
    pub releases: Vec<Candidate>,
    pub more: bool,
}
pub struct Candidate {
    pub tag: String,
    pub draft: bool,
    pub prerelease: bool,
    pub listing: Option<Listing>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unavailable {
    Transient,
    RateLimited,
    Incomplete,
}
pub struct Outcome {
    pub product: Product,
    pub deferred: Option<Unavailable>,
}
impl History {
    /// Supply sequential page numbers only. A server cannot redirect the
    /// publisher to a new source via its pagination links. Retry transport
    /// interruptions twice, never retry a rate limit during the same poll.
    pub fn enumerate(
        &mut self,
        registered: &Product,
        withdrawals: &[Withdrawal],
        page_budget: u32,
        mut fetch: impl FnMut(&Registration, u32) -> Result<SourcePage, Unavailable>,
    ) -> Result<Outcome, Invalid> {
        let reg = self.registrations.get(&registered.id).ok_or(Invalid)?;
        if !reg.matches(registered) {
            return Err(Invalid);
        }
        let mut pages = vec![];
        let mut number = 1u32;
        let mut seen = HashSet::new();
        let deferred = 'poll: loop {
            if number > page_budget {
                break Some(Unavailable::Incomplete);
            }
            let mut retries = 0;
            let page = loop {
                match fetch(reg, number) {
                    Ok(page) => break page,
                    Err(Unavailable::Transient) if retries < 2 => retries += 1,
                    Err(reason) => break 'poll Some(reason),
                }
            };
            if page.repository_id != reg.repository_id {
                return Err(Invalid);
            }
            if page.more && page.releases.is_empty() {
                break Some(Unavailable::Incomplete);
            }
            let mut accepted = vec![];
            for item in page.releases {
                if item.draft
                    || item.prerelease
                    || item
                        .tag
                        .strip_prefix('v')
                        .and_then(|v| v.parse::<Version>().ok())
                        .is_none()
                {
                    continue;
                }
                let listing = item.listing.ok_or(Invalid)?;
                eligible(reg, page.repository_id, &item.tag, false, false, &listing)?;
                if !seen.insert(listing.release_id) {
                    return Err(Invalid);
                }
                accepted.push(listing);
            }
            pages.push(accepted);
            if !page.more {
                break None;
            }
            number = number.checked_add(1).ok_or(Invalid)?;
        };
        let complete = deferred.is_none().then_some(pages.as_slice());
        Ok(Outcome {
            product: self.reconcile(registered, complete, withdrawals)?,
            deferred,
        })
    }
}

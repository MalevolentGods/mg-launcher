use base64::{Engine, engine::general_purpose::STANDARD};
use catalog::{HistoryRef, Invalid, Root, envelope::Envelope};
use ed25519_dalek::{Signer, SigningKey};
pub fn pages(
    root: &Root,
    limit: usize,
    page: usize,
    max: usize,
) -> Result<(Root, Vec<Vec<u8>>), Invalid> {
    if !root.history_pages.is_empty() {
        return Err(Invalid);
    }
    let mut out = root.clone();
    let mut pages = vec![];
    let fits = |v: &Root| {
        serde_json::to_vec(v).is_ok_and(|b| b.len() <= limit.min(catalog::envelope::ROOT))
    };
    if fits(root) {
        return Ok((out, pages));
    }
    for p in &mut out.products {
        let reg = p.validate()?;
        let mut listings = p
            .releases
            .drain(..)
            .map(|l| Ok((l.verify(&reg)?.version, l)))
            .collect::<Result<Vec<_>, Invalid>>()?;
        listings.sort_by_key(|(v, _)| std::cmp::Reverse(*v));
        let mut iter = listings.into_iter();
        if let Some((_, l)) = iter.next() {
            p.releases.push(l)
        }
        // Count the exact serialized bytes once per listing. Re-encoding the
        // entire growing page per release makes a large history quadratic.
        let mut header = br#"{"productId":"#.to_vec();
        serde_json::to_writer(&mut header, &p.id).map_err(|_| Invalid)?;
        header.extend_from_slice(br#","releases":["#);
        let mut group = header.clone();
        let cap = page.min(catalog::envelope::PAGE);
        let mut emit = |data: Vec<u8>| {
            if pages.len() >= max.min(1024) || data.len() > page.min(catalog::envelope::PAGE) {
                return Err(Invalid);
            }
            out.history_pages.push(HistoryRef {
                product_id: p.id.clone(),
                bytes: data.len() as u64,
                sha256: catalog::sha(&data),
            });
            pages.push(data);
            Ok(())
        };
        for (_, listing) in iter {
            let encoded = serde_json::to_vec(&listing).map_err(|_| Invalid)?;
            if header.len() + encoded.len() + 2 > cap {
                return Err(Invalid);
            }
            if group.len() > header.len() {
                if group.len() + encoded.len() + 3 > cap {
                    group.extend_from_slice(b"]}");
                    emit(group)?;
                    group = header.clone();
                } else {
                    group.push(b',');
                }
            }
            group.extend_from_slice(&encoded);
        }
        if group.len() > header.len() {
            group.extend_from_slice(b"]}");
            emit(group)?;
        }
    }
    if !fits(&out) {
        return Err(Invalid);
    }
    Ok((out, pages))
}
/// Public deterministic rehearsal seed. No production key input or publication path.
pub fn fixture(root: &Root) -> Result<(String, Vec<u8>), Invalid> {
    fixture_with(root, FixtureKey::Current)
}

#[derive(Clone, Copy)]
pub enum FixtureKey {
    Current,
    Next,
}
impl FixtureKey {
    fn key(self) -> SigningKey {
        SigningKey::from_bytes(
            &[match self {
                Self::Current => 71,
                Self::Next => 72,
            }; 32],
        )
    }
    pub fn public(self) -> String {
        STANDARD.encode(self.key().verifying_key().as_bytes())
    }
    fn id(self) -> &'static str {
        match self {
            Self::Current => "fixture-catalog",
            Self::Next => "fixture-catalog-next",
        }
    }
}
fn fixture_with(root: &Root, signer: FixtureKey) -> Result<(String, Vec<u8>), Invalid> {
    if !root.products.iter().all(|p| p.id.starts_with("fixture-")) {
        return Err(Invalid);
    }
    let key = signer.key();
    let public = STANDARD.encode(key.verifying_key().as_bytes());
    let kind = "mg.catalog.v1";
    let raw = serde_json::to_vec(root).map_err(|_| Invalid)?;
    if raw.len() > catalog::envelope::ROOT {
        return Err(Invalid);
    }
    let signature = key.sign(&[kind.as_bytes(), &[0], &raw].concat());
    let env = Envelope {
        kind: kind.into(),
        key_id: signer.id().into(),
        payload: STANDARD.encode(raw),
        signature: STANDARD.encode(signature.to_bytes()),
    };
    Ok((public, serde_json::to_vec(&env).map_err(|_| Invalid)?))
}

pub struct Publication {
    pub snapshot: catalog::Snapshot,
    pub history: Vec<Vec<u8>>,
    pub near_capacity: bool,
    pub emergency: bool,
}

fn expanded(snapshot: &catalog::Snapshot) -> Root {
    let mut root = snapshot.root.data.clone();
    root.history_pages.clear();
    for product in &mut root.products {
        product.releases = snapshot
            .releases
            .iter()
            .filter(|r| r.descriptor.product_id == product.id)
            .map(|r| r.listing.clone())
            .collect();
    }
    root
}

fn canonical(root: &mut Root) -> Result<(), Invalid> {
    if !root.history_pages.is_empty() {
        return Err(Invalid);
    }
    root.products.sort_by(|a, b| a.id.cmp(&b.id));
    root.withdrawals.sort_by_key(|w| {
        (
            w.product_id.clone(),
            w.version.clone(),
            w.target.map(|t| t as u8),
        )
    });
    for p in &mut root.products {
        let reg = p.validate()?;
        let mut versions = vec![];
        for listing in p.releases.drain(..) {
            let version = listing.verify(&reg)?.version;
            if !root.withdrawals.iter().any(|w| {
                w.target.is_none() && w.product_id == p.id && w.version == version.to_string()
            }) {
                versions.push((std::cmp::Reverse(version), listing));
            }
        }
        versions.sort_by_key(|(v, _)| *v);
        p.releases = versions.into_iter().map(|(_, l)| l).collect();
    }
    Ok(())
}

/// Only a verified, complete snapshot supplies previous identities and the
/// sequence floor. The proposed timestamp and sequence never trigger a publish.
pub fn assemble(
    prior: &catalog::Snapshot,
    mut proposed: Root,
    signer: FixtureKey,
) -> Result<Option<Publication>, Invalid> {
    let mut old = expanded(prior);
    canonical(&mut old)?;
    let sequence = old.sequence.checked_add(1).ok_or(Invalid)?;
    catalog::withdrawal::Index::new(&proposed.withdrawals, sequence)?;
    for w in &old.withdrawals {
        if let Some(other) = proposed.withdrawals.iter().find(|v| {
            v.product_id == w.product_id && v.version == w.version && v.target == w.target
        }) {
            if other.sequence != w.sequence || other.reason != w.reason {
                return Err(Invalid);
            }
        } else {
            proposed.withdrawals.push(w.clone());
        }
    }
    let mut fallback = old.clone();
    fallback.withdrawals = proposed.withdrawals.clone();
    fallback.issued_at = proposed.issued_at.clone();
    let build = |mut root: Root, emergency| {
        canonical(&mut root)?;
        let issued = std::mem::replace(&mut root.issued_at, old.issued_at.clone());
        root.sequence = old.sequence;
        if serde_json::to_vec(&root).map_err(|_| Invalid)?
            == serde_json::to_vec(&old).map_err(|_| Invalid)?
        {
            return Ok(None);
        }
        root.issued_at = issued;
        root.sequence = sequence;
        let (compact, history) = pages(
            &root,
            catalog::envelope::ROOT,
            catalog::envelope::PAGE,
            1024,
        )?;
        let near_capacity = serde_json::to_vec(&compact).map_err(|_| Invalid)?.len() * 10
            >= 9 * catalog::envelope::ROOT
            || history.len() * 10 >= 9 * 1024
            || history
                .iter()
                .any(|b| b.len() * 10 >= 9 * catalog::envelope::PAGE);
        let (public, signed) = fixture_with(&compact, signer)?;
        let snapshot = catalog::VerifiedRoot::verify(&signed, signer.id(), &public)?.complete(
            &history.iter().map(Vec::as_slice).collect::<Vec<_>>(),
            Some(prior),
        )?;
        Ok(Some(Publication {
            snapshot,
            history,
            near_capacity,
            emergency,
        }))
    };
    match build(proposed, false) {
        Err(_) if fallback.withdrawals.len() > old.withdrawals.len() => build(fallback, true),
        result => result,
    }
}

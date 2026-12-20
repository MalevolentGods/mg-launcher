use base64::{Engine, engine::general_purpose::STANDARD};
use catalog::{HistoryRef, Invalid, Root, envelope::Envelope};
use ed25519_dalek::{Signer, SigningKey};
use serde_json::json;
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
        let mut group = vec![];
        let encode = |g: &Vec<catalog::Listing>| {
            serde_json::to_vec(&json!({"productId":p.id,"releases":g})).map_err(|_| Invalid)
        };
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
        for (_, l) in iter {
            group.push(l);
            if encode(&group)?.len() > page.min(catalog::envelope::PAGE) {
                let last = group.pop().ok_or(Invalid)?;
                if group.is_empty() {
                    return Err(Invalid);
                }
                emit(encode(&group)?)?;
                group = vec![last];
            }
        }
        if !group.is_empty() {
            emit(encode(&group)?)?
        }
    }
    if !fits(&out) {
        return Err(Invalid);
    }
    Ok((out, pages))
}
/// Public deterministic rehearsal seed. No production key input or publication path.
pub fn fixture(root: &Root) -> Result<(String, Vec<u8>), Invalid> {
    if !root.products.iter().all(|p| p.id.starts_with("fixture-")) {
        return Err(Invalid);
    }
    let key = SigningKey::from_bytes(&[71; 32]);
    let public = STANDARD.encode(key.verifying_key().as_bytes());
    let kind = "mg.catalog.v1";
    let raw = serde_json::to_vec(root).map_err(|_| Invalid)?;
    if raw.len() > catalog::envelope::ROOT {
        return Err(Invalid);
    }
    let signature = key.sign(&[kind.as_bytes(), &[0], &raw].concat());
    let env = Envelope {
        kind: kind.into(),
        key_id: "fixture-catalog".into(),
        payload: STANDARD.encode(raw),
        signature: STANDARD.encode(signature.to_bytes()),
    };
    Ok((public, serde_json::to_vec(&env).map_err(|_| Invalid)?))
}

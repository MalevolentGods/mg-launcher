//! Local-only publisher rehearsal. No network, credentials or deployment.
use catalog::{Product, VerifiedRoot};
use publisher::{
    reconcile::{Candidate, History, SourcePage},
    sign, validate,
};
use std::{fs, path::Path};
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args != ["rehearse"] && args != ["export-fixture"] {
        eprintln!("Expected rehearse or export-fixture (isolated fixtures).");
        std::process::exit(2)
    }
    if let Err(e) = run(args == ["export-fixture"]).await {
        eprintln!("Rehearsal failed: {e}");
        std::process::exit(1)
    }
}
async fn run(export: bool) -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let dir = root.join("artifacts/fixtures");
    let read = |name: &str| -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        let v: serde_json::Value = serde_json::from_slice(&fs::read(
            root.join("distribution/templates/catalog").join(name),
        )?)?;
        if v["profile"] != "fixtures" {
            return Err("unregistered profile".into());
        }
        Ok(v)
    };
    let registry: Vec<Product> =
        serde_json::from_value(read("registry.json")?["products"].clone())?;
    let withdrawals: Vec<catalog::withdrawal::Withdrawal> =
        serde_json::from_value(read("withdrawals.json")?["withdrawals"].clone())?;
    let mut history = History::default();
    for product in &registry {
        history.accept(product)?
    }
    let mut count = 0;
    let mut latest = None;
    for version in 1..=3 {
        let bytes = fs::read(dir.join(format!("catalog-{version}.json")))?;
        let snapshot = VerifiedRoot::verify(
            &bytes,
            "catalog",
            "SizEqR4/yrtyZGTGHvJoKQW5EsLFD42CKCBGVplP0r8=",
        )?
        .complete(&[], latest.as_ref())?;
        for product in &snapshot.root.data.products {
            let reg = registry
                .iter()
                .find(|p| p.id == product.id)
                .ok_or("unknown product")?
                .validate()?;
            if !reg.matches(product) {
                return Err("identity changed".into());
            }
            for r in snapshot
                .releases
                .iter()
                .filter(|r| r.descriptor.product_id == product.id && r.version.0[0] == version)
            {
                count += validate::local(&dir, &reg, r).await?;
            }
            history.accept(product)?;
        }
        latest = Some(snapshot);
    }
    let prior = latest.ok_or("no products")?;
    let mut root = prior.root.data.clone();
    root.withdrawals = withdrawals;
    for product in &mut root.products {
        let reg = product.validate()?;
        let input = product
            .releases
            .iter()
            .map(|listing| {
                Ok(Candidate {
                    tag: format!("v{}", listing.verify(&reg)?.version),
                    draft: false,
                    prerelease: false,
                    listing: Some(listing.clone()),
                })
            })
            .collect::<Result<Vec<_>, catalog::Invalid>>()?;
        // Recheck availability and bytes for retained versions, even when
        // the source has not changed its descriptor or release ID.
        for listing in &product.releases {
            let release = listing.verify(&reg)?;
            validate::local(&dir, &reg, &release).await?;
        }
        let mut releases = input.into_iter().peekable();
        let outcome = history.enumerate(product, &root.withdrawals, 1024, |source, _| {
            Ok(SourcePage {
                repository_id: source.repository_id,
                releases: releases.by_ref().take(2).collect(),
                more: releases.peek().is_some(),
            })
        })?;
        if outcome.deferred.is_some() {
            return Err("incomplete rehearsal".into());
        }
        *product = outcome.product;
    }
    let publication = sign::assemble(&prior, root.clone(), sign::FixtureKey::Current)
        .map_err(|_| "Catalog validation or capacity check failed. Retain the previous feed.")?
        .ok_or("expected a new withdrawal")?;
    if publication.near_capacity {
        eprintln!("Less than 10% catalog headroom. Plan a format upgrade.");
    }
    if publication.emergency {
        return Err(
            "Additions failed validation. Only the withdrawal snapshot is eligible.".into(),
        );
    }
    let snap = publication.snapshot;
    if sign::assemble(&snap, root, sign::FixtureKey::Current)?.is_some() {
        return Err("Repeated input unexpectedly changed the sequence".into());
    }
    if count != 18 || snap.releases.len() != 8 {
        return Err("unexpected pilot coverage".into());
    }
    if export {
        // Exercise paged publication even for this tiny synthetic catalog.
        let limit = serde_json::to_vec(&snap.root.data)?.len() - 1;
        let (compact, pages) = sign::pages(&snap.root.data, limit, catalog::envelope::PAGE, 1024)?;
        let (public, wire) = sign::fixture(&compact)?;
        let checked = VerifiedRoot::verify(&wire, "fixture-catalog", &public)?.complete(
            &pages.iter().map(Vec::as_slice).collect::<Vec<_>>(),
            Some(&prior),
        )?;
        if pages.is_empty() || checked.releases.len() != snap.releases.len() {
            return Err("incomplete history".into());
        }
        println!(
            "{}",
            serde_json::json!({
                "wire": String::from_utf8(wire)?,
                "pages": pages.into_iter().map(String::from_utf8).collect::<Result<Vec<_>,_>>()?
            })
        );
        return Ok(());
    }
    println!(
        "Verified {count} local component archives. {} eligible releases after withdrawal. Catalog digest {}",
        snap.releases.len(),
        snap.root.digest
    );
    Ok(())
}

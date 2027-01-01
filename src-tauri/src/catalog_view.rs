//! Read model for the shared shell. Only native, already verified snapshots enter
//! these adapters. Display IDs and suggested actions never authorize a mutation.
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogView {
    pub revision: u64,
    pub feeds: Vec<Feed>,
    pub products: Vec<Product>,
    pub operations: Vec<Value>,
    pub folder: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Feed {
    pub source: &'static str,
    // Preserve the full signed u64 independently of JS number precision.
    pub sequence: Option<String>,
    pub status: String,
    pub warning: Option<String>,
    pub last_success: Option<i64>,
    pub retry_at: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Product {
    id: String,
    source: &'static str,
    name: String,
    category: String,
    installed: Option<String>,
    actions: Vec<&'static str>,
    reason: Option<String>,
    releases: Vec<Release>,
    // Keep component selections, host evidence, artwork keys and policy intact
    // while the existing product detail views migrate.
    details: Value,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Release {
    reference: String,
    version: String,
    action: Option<&'static str>,
    reason: Option<String>,
}

impl Product {
    fn new(source: &'static str, row: Value) -> Self {
        let id = row["id"].as_str().expect("native product id");
        Self {
            id: format!("{source}:{id}"),
            source,
            name: row["name"]
                .as_str()
                .or_else(|| row["title"].as_str())
                .unwrap_or_default()
                .to_owned(),
            category: match source {
                "games" if row["category"] == "application" => "application",
                "games" => "game",
                "plugins" => "plugin",
                _ => row["category"].as_str().unwrap_or_default(),
            }
            .to_owned(),
            installed: row["installed"].as_str().map(str::to_owned),
            actions: vec![],
            reason: None,
            releases: vec![],
            details: row,
        }
    }

    fn release(
        &mut self,
        version: &str,
        selector: Value,
        action: Option<&'static str>,
        reason: Option<&str>,
    ) {
        let reference = catalog::sha(
            json!([self.id, platform::preflight::NATIVE, version, selector])
                .to_string()
                .as_bytes(),
        );
        self.releases.push(Release {
            reference,
            version: version.into(),
            action: action.filter(|_| reason.is_none()),
            reason: reason.map(str::to_owned),
        });
    }
}

#[cfg(any(feature = "fixtures", test))]
pub fn fixture(
    mut snapshot: Value,
    sequence: Option<u64>,
    release_id: impl Fn(&str, &str) -> Option<u64>,
) -> CatalogView {
    let mut operations = snapshot["operations"]
        .as_array_mut()
        .map(std::mem::take)
        .unwrap_or_default();
    let status = snapshot["status"].as_str().unwrap_or("unchecked");
    let offline = matches!(status, "offline" | "invalid" | "throttled");
    for op in &mut operations {
        op["productId"] = json!(format!("fixtures:{}", op["productId"].as_str().unwrap()));
    }
    let mut products = vec![];
    for row in snapshot["products"].as_array().unwrap() {
        let mut p = Product::new("fixtures", row.clone());
        let installed = p.installed.is_some();
        let damaged = row["health"] == "damaged";
        let busy = operations.iter().any(|op| {
            op["productId"] == p.id
                && !matches!(
                    op["phase"].as_str(),
                    Some("complete" | "cancelled" | "failed")
                )
        });
        let blocked = match row["health"].as_str() {
            Some("recovering") => Some("Recovery paused"),
            Some("unavailable") => Some("Folder unavailable"),
            _ if busy => Some("Operation in progress"),
            _ => None,
        };
        p.reason = blocked
            .or(row["reason"].as_str())
            .or(damaged.then_some("Damaged installation"))
            .map(str::to_owned);
        p.actions.push("favorite");
        if installed {
            if row["health"] == "ready" || row["pin"].is_string() {
                p.actions.push("pin");
            }
            p.actions.push("automatic");
            if row["health"] == "ready"
                && (p.category != "plugin"
                    || row["selected"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|x| x == "portable")))
            {
                p.actions.push("launch");
            }
            if blocked.is_none() {
                p.actions.extend(["verify", "uninstall"]);
                if p.category == "plugin" {
                    p.actions.push("components");
                }
                if damaged && !offline && row["repairable"] == true {
                    p.actions.push("repair");
                }
                if let Some(v) = row["backup"]
                    .as_str()
                    .filter(|v| damaged || Some(*v) != p.installed.as_deref())
                {
                    p.release(v, json!("backup"), Some("restore"), None);
                }
            }
        }
        let online = blocked.or(offline.then_some("Catalog unavailable"));
        if let Some(v) = row["version"].as_str() {
            let action = if !installed {
                Some("install")
            } else if row["update"] == true && row["health"] == "ready" {
                Some("update")
            } else {
                None
            };
            p.release(
                v,
                json!(["remote", release_id(row["id"].as_str().unwrap(), v)]),
                action,
                online.or_else(|| {
                    if installed {
                        None
                    } else {
                        row["reason"].as_str()
                    }
                }),
            );
        }
        if let Some(history) = row["history"].as_array() {
            for r in history {
                p.release(
                    r["version"].as_str().unwrap(),
                    json!(["remote", r["releaseId"]]),
                    Some("restore"),
                    online.or(damaged.then_some("Repair required")),
                );
            }
        }
        products.push(p);
    }
    CatalogView {
        revision: snapshot["revision"].as_u64().unwrap(),
        feeds: vec![Feed {
            source: "fixtures",
            sequence: sequence.map(|x| x.to_string()),
            status: status.into(),
            warning: match status {
                "offline" => Some("Offline · Installed apps still work. Reconnect for updates."),
                "invalid" => Some("Verification failed"),
                "throttled" => Some("Rate limited"),
                _ => None,
            }
            .map(str::to_owned),
            last_success: snapshot["lastSuccess"].as_i64(),
            retry_at: snapshot["retryAt"].as_i64(),
        }],
        products,
        operations,
        folder: snapshot["folder"].as_str().map(str::to_owned),
    }
}

#[cfg(any(feature = "preview", test))]
fn live_product(source: &'static str, row: &Value) -> Product {
    let mut p = Product::new(source, row.clone());
    let plugin = source == "plugins";
    let state = if plugin {
        &row["state"]
    } else {
        &row["policy"]
    };
    let beta = if plugin {
        state["beta"] == true
    } else {
        row["enabled"] == true
    };
    let conflict = row["conflict"].as_str().filter(|s| !s.is_empty());
    let versions = row["versions"].as_array().unwrap();
    let active = versions.iter().position(|v| {
        if plugin {
            v["digest"] == state["active"]
        } else {
            v["tag"] == row["installed"]
        }
    });
    let available = versions.iter().any(|v| !plugin || v["compatible"] == true);
    p.reason = conflict
        .or((!available).then_some("No compatible build"))
        .map(str::to_owned);
    if available {
        p.actions.push("prereleases");
    }
    if p.installed.is_some() {
        if !plugin {
            p.actions.push("launch");
        }
        if available || !plugin {
            p.actions.extend(["pin", "automatic"]);
        }
        if conflict.is_none() {
            p.actions.push("uninstall");
        }
    }
    for (i, v) in versions.iter().enumerate() {
        let tag = v["tag"].as_str().unwrap();
        let digest = &v["digest"];
        let compatible = !plugin || v["compatible"] == true;
        let blocked = conflict.or_else(|| {
            (!compatible).then(|| {
                v["hold"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Incompatible build")
            })
        });
        let adopt = plugin && row["adopt"] == *digest;
        let reason = blocked.or_else(|| {
            if v["beta"] == true && !beta && active != Some(i) {
                Some("Prerelease opt-in required")
            } else if plugin && row["adopt"].is_string() && !adopt {
                Some("Adopt the existing copy first")
            } else if state["pin"] == true && active != Some(i) {
                Some("Version pinned")
            } else {
                None
            }
        });
        let action = if active == Some(i) {
            None
        } else if adopt {
            Some("adopt")
        } else if p.installed.is_none() {
            Some("install")
        } else {
            Some(match active {
                None => "switch",
                Some(a) if i > a => "rollback",
                _ => "update",
            })
        };
        p.release(tag, json!(["remote", digest]), action, reason);
        if plugin && state["backup"] == *digest && p.installed.is_some() {
            p.release(tag, json!(["backup", digest]), Some("restore"), blocked);
        }
    }
    if plugin
        && p.installed.is_some()
        && let Some(tag) = row["offlineBackup"]["tag"].as_str()
        && !versions.iter().any(|v| v["digest"] == state["backup"])
        && row["offlineBackup"]["digest"] == state["backup"]
    {
        let reason = conflict.or_else(|| {
            (row["offlineBackup"]["compatible"] != true).then_some("Incompatible backup")
        });
        p.release(
            tag,
            json!(["backup", state["backup"]]),
            Some("restore"),
            reason,
        );
    }
    p
}

#[cfg(any(feature = "preview", test))]
pub fn live(
    revision: u64,
    games: Result<Value, String>,
    plugins: Result<Value, String>,
) -> CatalogView {
    let mut view = CatalogView {
        revision,
        feeds: vec![],
        products: vec![],
        operations: vec![],
        folder: None,
    };
    for (source, result) in [("games", games), ("plugins", plugins)] {
        let (seq, status, warning) = match result {
            Err(e) => (None, "error", Some(e)),
            Ok(data) => {
                view.products.extend(
                    data[source]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|row| live_product(source, row)),
                );
                let seq = data["sequence"].as_u64().unwrap();
                let warning = data["warning"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                (
                    Some(seq.to_string()),
                    if seq == 0 { "unchecked" } else { "cached" },
                    warning,
                )
            }
        };
        view.feeds.push(Feed {
            source,
            sequence: seq,
            status: status.into(),
            warning,
            last_success: None,
            retry_at: None,
        });
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;
    fn baseline() -> Value {
        serde_json::from_str(include_str!("../../tests/fixtures/catalog-parity.json")).unwrap()
    }
    fn rows(data: &Value, source: &str) -> Vec<Value> {
        data["products"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["source"] == source)
            .map(|p| p["details"].clone())
            .collect()
    }
    fn compare(view: CatalogView, expected: &Value) {
        let mut actual = json!(view);
        let mut refs = std::collections::HashSet::new();
        for (i, p) in actual["products"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .enumerate()
        {
            for (j, r) in p["releases"].as_array_mut().unwrap().iter_mut().enumerate() {
                let key = r["reference"].as_str().unwrap();
                assert_eq!(key.len(), 64);
                assert!(refs.insert(key.to_owned()));
                // References differ by platform. Substitute only the symbolic test key.
                r["reference"] = expected["products"][i]["releases"][j]["reference"].clone();
            }
        }
        assert_eq!(&actual, expected);
    }

    #[test]
    fn live_parity_and_feed_isolation() {
        let b = &baseline()["live"];
        let games = json!({"sequence":12,"games":rows(b,"games")});
        let plugins = json!({"sequence":7,"plugins":rows(b,"plugins"),"warning":"Plugin refresh failed. Showing cached builds."});
        compare(live(4, Ok(games.clone()), Ok(plugins.clone())), b);
        let partial = live(5, Ok(games), Err("invalid signature".into()));
        assert_eq!(partial.products.len(), 2);
        assert_eq!(partial.feeds[1].status, "error");
        assert_eq!(partial.products[0].releases[1].action, Some("update"));
        let partial = live(6, Err("offline".into()), Ok(plugins));
        assert_eq!(partial.products[0].id, "plugins:shared");
    }

    #[test]
    fn fixture_parity_and_distinct_release_selectors() {
        let b = &baseline()["fixture"];
        let mut raw = json!({"status":"offline","revision":9,"folder":"Library","lastSuccess":123,
            "products":rows(b,"fixtures"),"operations":b["operations"]});
        raw["operations"][0]["productId"] = json!("fixture-score");
        let resolve = |_: &str, _: &str| Some(20u64);
        compare(fixture(raw.clone(), Some(3), resolve), b);
        raw["status"] = json!("verified");
        let a = fixture(raw.clone(), Some(3), resolve);
        assert!(a.products[1].actions.contains(&"repair"));
        raw["products"][1]["history"][0]["releaseId"] = json!(u64::MAX);
        let b = fixture(raw, Some(4), resolve);
        assert_eq!(
            a.products[0].releases[0].reference,
            b.products[0].releases[0].reference
        );
        assert_eq!(
            a.products[1].releases[0].reference,
            b.products[1].releases[0].reference
        );
        assert_ne!(
            a.products[1].releases[2].reference,
            b.products[1].releases[2].reference
        );
    }

    #[test]
    fn pin_conflict_and_adoption_are_distinct() {
        let mut row = rows(&baseline()["live"], "plugins").remove(0);
        row["versions"][0]["compatible"] = json!(true);
        row["versions"][0]["hold"] = json!("");
        row["adopt"] = json!("new");
        assert_eq!(
            live_product("plugins", &row).releases[0].action,
            Some("adopt")
        );
        row["adopt"] = Value::Null;
        row["installed"] = json!("v1.0.0");
        row["state"]["active"] = json!("old");
        row["state"]["pin"] = json!(true);
        row["state"]["backup"] = json!("new");
        let pinned = live_product("plugins", &row);
        assert_eq!(pinned.releases[0].action, None);
        assert_eq!(pinned.releases[1].action, Some("restore"));
        row["conflict"] = json!("Recovery pending");
        let pending = live_product("plugins", &row);
        assert!(!pending.actions.contains(&"uninstall"));
        assert!(pending.releases.iter().all(|r| r.action.is_none()));
    }

    #[test]
    fn read_request_has_no_write_parameters() {
        for v in [
            json!({"command":"catalogSnapshot","path":"other"}),
            json!({"command":"catalogSnapshot","action":"install","id":"pilot","digest":"x","tag":"v1","consent":true}),
            json!({"command":"catalogSnapshot","action":"pluginRefresh"}),
            json!({"command":"catalogSnapshot","revision":3}),
            json!({"command":"catalogSnapshot","allowed":["launch"]}),
            json!({"command":"catalogSnapshot","source":"fixtures"}),
            json!({"command":"catalogSnapshot","action":"refresh"}),
            json!({"command":"catalogSnapshot","action":"checkLauncher"}),
            json!({"command":"control","operationId":1,"action":"replace"}),
        ] {
            assert!(
                serde_json::from_value::<crate::protocol::Request>(v.clone()).is_err(),
                "{v}"
            );
            #[cfg(feature = "preview")]
            assert!(
                serde_json::from_value::<crate::preview::Message>(v.clone()).is_err(),
                "{v}"
            );
        }
        let valid = json!({"command":"catalogSnapshot"});
        assert!(serde_json::from_value::<crate::protocol::Request>(valid.clone()).is_ok());
        #[cfg(feature = "preview")]
        assert!(serde_json::from_value::<crate::preview::Message>(valid).is_ok());
    }
}

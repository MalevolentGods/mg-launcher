use super::*;
use catalog::component::Role;
use manager::{
    backup,
    components::{Part, Plan, destination},
    policy, restore, verify,
};
use std::collections::BTreeMap;
#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub(super) struct Intent {
    pub id: String,
    pub action: String,
    pub selected: Option<Vec<String>>,
    pub root: Option<Uuid>,
    pub release: Option<u64>,
    pub automatic: bool,
}
impl Intent {
    pub(super) fn new(id: String, action: Action, s: Selection) -> Result<Self> {
        let action = match action {
            Action::Install => "install",
            Action::Components => "components",
            Action::Update => "update",
            Action::Repair => "repair",
            Action::Restore => "restore",
            Action::Uninstall => "uninstall",
        };
        if matches!(s.scope, Some(Scope::System))
            || s.root_id.is_some() && action != "install"
            || s.release_id.is_some() && action != "restore"
            || s.components.is_some() && !matches!(action, "install" | "components")
            || s.scope.is_some() && id != "fixture-gain"
        {
            return Err(Error::Conflict);
        }
        Ok(Self {
            id,
            action: action.into(),
            selected: s
                .components
                .map(|ids| ids.into_iter().map(|x| x.0).collect()),
            root: s.root_id,
            release: s.release_id,
            automatic: false,
        })
    }
}
pub(super) enum Budget {
    Preview,
    Transfer(Uuid),
    Staged,
}
impl Session {
    pub(super) fn describe(
        &self,
        snapshot: Option<&Catalog>,
        item: &library::Item,
    ) -> Result<Value> {
        let mut value = json!(item);
        let id = &item.id;
        let pref = self.db.preference(id)?;
        value["automatic"] = json!(pref.automatic);
        value["pin"] = json!(pref.pin);
        if let Some((token, reason, version)) = self
            .db
            .conn()
            .query_row(
                "SELECT token,reason,release FROM approval_waits WHERE product=?",
                [id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()?
        {
            value["approval"] = json!({"id":token,"reason":reason,"version":version})
        }
        let active = backup::get(&self.db, id, false)?;
        // Only installed products and plugin component previews display paths.
        // Confirmation still resolves and validates the actual destination.
        if active.is_none() && item.category != "plugin" {
            return Ok(value);
        }
        let backup = backup::get(&self.db, id, true)?;
        let base = self
            .location(active.as_ref().map(|g| g.root))
            .and_then(|r| Ok(r.check()?.to_owned()));
        if base.is_err() && active.is_some() {
            value["health"] = json!("unavailable")
        }
        if let Some(g) = &active {
            value["selected"] = json!(g.selected);
            if let Some(s) = snapshot {
                let latest = policy::highest(s, id, Some(&g.selected), os());
                value["update"] = json!(latest.is_some_and(|r| r.version > g.version));
                if latest.is_none() && item.version.is_some() {
                    value["reason"] = json!("A selected component is unavailable.")
                }
                if let Some(r) = latest {
                    if r.version > g.version {
                        let builds = resolve::resolve(r, Some(&g.selected), NATIVE, os())
                            .map_err(|_| Error::Conflict)?;
                        value["updateBytes"] =
                            json!(builds.iter().map(|(_, b)| b.archive_bytes).sum::<u64>());
                    }
                    value["version"] = json!(r.version.to_string());
                    value["notes"] = json!(r.descriptor.notes)
                }
                let history=s.releases.iter().filter(|r|{
 r.descriptor.product_id==*id && r.version<g.version
 && !s.root.denied.blocks(id,r.version,NATIVE)
 && resolve::resolve(r,Some(&g.selected),NATIVE,os()).is_ok()
 }).map(|r|json!({"version":r.version.to_string(),"releaseId":r.listing.release_id})).collect::<Vec<_>>();
                value["history"] = Value::Array(history);
                if item.version.as_ref().is_some_and(|v| {
                    v.parse::<catalog::Version>().is_ok_and(|highest| {
                        highest > g.version && latest.is_none_or(|v| v.version < highest)
                    })
                }) {
                    value["reason"] = json!("The latest release is missing a selected component.");
                }
                if let Some(b) = backup.filter(|b| {
                    !s.root.denied.blocks(id, b.version, NATIVE)
                        && backup::evidence(&self.db, b, id, &FEED, s, os()).is_ok()
                }) {
                    value["backup"] = json!(b.version.to_string())
                }
                value["repairable"] =
                    json!(s.releases.iter().any(|r| r.descriptor.product_id == *id
                        && r.version == g.version
                        && !s.root.denied.blocks(id, r.version, NATIVE)));
            }
        }
        if let Some(s) = snapshot
            && let Ok(base) = base
        {
            let version = active
                .as_ref()
                .map(|g| g.version.to_string())
                .or(item.version.clone());
            if let Some(r) = s.releases.iter().find(|r| {
                r.descriptor.product_id == *id && Some(&r.descriptor.version) == version.as_ref()
            }) && item.category == "plugin"
            {
                let base = self.display_path(&base)?;
                let parts=r.descriptor.components.iter().filter_map(|c|{
 let b=c.builds.iter().find(|b|b.target==NATIVE)?;
 let label=match c.role{Role::Vst3=>"VST3",Role::Presets=>"Factory presets",Role::Docs=>"Documentation",Role::Portable=>"Standalone"};
 Some(json!({"id":c.id,"label":label,"location":base.join(destination(c.role,b)),"selected":active.as_ref().map_or(c.default,|g|g.selected.contains(&c.id)),"required":c.required,"requires":c.requires,"bytes":b.archive_bytes}))
 }).collect::<Vec<_>>();
                value["parts"] = Value::Array(parts);
            }
        }
        Ok(value)
    }
    pub(super) fn plan(&self, catalog: &Catalog, i: &Intent, budget: Budget) -> Result<Plan> {
        let id = &i.id;
        let active = backup::get(&self.db, id, false)?;
        let backup = backup::get(&self.db, id, true)?;
        let action = i.action.as_str();
        if (action == "install") != active.is_none()
            || (!matches!(
                id.as_str(),
                "fixture-score" | "fixture-utility" | "fixture-gain"
            ))
        {
            return Err(Error::Conflict);
        }
        let root = self.location(active.as_ref().map(|a| a.root).or(i.root))?;
        let base = root.check()?;
        let online = self.db.conn().query_row(
            "SELECT status='verified' AND next_due>? FROM library",
            [now() as i64],
            |r| r.get::<_, bool>(0),
        )?;
        let source = active.as_ref().map(|a| a.id);
        let healthy = match source {
            None => true,
            Some(g) => verify::generation(&self.db, &root, &g.to_string())?.healthy(),
        };
        let pref = self.db.preference(id)?;
        let local = action == "restore" && i.release.is_none();
        let selected = if local {
            Some(&backup.as_ref().ok_or(Error::Conflict)?.selected)
        } else {
            i.selected.as_ref().or(active.as_ref().map(|a| &a.selected))
        };
        let saved = if local {
            Some(backup::evidence(
                &self.db,
                backup.as_ref().ok_or(Error::Conflict)?,
                id,
                &FEED,
                catalog,
                os(),
            )?)
        } else {
            None
        };
        let evidence = saved.as_ref().unwrap_or(catalog);
        let product = evidence
            .root
            .data
            .products
            .iter()
            .find(|p| &p.id == id)
            .ok_or(Error::Conflict)?;
        let current = active.as_ref().and_then(|a| {
            catalog
                .releases
                .iter()
                .find(|r| r.descriptor.product_id == *id && a.version == r.version)
        });
        let release = match action {
            "install" | "update" if healthy && online => {
                policy::highest(catalog, id, selected.map(Vec::as_slice), os())
                    .filter(|r| active.as_ref().is_none_or(|a| r.version > a.version))
            }
            "components" if healthy && i.selected.is_some() && id == "fixture-gain" => current,
            "repair" if online => current,
            "uninstall" => current,
            "restore" => Some(restore::target(
                evidence,
                id,
                active.as_ref().ok_or(Error::Conflict)?,
                backup.as_ref(),
                i.release,
                online,
            )?),
            _ => None,
        }
        .ok_or(Error::Conflict)?;
        if action != "uninstall" && catalog.root.denied.blocks(id, release.version, NATIVE) {
            return Err(Error::Conflict);
        }
        if matches!(action, "restore" | "update") && healthy {
            backup::evidence(
                &self.db,
                active.as_ref().ok_or(Error::Conflict)?,
                id,
                &FEED,
                catalog,
                os(),
            )?;
        }
        if action == "restore" && !local && !healthy {
            return Err(Error::Conflict);
        }
        if action == "restore"
            && healthy
            && active
                .as_ref()
                .is_some_and(|a| a.version == release.version)
        {
            return Err(Error::Conflict);
        }
        if i.automatic
            && (action != "update"
                || policy::decide(
                    &pref,
                    active.as_ref().ok_or(Error::Conflict)?.version,
                    release.version,
                    online,
                    false,
                    false,
                ) != policy::Decision::Automatic)
        {
            return Err(Error::Conflict);
        }
        if id == "fixture-gain" {
            platform::vst3::isolated_pair(
                &self.profile,
                &root,
                active
                    .as_ref()
                    .is_some_and(|g| g.selected.iter().any(|id| id == "vst3")),
            )?;
        }
        let mut space = Space::default();
        let mut closure = vec![];
        let mut destinations = vec![];
        let mut digests = vec![release.digest.clone()];
        if action == "update" {
            let marker = self.profile.join(format!("{id}.approval"));
            if marker.try_exists()? {
                if i.automatic {
                    return Err(Error::Conflict);
                }
                digests.push("reviewed isolated destination".into());
            }
        }
        if let Some(g) = &active
            && action == "uninstall"
        {
            let saved: Option<String> = self
                .db
                .conn()
                .query_row(
                    "SELECT generation FROM backups WHERE product=?",
                    [id],
                    |r| r.get(0),
                )
                .optional()?;
            digests.push(saved.unwrap_or_default());
            digests.push(g.id.to_string());
        }
        let mut parts = vec![];
        let mut bytes = 0;
        let mut removed = vec![];
        let mut before = BTreeMap::new();
        if action != "uninstall" {
            for (c, b) in resolve::resolve(release, selected.map(Vec::as_slice), NATIVE, os())
                .map_err(|_| Error::Conflict)?
            {
                if !b.parts.iter().all(|part| {
                    let record = &self.manifest[&part.asset_name];
                    record["archiveSha256"].as_str() == Some(&b.archive_sha256)
                        && (b.parts.len() == 1
                            || (record["sha256"] == part.sha256
                                && record["index"] == part.index
                                && record["bytes"] == part.bytes))
                }) {
                    return Err(Error::Conflict);
                }
                let dest = base.join(destination(c.role, b));
                let installed = active.as_ref().is_some_and(|g| g.selected.contains(&c.id));
                if !installed && dest.try_exists()? {
                    if action != "install" || c.role != Role::Presets {
                        return Err(Error::Conflict);
                    }
                    let (_, digest) = manager::components::retired_presets(
                        &self.db,
                        &root,
                        id,
                        &destination(c.role, b),
                    )?;
                    digests.push(digest.clone());
                    before.insert(c.id.clone(), Some(digest));
                }
                let cached = if local {
                    Some(backup::archive(
                        &self.db,
                        backup.as_ref().ok_or(Error::Conflict)?.id,
                        &c.id,
                        b,
                    )?)
                } else if installed && action == "components" {
                    Some(backup::archive(
                        &self.db,
                        source.ok_or(Error::Conflict)?,
                        &c.id,
                        b,
                    )?)
                } else {
                    None
                };
                if cached.is_none() {
                    if !online {
                        return Err(Error::Conflict);
                    }
                    bytes += b.archive_bytes
                }
                // Staged bytes already occupy disk. A resumed transfer also
                // needs only the missing suffix, plus a fresh extraction.
                if !matches!(budget, Budget::Staged) {
                    let retained = if cached.is_some() {
                        b.archive_bytes
                    } else if let Budget::Transfer(op) = budget {
                        self.db.conn().query_row("SELECT received FROM transfers WHERE operation=? AND digest=? AND expected=?",params![op.to_string(),b.archive_sha256,b.archive_bytes as i64],|r|r.get::<_,i64>(0))? as u64
                    } else {
                        0
                    };
                    let peak = resolve::peak(b)
                        .and_then(|p| p.checked_sub(retained))
                        .ok_or(Error::Conflict)?;
                    space.add(root.identity().0, [peak, 0, 0, 0, 0])?;
                }
                destinations.push(dest);
                digests.push(b.archive_sha256.clone());
                closure.push(c.id.clone());
                parts.push(Part {
                    id: c.id.clone(),
                    role: c.role,
                    build: b.clone(),
                    cached,
                });
            }
        }
        if let Some(g) = &active {
            if action == "components" && closure == g.selected {
                return Err(Error::Conflict);
            }
            let mut stmt=self.db.conn().prepare("SELECT component,destination FROM components WHERE generation=? ORDER BY component")?;
            let mut rows = stmt.query([g.id.to_string()])?;
            while let Some(row) = rows.next()? {
                let cid: String = row.get(0)?;
                let dest: String = row.get(1)?;
                if !catalog::build::relative(&dest) {
                    return Err(Error::Conflict);
                }
                let dest = base.join(dest);
                let observed = manager::transaction::observe(&dest)?;
                digests.push(observed.clone().unwrap_or_default());
                before.insert(cid.clone(), observed);
                if !closure.contains(&cid) {
                    destinations.push(dest);
                    removed.push(cid);
                }
            }
        }
        #[cfg(test)]
        if self
            .available_bytes
            .is_some_and(|available| !space.fits(root.identity().0, available))
        {
            return Err(std::io::Error::from(std::io::ErrorKind::StorageFull).into());
        }
        space.check(&root)?;
        let peak = space.required(root.identity().0);
        let binding = Binding {
            product: id.clone(),
            action: i.action.clone(),
            source,
            release: release.listing.release_id,
            closure,
            digests,
            roots: vec![root.id()],
            destinations,
            policy: pref.revision,
            sequence: catalog.root.data.sequence,
        };
        Ok(Plan {
            binding,
            before,
            root,
            parts,
            version: release.version.to_string(),
            name: product.name.clone(),
            category: json!(product.category)
                .as_str()
                .ok_or(Error::Conflict)?
                .into(),
            signed: evidence.root.signed.clone(),
            healthy,
            bytes,
            peak,
            removed,
        })
    }
    pub(super) fn preview(&mut self, catalog: &Catalog, i: Intent) -> Reply {
        let p = self.plan(catalog, &i, Budget::Preview)?;
        let b = &p.binding;
        let quote = self
            .authority
            .preview("main", b, now())
            .map_err(|_| fail(Code::StaleQuote))?;
        self.intents
            .retain(|q, _| self.authority.binding(*q).is_some());
        self.intents.insert(quote, i);
        let destinations = b
            .destinations
            .iter()
            .map(|p| self.display_path(p))
            .collect::<Result<Vec<_>>>()?;
        Ok(
            json!({"backup":backup::get(&self.db,&b.product,true)?.map(|v|v.version.to_string()),"quoteId":quote,"action":b.action,"version":p.version,"components":b.closure,"removed":p.removed,"bytes":p.bytes,"peak":p.peak,"destination":destinations.first(),"destinations":destinations,"elevation":false,"healthy":p.healthy}),
        )
    }
}
const HOST_BUSY: &str = "Close the test host, then retry.";
const GAIN_IN_USE: &str = "A simulated music app is using Gain. The update can’t start until that app closes. Wait for the facilitator to close it, then choose Retry.";

impl Desktop {
    pub(crate) async fn gain_host_released(&self) -> Result<()> {
        let mut s = self.session.lock().await;
        if obstruction(&s.profile, "fixture-gain").is_none()
            && s.db.conn().execute(
                "UPDATE operations SET guidance=? WHERE product='fixture-gain' AND action='update' AND phase='waiting' AND error='busy' AND guidance=?",
                params!["The music app has closed. Choose Retry to update Gain.", GAIN_IN_USE],
            )? > 0
        {
            s.emit();
        }
        Ok(())
    }
}

// Only simulated host state lives here. Unknown or inaccessible observations
// defer writes and never supply text, commands or paths to the renderer.
fn obstruction(profile: &Path, id: &str) -> Option<&'static str> {
    use std::io::Read;
    let path = profile.join(format!("{id}.busy"));
    let unknown = Some("Unable to verify host activity. Check the test profile and retry.");
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Ok(m) if m.is_file() && m.len() <= 16 => (),
        _ => return unknown,
    }
    let mut state = Vec::new();
    if fs::File::open(path)
        .and_then(|f| f.take(17).read_to_end(&mut state))
        .is_err()
    {
        return unknown;
    }
    match state.as_slice() {
        b"host" => Some(HOST_BUSY),
        b"scanner" => Some("Wait for the test scanner to finish, then retry."),
        _ => unknown,
    }
}
pub(super) fn recover(db: &mut Store, profile: &Path, op: &str, id: &str) -> Result<()> {
    let selected = if id == "fixture-gain" {
        let saved: String = db.conn().query_row(
            "SELECT selection FROM operations WHERE id=? AND product=?",
            params![op, id],
            |r| r.get(0),
        )?;
        let (_, binding): (Intent, Binding) =
            serde_json::from_str(&saved).map_err(|_| Error::Conflict)?;
        let [root] = binding.roots.as_slice() else {
            return Err(Error::Conflict);
        };
        if binding.product != id {
            return Err(Error::Conflict);
        }
        Some(db.portable(*root, OWNER))
    } else {
        None
    };
    manager::recovery::reconcile(db, op, OWNER, || {
        if let Some(root) = &selected {
            platform::vst3::isolated_pair(
                profile,
                root.as_ref().map_err(|_| Error::Conflict)?,
                true,
            )?;
        }
        clear(profile, id)
    })
}
pub(super) fn clear(profile: &Path, id: &str) -> Result<()> {
    let name = match id {
        "fixture-score" => "Score",
        "fixture-utility" => "Utility",
        "fixture-gain" => "Gain",
        _ => return Err(Error::Conflict),
    };
    let rel = if cfg!(windows) {
        format!("{name}-bin/{name}.exe")
    } else {
        format!("{name}.app/Contents/MacOS/{name}")
    };
    let paths = ["Library", "Alternate"].map(|base| profile.join(base).join(&rel));
    let busy = || Error::Io(std::io::ErrorKind::ResourceBusy.into());
    if obstruction(profile, id).is_some() {
        return Err(busy());
    }
    let mut present = false;
    for path in &paths {
        match path.symlink_metadata() {
            Ok(m) if m.is_file() => present = true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            _ => return Err(busy()),
        }
    }
    if present {
        platform::launch::ensure_idle(&paths).map_err(|_| busy())?;
    }
    Ok(())
}
impl Desktop {
    pub(super) async fn confirm(&self, quote: Uuid, request: Uuid) -> Reply {
        let mut s = self.session.lock().await;
        if let Some((q, op)) =
            s.db.conn()
                .query_row(
                    "SELECT quote,id FROM operations WHERE request=?",
                    [request.to_string()],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                )
                .optional()
                .map_err(Error::from)?
        {
            return if q == quote.to_string() {
                Ok(json!(op))
            } else {
                Err(fail(Code::StaleQuote))
            };
        }
        let i = s
            .intents
            .remove(&quote)
            .ok_or_else(|| fail(Code::StaleQuote))?;
        let catalog = FEED.cached(&s.db)?.ok_or(Error::Conflict)?;
        let plan = s
            .plan(&catalog, &i, Budget::Preview)
            .map_err(|_| fail(Code::StaleQuote))?;
        let b = &plan.binding;
        let op = s
            .authority
            .confirm("main", quote, request, b, now(), true)
            .map_err(|_| fail(Code::StaleQuote))?;
        let saved = serde_json::to_string(&(&i, b)).map_err(|_| Error::Conflict)?;
        let downloads = plan
            .parts
            .iter()
            .filter(|p| p.cached.is_none())
            .map(|p| &p.build)
            .collect::<Vec<_>>();
        let result = s.db.enqueue_transfers(
            &Receipt {
                request,
                quote,
                operation: op,
                product: &i.id,
                action: &i.action,
                source: b.source,
                target: None,
                selection: &saved,
                automatic: i.automatic,
                policy_revision: b.policy,
                sequence: b.sequence as i64,
                retry_of: None,
            },
            &downloads,
        );
        if let Err(e) = result {
            s.authority.finish(op);
            return Err(e.into());
        }
        s.emit();
        drop(s);
        self.execute(op, i, plan.binding, 0).await
    }
    pub(super) async fn execute(
        &self,
        op: Uuid,
        i: Intent,
        binding: Binding,
        attempt: i64,
    ) -> Reply {
        let _permit = self.slots.acquire().await.map_err(|_| Error::Conflict)?;
        let result = self.perform(op, &i, &binding, attempt).await;
        let mut s = self.session.lock().await;
        if !s
            .db
            .conn()
            .prepare("SELECT 1 FROM queue_state WHERE operation=? AND attempt=?")
            .map_err(Error::from)?
            .exists(params![op.to_string(), attempt])
            .map_err(Error::from)?
        {
            return Ok(json!(op));
        }
        s.authority.finish(op);
        if s.valid_attempt(op, attempt, "paused")? || s.valid_attempt(op, attempt, "cancelled")? {
            return Ok(json!(op));
        }
        if result.is_ok() {
            s.db.conn()
                .execute("DELETE FROM transfers WHERE operation=?", [op.to_string()])
                .map_err(Error::from)?;
        }
        manager::transfer::collect(&s.db)?;
        if let Err(e) = &result {
            let busy = matches!(e.code, Code::Busy);
            let reason = match e.code {
                Code::Busy => "busy",
                Code::IntegrityFailure => "integrity",
                Code::Throttled => "throttled",
                Code::Offline => "offline",
                Code::Interrupted => "interrupted",
                _ => "transfer",
            };
            let guidance = if matches!(e.code, Code::IntegrityFailure) {
                "Verification failed. Nothing from this download was installed. Retry to download a fresh copy. If it fails again, cancel and refresh the catalog."
            } else if busy {
                match obstruction(&s.profile, &i.id) {
                    Some(HOST_BUSY) if i.id == "fixture-gain" && i.action == "update" => {
                        GAIN_IN_USE
                    }
                    Some(message) => message,
                    None => "Close the running test application and retry.",
                }
            } else {
                e.message
            };
            s.db.conn().execute(
                "UPDATE operations SET phase=?,error=?,guidance=? WHERE id=? AND phase IN ('queued','downloading','verifying','staging')",
                params![if busy{"waiting"}else{"failed"},reason,guidance,op.to_string()]
            ).map_err(Error::from)?;
            if busy {
                s.emit();
                return Ok(json!(op));
            }
        }
        s.emit();
        result.map_err(|mut failure| {
            failure.operation_id = Some(op);
            failure
        })
    }
    async fn perform(&self, op: Uuid, i: &Intent, binding: &Binding, attempt: i64) -> Reply {
        let mut s = self.session.lock().await;
        if !s.valid_attempt(op, attempt, "queued")? {
            return Err(fail(Code::Interrupted));
        }
        let catalog = FEED.cached(&s.db)?.ok_or(Error::Conflict)?;
        let p = s.plan(&catalog, i, Budget::Transfer(op))?;
        if p.binding != *binding {
            return Err(fail(Code::StaleQuote));
        }
        clear(&s.profile, &i.id)?;
        s.db.advance(&op.to_string(), Phase::Queued, Phase::Downloading)?;
        s.emit();
        drop(s);
        let mut files = BTreeMap::new();
        for part in &p.parts {
            if part.cached.is_none() {
                let file = self.download(op, attempt, &part.build).await?;
                files.insert(part.id.clone(), file);
            }
        }
        let mut s = self.session.lock().await;
        if !s.valid_attempt(op, attempt, "downloading")? {
            return Err(fail(Code::Interrupted));
        }
        s.db.advance(&op.to_string(), Phase::Downloading, Phase::Verifying)?;
        s.progress();
        drop(s);
        let verified = tokio::task::spawn_blocking(move || p.verify(files))
            .await
            .map_err(|_| Error::Conflict)?
            .map_err(|_| fail(Code::IntegrityFailure))?;
        let mut s = self.session.lock().await;
        s.db.advance(&op.to_string(), Phase::Verifying, Phase::Staging)?;
        s.progress();
        drop(s);
        let prepared = tokio::task::spawn_blocking(move || verified.stage(verify_pilot))
            .await
            .map_err(|_| Error::Conflict)??;
        let mut s = self.session.lock().await;
        let latest = FEED.cached(&s.db)?.ok_or(Error::Conflict)?;
        if s.plan(&latest, i, Budget::Staged)?.binding != *binding {
            return Err(fail(Code::StaleQuote));
        }
        let profile = s.profile.clone();
        let selected = if i.id == "fixture-gain" {
            let [root] = binding.roots.as_slice() else {
                return Err(Error::Conflict.into());
            };
            Some(s.db.portable(*root, OWNER)?)
        } else {
            None
        };
        let Session {
            db,
            sequence,
            channel,
            ..
        } = &mut *s;
        prepared.commit(
            db,
            op,
            OWNER,
            verify_pilot,
            || {
                #[cfg(test)]
                if std::env::var("MG_PHASE").as_deref() == Ok("remove-gain")
                    && i.action == "uninstall"
                    && !profile.join("Library/Plugins/Gain.vst3").try_exists()?
                {
                    let shadow = profile.join("Alternate/Plugins/Gain.vst3");
                    if !shadow.try_exists()? {
                        fs::create_dir(&shadow)?;
                        fs::write(shadow.join("neighbor"), b"unowned")?;
                    }
                }
                #[cfg(feature = "desktop-test")]
                if i.id == "fixture-score"
                    && i.action == "update"
                    && profile.join("review-interrupt").try_exists()?
                    && !binding.destinations[0].try_exists()?
                {
                    fs::write(profile.join("fixture-score.busy"), b"scanner")?;
                }
                // The test runner introduces a late scanner after the outgoing move.
                #[cfg(test)]
                if matches!(
                    std::env::var("MG_PHASE").as_deref(),
                    Ok("interrupt" | "remove-interrupt")
                ) && !binding.destinations[0].try_exists()?
                {
                    fs::write(profile.join(format!("{}.busy", i.id)), b"scanner")?;
                }
                if let Some(root) = &selected {
                    platform::vst3::isolated_pair(&profile, root, true)?;
                }
                clear(&profile, &i.id)
            },
            |state| {
                if let Ok(items) = manager::queue::snapshot(state) {
                    Session::send(
                        state,
                        sequence,
                        channel,
                        Kind::OperationChanged,
                        Value::Array(items),
                    )
                }
            },
        )?;
        Ok(json!(op))
    }
    pub(super) async fn automatic(&self) {
        let mut s = self.session.lock().await;
        let Ok(Some(catalog)) = FEED.cached(&s.db) else {
            return;
        };
        let mut quotes = vec![];
        // A newly verified feed invalidates older authority, including paused
        // work. The user can review a fresh quote against the new sequence.
        if s.db.conn().execute("UPDATE operations SET phase='cancelled',guidance='Catalog changed. Review a new preview.' WHERE sequence<? AND phase IN ('queued','downloading','paused','waiting')",[catalog.root.data.sequence as i64]).is_err(){return}
        if s.db.conn().execute("DELETE FROM transfers WHERE operation IN (SELECT id FROM operations WHERE phase='cancelled')",[]).is_err(){return}

        if manager::transfer::collect(&s.db).is_err() {
            return;
        }
        for p in &catalog.root.data.products {
            if !s
                .db
                .preference(&p.id)
                .is_ok_and(|v| v.automatic && v.pin.is_none())
            {
                continue;
            }
            let i = Intent {
                id: p.id.clone(),
                action: "update".into(),
                selected: None,
                release: None,
                root: None,
                automatic: true,
            };
            if let Ok(Some(g)) = backup::get(&s.db, &p.id, false)
                && let Some(target) = policy::highest(&catalog, &p.id, Some(&g.selected), os())
                && let Ok(pref) = s.db.preference(&p.id)
            {
                let needs = s
                    .profile
                    .join(format!("{}.approval", p.id))
                    .try_exists()
                    .unwrap_or(true);
                if policy::decide(&pref, g.version, target.version, true, needs, false)
                    == policy::Decision::Approve
                {
                    if let Ok(root) = s.location(Some(g.root))
                        && let Ok(dir) = root.check()
                    {
                        let reason = format!(
                            "Review the simulated destination change in {}. No system access is requested.",
                            dir.display()
                        );
                        let _ = manager::update::await_approval(
                            &s.db,
                            &p.id,
                            &target.version.to_string(),
                            &reason,
                        );
                    }
                    continue;
                }
                let _ =
                    s.db.conn()
                        .execute("DELETE FROM approval_waits WHERE product=?", [&p.id]);
            }
            if let Ok(value) = s.preview(&catalog, i)
                && let Ok(q) = serde_json::from_value(value["quoteId"].clone())
            {
                quotes.push(q)
            }
        }
        s.emit();
        drop(s);
        for q in quotes {
            let _ = self.confirm(q, Uuid::new_v4()).await;
        }
    }
}

#[test]
fn fixture_busy_probe_defers_on_uncertainty() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path();
    let marker = base.join("fixture-gain.busy");
    for state in ["host", "scanner", "unknown", ""] {
        fs::write(&marker, state).unwrap();
        assert!(clear(base, "fixture-gain").is_err());
        assert!(clear(base, "fixture-score").is_ok());
    }
    fs::remove_file(&marker).unwrap();
    fs::create_dir(&marker).unwrap();
    assert!(clear(base, "fixture-gain").is_err());
    fs::remove_dir(&marker).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(base.join("absent"), &marker).unwrap();
        assert!(clear(base, "fixture-gain").is_err());
        fs::remove_file(&marker).unwrap();
    }
    assert!(clear(base, "fixture-gain").is_ok());
}

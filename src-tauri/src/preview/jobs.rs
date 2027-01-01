//! Durable live transfers. A job owns the existing operation until the
//! product handler atomically publishes its receipt or rolls back.
use super::*;
use manager::{
    queue,
    transfer::{Archive, Partial},
};
use provider::http::Failure;
use serde::Serialize;
use std::{
    sync::Arc,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Selection {
    pub product: String,
    pub tag: String,
    pub digest: String,
    pub automatic: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub batch: bool,
}
pub(super) struct Plan {
    pub name: String,
    pub action: String,
    pub repo: String,
    pub tag: String,
    pub build: Build,
    pub destination: PathBuf,
    pub local: bool,
}
pub(super) struct Attempt {
    pub id: String,
    number: i64,
}
pub(super) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
const STALE: &str =
    "Selection changed or expired. Cancel this download and review the current release.";
impl Selection {
    pub(super) fn plan(&self, db: &Connection, root: &Path) -> Result<Plan> {
        if let Some(id) = self.product.strip_prefix("plugins:") {
            return plugins::plan(db, root, id, self);
        }
        let id = self
            .product
            .strip_prefix("games:")
            .ok_or("Unknown product")?;
        let (_, data) = Library::cached(db)?;
        let game = data.game(id)?;
        let release = game.release(&self.tag)?;
        let b = release.build()?;
        if games::policy(db, id)?.pin
            || (self.automatic
                && games::automatic(db, game)?
                    .is_none_or(|s| s.digest != self.digest || s.tag != self.tag))
            || !meets_minimum(b)
            || self.digest != b.archive_sha256
            || (release.beta && !enabled(db, id)?)
        {
            return Err(STALE.into());
        }
        if self.batch
            && (release.beta
                || game
                    .versions
                    .iter()
                    .find(|r| !r.beta && r.build().is_ok_and(meets_minimum))
                    .is_none_or(|r| r.tag != self.tag))
        {
            return Err(STALE.into());
        }
        let destination = root.join(&self.digest);
        if destination.try_exists()?
            || db
                .prepare("SELECT 1 FROM mg_game_cleanup WHERE product=?")?
                .exists([id])?
        {
            return Err("Check the installation folder or finish recovery first.".into());
        }
        Ok(Plan {
            name: game.name.clone(),
            action: if self.automatic {
                // automatic() already authenticated the prior version and upgrade.
                "update"
            } else {
                match installed_game(db, id)? {
                    None => "install",
                    Some((old, _)) => match old.cmp(&release.version()?) {
                        std::cmp::Ordering::Greater => "rollback",
                        std::cmp::Ordering::Less => "update",
                        std::cmp::Ordering::Equal => "switch",
                    },
                }
            }
            .into(),
            repo: game.repo.clone(),
            tag: self.tag.clone(),
            build: b.clone(),
            destination,
            local: false,
        })
    }
}

// The signed feed binds every component, target and inventory. Include
// installed state and preferences so a policy change invalidates consent.
pub(super) fn review(db: &Connection, product: &str) -> Result<String> {
    let (source, id) = product.split_once(':').ok_or("Unknown product")?;
    let plugin = source == "plugins";
    let raw: Vec<u8> = db
        .query_row(
            "SELECT snapshot FROM feed WHERE id=?",
            [if plugin { 2 } else { 1 }],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_default();
    let state = if plugin {
        json!(
            db.query_row("SELECT data FROM vst_state WHERE id=?", [id], |r| r
                .get::<_, String>(0))
                .optional()?
        )
    } else {
        let prior = db
            .query_row("SELECT tag,receipt FROM installed WHERE id=?", [id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    catalog::sha(&r.get::<_, Vec<u8>>(1)?),
                ))
            })
            .optional()?;
        let policy = games::policy(db, id)?;
        if policy.pin {
            json!([prior, enabled(db, id)?, true])
        } else {
            json!([prior, enabled(db, id)?])
        }
    };
    Ok(catalog::sha(&serde_json::to_vec(&(
        product,
        NATIVE,
        catalog::sha(&raw),
        state,
    ))?))
}
fn binding(db: &Connection, s: &Selection, p: &Plan, expires: i64) -> Result<String> {
    Ok(catalog::sha(&serde_json::to_vec(&(
        s,
        review(db, &s.product)?,
        &p.destination,
        &p.action,
        expires,
    ))?))
}
pub(super) fn path(root: &Path, token: Uuid) -> PathBuf {
    root.join(format!("mg-download-{token}.part"))
}
pub(super) fn collect(db: &Connection, root: &Path) -> Result<()> {
    let mut q=db.prepare("SELECT token FROM mg_jobs j JOIN mg_operations o ON o.id=j.operation WHERE phase!='prepared' AND token IS NOT NULL AND NOT EXISTS(SELECT 1 FROM mg_saved s WHERE s.operation=j.operation)")?;
    let tokens = q
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(q);
    for token in tokens {
        let file = path(root, token.parse()?);
        match fs::remove_file(file) {
            Ok(()) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(_) => continue,
        }
        db.execute("UPDATE mg_jobs SET token=NULL WHERE token=?", [token])?;
    }
    Ok(())
}
pub(super) fn restart(db: &Connection, root: &Path) -> Result<()> {
    db.execute("UPDATE mg_operations SET guidance='Retry interrupted installation recovery.' WHERE phase='prepared' AND id IN (SELECT operation FROM mg_game_cleanup)",[])?;
    // Interrupted additive maintenance can be repeated. Keep publication
    // journals intact for installation recovery.
    db.execute(
        "UPDATE mg_operations SET phase='cancelled' WHERE phase='prepared' AND guidance IS NULL
        AND action IN ('repair','verify','restore') AND id NOT IN (SELECT operation FROM mg_jobs)
        AND id NOT IN (SELECT operation FROM mg_game_cleanup)",
        [],
    )?;
    db.execute("UPDATE mg_operations SET guidance='Recovery pending. Reopen the launcher after closing the program or plugin host.'
        WHERE phase='prepared' AND id IN (SELECT operation FROM mg_jobs WHERE state='replacing')",[])?;
    db.execute(
        "UPDATE mg_jobs SET state='paused' WHERE state IN ('queued','downloading','verifying')
        AND operation IN (SELECT id FROM mg_operations WHERE phase='prepared')
        AND operation NOT IN (SELECT operation FROM mg_game_cleanup)",
        [],
    )?;
    collect(db, root)
}
fn existing(db: &Connection, request: Uuid, s: &Selection) -> Result<Option<String>> {
    let prior = db
        .query_row(
            "SELECT operation,selection FROM mg_jobs WHERE request=?",
            [request.to_string()],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?;
    if let Some((id, selection)) = prior {
        if selection != serde_json::to_string(s)? {
            return Err("Request already used".into());
        }
        return Ok(Some(id));
    }
    Ok(None)
}
pub(super) fn enqueue(
    db: &Connection,
    root: &Path,
    request: Uuid,
    s: &Selection,
    reviewed: Option<&str>,
) -> Result<(String, Option<Attempt>)> {
    let tx = db.unchecked_transaction()?;
    let result = enqueue_in(&tx, root, request, s, reviewed)?;
    tx.commit()?;
    Ok(result)
}
fn enqueue_in(
    db: &rusqlite::Transaction<'_>,
    root: &Path,
    request: Uuid,
    s: &Selection,
    reviewed: Option<&str>,
) -> Result<(String, Option<Attempt>)> {
    if let Some(id) = existing(db, request, s)? {
        return Ok((id, None));
    }
    let plan = s.plan(db, root)?;
    if s.batch && plan.action != "update" {
        return Err(STALE.into());
    }
    if (s.batch || s.automatic) && maintenance::declined(db, &s.product, &s.digest)? {
        return Err("This release was declined.".into());
    }
    if let Some(expected) = reviewed
        && review(db, &s.product)? != expected
    {
        return Err(STALE.into());
    }
    if db
        .prepare("SELECT 1 FROM mg_operations WHERE product=? AND phase='prepared'")?
        .exists([&s.product])?
    {
        return Err("This product already has an operation in Downloads.".into());
    }
    let expires = now() + 24 * 3600;
    let seal = binding(db, s, &plan, expires)?;
    let tx = db;
    let id = queue::begin(tx, &s.product, &plan.name, &plan.action)?;
    let token = (!plan.local).then(|| Uuid::new_v4().to_string());
    tx.execute("INSERT INTO mg_jobs(operation,request,selection,binding,expires,state,token,total) VALUES(?,?,?,?,?,'queued',?,?)",
        params![id,request.to_string(),serde_json::to_string(s)?,seal,expires,token,if plan.local{0}else{plan.build.archive_bytes as i64}])?;
    tx.execute("UPDATE mg_operations SET guidance=NULL WHERE id=?", [&id])?;
    Ok((id.clone(), Some(Attempt { id, number: 0 })))
}

impl Attempt {
    fn valid(&self, db: &Connection, state: &str) -> Result<bool> {
        Ok(db.prepare("SELECT 1 FROM mg_jobs j JOIN mg_operations o ON o.id=j.operation WHERE operation=? AND attempt=? AND state=? AND phase='prepared'")?.exists(params![self.id,self.number,state])?)
    }
    fn transition(&self, db: &Connection, from: &str, to: &str) -> Result<()> {
        if !self.valid(db, from)? {
            return Err("Attempt stopped".into());
        }
        db.execute(
            "UPDATE mg_jobs SET state=? WHERE operation=?",
            params![to, self.id],
        )?;
        Ok(())
    }
    fn resolve(&self, db: &Connection, root: &Path) -> Result<(Selection, Plan)> {
        let (raw, seal, expires): (String, String, i64) = db.query_row(
            "SELECT selection,binding,expires FROM mg_jobs WHERE operation=?",
            [&self.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let s: Selection = serde_json::from_str(&raw)?;
        let p = s.plan(db, root)?;
        if (s.batch || s.automatic) && maintenance::declined(db, &s.product, &s.digest)? {
            return Err(STALE.into());
        }
        if !p.local
            && db
                .prepare("SELECT 1 FROM mg_jobs WHERE operation=? AND token IS NULL")?
                .exists([&self.id])?
        {
            return Err(STALE.into());
        }
        if now() > expires {
            return Err(STALE.into());
        }
        if seal != binding(db, &s, &p, expires)? {
            // Schema 2 used generic labels for version changes. Only accept
            // the original recorded label with an otherwise identical seal.
            let legacy = if s.product.starts_with("games:") {
                "switch"
            } else {
                "install"
            };
            if s.batch
                || !matches!(p.action.as_str(), "update" | "rollback")
                || !db
                    .prepare("SELECT 1 FROM mg_operations WHERE id=? AND action=?")?
                    .exists([self.id.as_str(), legacy])?
            {
                return Err(STALE.into());
            }
            let mut old = s.plan(db, root)?;
            old.action = legacy.into();
            if seal != binding(db, &s, &old, expires)? {
                return Err(STALE.into());
            }
        }
        Ok((s, p))
    }
    fn failed(&self, db: &Connection, reason: &str) -> Result<()> {
        let tx = db.unchecked_transaction()?;
        let state = if reason.contains("Close ") {
            "waiting"
        } else {
            "failed"
        };
        if tx.execute("UPDATE mg_jobs SET state=? WHERE operation=? AND attempt=? AND state IN ('queued','downloading','verifying')",
            params![state,self.id,self.number])?==1{
            tx.execute("UPDATE mg_operations SET guidance=? WHERE id=? AND phase='prepared'",params![reason,self.id])?;
        }
        tx.execute("UPDATE mg_operations SET guidance='Replacement interrupted. Reopen the launcher for recovery.'
            WHERE id=? AND phase='prepared' AND id IN (SELECT operation FROM mg_jobs WHERE state='replacing' AND attempt=?)",
            params![self.id,self.number])?;
        tx.commit()?;
        Ok(())
    }
}
pub(super) fn control(
    db: &Connection,
    root: &Path,
    id: String,
    action: &str,
) -> Result<Option<Attempt>> {
    let tx = db.unchecked_transaction()?;
    let (state,number,retry):(String,i64,Option<i64>)=tx.query_row("SELECT state,attempt,retry_at FROM mg_jobs j JOIN mg_operations o ON j.operation=o.id WHERE operation=? AND phase='prepared'",[&id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    if !queue::actions(&state).contains(&action) {
        return Err("Operation cannot be changed now".into());
    }
    if action == "cancel" {
        queue::finish(&tx, &id, false)?;
        tx.commit()?;
        collect(db, root)?;
        return Ok(None);
    }
    let run = action != "pause";
    let next = Attempt {
        id,
        number: number + i64::from(run),
    };
    if run {
        if retry.is_some_and(|t| t > now()) {
            return Err("Wait until the server retry time".into());
        }
        next.resolve(&tx, root)?;
    }
    tx.execute(
        "UPDATE mg_jobs SET state=?,attempt=?,retry_at=NULL,speed=0 WHERE operation=?",
        params![if run { "queued" } else { "paused" }, next.number, next.id],
    )?;
    tx.execute(
        "UPDATE mg_operations SET guidance=NULL WHERE id=?",
        [&next.id],
    )?;
    tx.commit()?;
    Ok(run.then_some(next))
}

impl Library {
    pub(super) async fn changed(&self) {
        self.changes.lock().await.invalidate();
    }
    pub(super) fn schedule(self: &Arc<Self>, job: Attempt) {
        let lib = self.clone();
        tauri::async_runtime::spawn(async move {
            let _ = lib.run_job(job).await;
        });
    }
    pub(super) async fn run_job(&self, job: Attempt) -> Result<()> {
        let _permit = self
            .barrier
            .try_read()
            .map_err(|_| "Launcher activation in progress")?;
        self.changed().await;
        let result = self.perform(&job).await;
        {
            let db = self.db.lock().await;
            if let Err(e) = &result {
                job.failed(&db, &e.to_string())?;
            }
            collect(&db, &self.root)?;
        }
        self.changed().await;
        result
    }
    async fn perform(&self, job: &Attempt) -> Result<()> {
        // Only one attempt may write a given partial file, even if a pause
        // and resume arrive before the prior socket has been dropped.
        let gate = {
            let mut gates = self.writers.lock().await;
            gates.retain(|_, g| g.strong_count() > 0);
            let entry = gates.entry(job.id.clone()).or_default();
            let lock = entry.upgrade().unwrap_or_default();
            *entry = Arc::downgrade(&lock);
            lock
        };
        let _writer = gate.lock().await;
        let permit = queue::watch_transfer(
            async { Ok(self.slots.acquire().await?) },
            || async { job.valid(&*self.db.lock().await, "queued") },
            || -> Box<dyn std::error::Error + Send + Sync> { "Attempt stopped".into() },
        )
        .await?;
        let (selection, plan) = {
            let db = self.db.lock().await;
            if !job.valid(&db, "queued")? {
                return Err("Attempt stopped".into());
            }
            let resolved = job.resolve(&db, &self.root)?;
            job.transition(
                &db,
                "queued",
                if resolved.1.local {
                    "verifying"
                } else {
                    "downloading"
                },
            )?;
            resolved
        };
        self.changed().await;
        let archive = if plan.local {
            None
        } else {
            Some(
                queue::watch_transfer(
                    self.fetch(job, &plan),
                    || async { job.valid(&*self.db.lock().await, "downloading") },
                    || "Transfer interrupted".into(),
                )
                .await?,
            )
        };
        drop(permit);
        if !plan.local {
            job.transition(&*self.db.lock().await, "downloading", "verifying")?;
        }
        self.changed().await;
        let staged = if let Some(mut file) = archive {
            let prior = if let Some(id) = selection.product.strip_prefix("games:") {
                installed(&*self.db.lock().await, id)?
            } else {
                None
            };
            let b = plan.build;
            let root = self.root.clone();
            tokio::task::spawn_blocking(move || -> Result<_> {
                if file.metadata()?.len() != b.archive_bytes || hash(&mut file)? != b.archive_sha256
                {
                    return Err("Package checksum mismatch".into());
                }
                let (stage, _) = extract(&mut file, &b, &root)?;
                if let Some(entry) = &b.entry {
                    if !platform::trust::architecture(&fs::read(
                        stage.path().join(&b.root_name).join(entry),
                    )?) {
                        return Err("Incompatible binary".into());
                    }
                    save_inventory(&mut file, stage.path())?;
                    if let Some(old) = prior {
                        Self::check_outgoing(&root, &old)?;
                    }
                }
                Ok(Some(stage))
            })
            .await??
        } else {
            None
        };
        let db = self.db.lock().await;
        if !job.valid(&db, "verifying")? {
            return Err("Attempt stopped".into());
        }
        let (s, _) = job.resolve(&db, &self.root)?;
        if let Some(id) = s.product.strip_prefix("games:") {
            let (raw, data) = Self::cached(&db)?;
            let game = data.game(id)?;
            self.publish_game(
                db,
                game,
                &s.tag,
                &raw,
                staged.ok_or("Missing package")?.path(),
                games::Publication::Transfer(&job.id),
            )
            .await?;
        } else {
            self.invalidate_plugins();
            plugins::activate(
                &db,
                &self.root,
                &s,
                &job.id,
                staged.as_ref().map(|t| t.path()),
            )?;
        }
        Ok(())
    }
    async fn checkpoint(&self, job: &Attempt, data: &Partial<'_>, speed: i64) -> Result<()> {
        let prefix = data.sync_prefix()?;
        {
            let db = self.db.lock().await;
            if !job.valid(&db, "downloading")? {
                return Err("Attempt stopped".into());
            }
            db.execute(
                "UPDATE mg_jobs SET received=?,prefix=?,validator=?,speed=? WHERE operation=?",
                params![data.received as i64, prefix, data.validator, speed, job.id],
            )?;
            // Progress must not trigger a full catalog and plugin inventory read.
            let items = queue::Queue::Live(&db).snapshot()?;
            let mut changes = self.changes.lock().await;
            changes.revision += 1;
            let revision = changes.revision;
            changes
                .events
                .emit(|| revision, Kind::OperationChanged, Value::Array(items));
        }
        Ok(())
    }
    async fn fetch(&self, job: &Attempt, plan: &Plan) -> Result<File> {
        let b = &plan.build;
        let mut data = {
            let db = self.db.lock().await;
            if !job.valid(&db, "downloading")? {
                return Err("Attempt stopped".into());
            }
            let (token, len, etag, prefix): (String, i64, Option<String>, Option<String>) = db
                .query_row(
                    "SELECT token,received,validator,prefix FROM mg_jobs WHERE operation=?",
                    [&job.id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )?;
            let token = token.parse()?;
            let file = platform::roots::private_file(&path(&self.root, token))?;
            drop(db);
            Partial::restore(
                &job.id,
                b,
                Archive { file, token },
                len.try_into()?,
                etag,
                prefix,
            )?
        };
        self.checkpoint(job, &data, 0).await?;
        #[cfg(test)]
        if let Some(rehearsal) = &self.rehearsal {
            rehearsal.transfer(self, job, plan, &mut data).await?;
            return Ok(data.archive.file);
        }
        let http = Http::new(HOST).map_err(|_| "Network unavailable")?;
        while let Some(part) = data.current() {
            let mut stream = match http
                .release_part(
                    &plan.repo,
                    &plan.tag,
                    part,
                    data.offset(),
                    data.validator.as_deref(),
                )
                .await
            {
                Ok(stream) => stream,
                Err(Failure::Throttled(delay)) => {
                    self.db.lock().await.execute(
                        "UPDATE mg_jobs SET retry_at=? WHERE operation=? AND attempt=?",
                        params![now() + delay.clamp(1, 86400) as i64, job.id, job.number],
                    )?;
                    return Err("Server requested a delay. Retry later.".into());
                }
                Err(Failure::Denied) => {
                    return Err("Invalid download response. Refresh and retry.".into());
                }
                Err(_) => {
                    return Err("Download unavailable. Check the connection and retry.".into());
                }
            };
            if stream.offset == 0 && data.offset() != 0 {
                data.reset()?;
                self.checkpoint(job, &data, 0).await?;
            }
            let start = Instant::now();
            let mut last = start;
            let initial = data.received;
            let mut left = part.bytes - stream.offset;
            while let Some(chunk) = stream
                .next()
                .await
                .map_err(|_| "Connection interrupted. Retry to resume.")?
            {
                left = left
                    .checked_sub(chunk.len() as u64)
                    .ok_or("Unexpected download length")?;
                if data.write_chunk(&chunk, stream.etag.as_deref()).is_err() {
                    self.checkpoint(job, &data, 0).await?;
                    return Err(
                        "Package verification or write failed. Check disk space and retry.".into(),
                    );
                }
                if last.elapsed().as_millis() >= 350 || left == 0 {
                    let speed = ((data.received - initial) as f64
                        / start.elapsed().as_secs_f64().max(0.001))
                        as i64;
                    self.checkpoint(job, &data, speed).await?;
                    last = Instant::now();
                }
            }
            if left != 0 {
                return Err("Incomplete download. Retry to resume.".into());
            }
        }
        Ok(data.archive.file)
    }
}

pub(super) fn replacing(tx: &rusqlite::Transaction<'_>, id: &str) -> Result<()> {
    if tx.execute(
        "UPDATE mg_jobs SET state='replacing' WHERE operation=? AND state='verifying'",
        [id],
    )? != 1
    {
        return Err(STALE.into());
    }
    Ok(())
}

pub(super) async fn confirm(
    lib: &Library,
    request: Uuid,
    s: &Selection,
    reviewed: &str,
) -> Result<(String, Option<Attempt>)> {
    if let Some(id) = existing(&*lib.db.lock().await, request, s)? {
        return Ok((id, None));
    }
    if s.product.starts_with("plugins:") {
        let bytes = plugins::fetch_feed().await?;
        let db = lib.db.lock().await;
        plugins::update_feed(&db, bytes)?;
        drop(db);
        lib.changed().await;
    }
    enqueue(&*lib.db.lock().await, &lib.root, request, s, Some(reviewed))
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::Rehearsal;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BatchEntry {
    request_id: Uuid,
    product: String,
    digest: String,
    tag: String,
    review: String,
    consent: bool,
}

fn authorize_batch(
    lib: &Library,
    db: &Connection,
    entries: Vec<BatchEntry>,
) -> Result<(Vec<Value>, Vec<Attempt>)> {
    let mut seen = std::collections::HashSet::new();
    let mut jobs = vec![];
    let mut results = vec![];
    let tx = db.unchecked_transaction()?;
    for e in entries {
        if !e.consent || !seen.insert(e.product.clone()) {
            return Err("Review each update exactly once.".into());
        }
        let s = Selection {
            product: e.product,
            tag: e.tag,
            digest: e.digest,
            automatic: false,
            batch: true,
        };
        if existing(&tx, e.request_id, &s)?.is_none() {
            if let Some(id) = s.product.strip_prefix("games:") {
                Library::check_outgoing(&lib.root, &installed(&tx, id)?.ok_or(STALE)?)?;
            } else if let Some(id) = s.product.strip_prefix("plugins:") {
                plugins::check_batch(&tx, &lib.root, id)?;
            }
        }
        let (id, job) = enqueue_in(&tx, &lib.root, e.request_id, &s, Some(&e.review))?;
        if let Some(job) = job {
            jobs.push(job)
        }
        results.push(json!({"product":s.product,"digest":s.digest,"operationId":id}));
    }
    tx.commit()?;
    Ok((results, jobs))
}

pub(super) async fn batch(lib: &Arc<Library>, entries: Vec<BatchEntry>) -> Result<Value> {
    if entries.is_empty() || entries.len() > 128 {
        return Err("Invalid update selection".into());
    }
    if entries.iter().any(|e| e.product.starts_with("games:")) {
        lib.handle(Request::Refresh {}).await?;
    }
    if entries.iter().any(|e| e.product.starts_with("plugins:")) {
        let raw = plugins::fetch_feed().await?;
        plugins::update_feed(&*lib.db.lock().await, raw)?;
    }
    let (results, jobs) = authorize_batch(lib, &*lib.db.lock().await, entries)?;
    lib.changes.lock().await.batch_ids = results
        .iter()
        .filter_map(|r| r["operationId"].as_str().map(str::to_owned))
        .collect();
    for job in jobs {
        lib.schedule(job);
    }
    Ok(json!(results))
}

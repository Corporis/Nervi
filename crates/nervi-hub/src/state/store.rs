//! The single write point for every job the hub knows about.
//!
//! Nothing here is a surface concern: no ribbon geometry, no status derivation,
//! and no synthesized local actions — producer actions are echoed verbatim,
//! Open/Copy are derived where they are used.
//!
//! Besides the jobs it keeps a `departed` buffer (SessionEnd evicts
//! immediately, so a plain frame diff would lose the terminal state) and the
//! per-job `timeline` published inside each job.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::ser::SerializeSeq;
use serde::{Serialize, Serializer};
use serde_json::Value;

use crate::clock::Clock;
use crate::model::{
    Attention, Current, Event, EventKind, Health, Job, Lifecycle, Outcome, WireTime,
};

use super::dedupe::SeenEvents;
use super::demo::DemoRows;
use super::reaper::{PidProbe, Reaper};
use super::timeline::{TimelineEntry, Timelines};

/// This machine's open jobs the hub keeps at most; see `keep_under_cap`.
pub const MAX_LOCAL_JOBS: usize = 500;

/// Every job and its timeline.
///
/// In memory only: jobs and timelines never touch disk.
pub struct JobStore {
    clock: Arc<dyn Clock>,
    /// Alias for "this machine" — fills empty job aliases and gates the reaper.
    machine_alias: String,
    /// This machine's terminal host (`MachineName`), stamped on every local
    /// job's `extensions.terminal`. `None` keeps what the producer said.
    machine_name: Option<String>,
    reaper: Reaper,
    jobs: BTreeMap<String, Job>,
    timelines: Timelines,
    seen: SeenEvents,
    last_hooks: BTreeMap<(String, String), String>,
    departed: Vec<Job>,
    pub(crate) instance_id: String,
    pub(crate) revision: u64,
    pub(crate) machine_id: String,
    pub(crate) remote_jobs: BTreeMap<String, Vec<Value>>,
    pub(crate) machines: BTreeMap<String, Value>,
}

/// Open fields a snapshot inherits from the job it replaces.
///
/// A hook is one process per event, so only the `UserPromptSubmit` run ever
/// sees the prompt — every snapshot after it would blank the field. The
/// same is true of the controlling terminal: the hook process is often off
/// a tty, and a later event must not wipe the device a previous one named.
/// Patches already merge per key (`state/patch.rs`); this is the same promise
/// at the snapshot door, kept deliberately narrow: facts *about* the job that
/// a producer states once, never live status (which must be free to go away).
const STICKY_EXTENSIONS: [&str; 4] = [
    "lastPrompt",
    "lastPromptAt",
    "terminal",
    crate::hook::approval::PROMPT_EXTENSION,
];

/// A job as published: its own wire shape plus the timeline the hub keeps for it.
///
/// Borrowed rather than owned, so the frame that publishes a whole job set
/// serialises straight out of the store — no intermediate `serde_json::Value`
/// tree to build and walk a second time.
pub struct JobView<'a> {
    job: &'a Job,
    timeline: &'a [TimelineEntry],
    display: crate::projection::Display,
}

impl Serialize for JobView<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut value = serde_json::to_value(self.job).map_err(serde::ser::Error::custom)?;
        value["timeline"] =
            serde_json::to_value(self.timeline).map_err(serde::ser::Error::custom)?;
        value["display"] =
            serde_json::to_value(&self.display).map_err(serde::ser::Error::custom)?;
        let location = self.job.location.clone().unwrap_or_default();
        let mut actions: Vec<_> = self
            .job
            .actions
            .iter()
            .filter(|a| {
                matches!(
                    a.kind.as_str(),
                    "open" | "focus" | "open_logs" | "copy_summary"
                )
            })
            .cloned()
            .collect();
        for action in crate::hook::build::local_actions(&location) {
            if !actions
                .iter()
                .any(|a| a.id == action.id || a.kind == action.kind)
            {
                actions.push(action);
            }
        }
        actions.sort_by_key(|a| match a.kind.as_str() {
            "open" | "focus" => 0,
            "copy_summary" => 1,
            _ => 2,
        });
        value["actions"] = serde_json::to_value(actions).map_err(serde::ser::Error::custom)?;
        value.serialize(serializer)
    }
}
impl<'a> JobView<'a> {
    /// A row that has left: eviction forgot its timeline, and a surface must
    /// parse one job shape rather than two, so it publishes an empty one.
    pub(crate) fn departed(job: &'a Job) -> Self {
        Self {
            job,
            timeline: &[],
            display: crate::projection::display(job),
        }
    }
}

/// The live job set as a serde sequence, borrowed from the store.
///
/// A frame serialises this instead of collecting a `Vec<JobView>` it would
/// drop immediately after writing.
pub struct JobsSeq<'a>(pub &'a JobStore);

impl Serialize for JobsSeq<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.0.jobs.len()))?;
        let mut jobs: Vec<_> = self.0.jobs.values().collect();
        jobs.sort_by_key(|job| crate::projection::display(job).order_key);
        for job in jobs {
            seq.serialize_element(&JobView {
                job,
                display: crate::projection::display(job),
                timeline: self.0.timelines.of(&job.id),
            })?;
        }
        seq.end()
    }
}

impl JobStore {
    pub fn new(clock: Arc<dyn Clock>, machine_alias: String, probe: Arc<dyn PidProbe>) -> Self {
        Self {
            clock,
            machine_alias,
            machine_name: None,
            reaper: Reaper::new(probe),
            jobs: BTreeMap::new(),
            timelines: Timelines::default(),
            seen: SeenEvents::default(),
            last_hooks: BTreeMap::new(),
            departed: Vec::new(),
            instance_id: format!(
                "{}-{}",
                std::process::id(),
                time::OffsetDateTime::now_utc().unix_timestamp_nanos()
            ),
            revision: 0,
            machine_id: crate::federation::ephemeral_machine_id(),
            remote_jobs: BTreeMap::new(),
            machines: BTreeMap::new(),
        }
    }

    /// Report jobs as this machine's, `id` (`federation::machine_id`), rather
    /// than under the fresh identity a new store starts with.
    #[must_use]
    pub fn with_machine_id(mut self, id: String) -> Self {
        self.machine_id = id;
        self
    }

    /// Name this machine's terminals by `name` from now on.
    #[must_use]
    pub fn with_machine_name(mut self, name: Option<String>) -> Self {
        self.machine_name = name;
        self
    }

    /// The clock this store was assembled with.
    pub(crate) fn clock(&self) -> &dyn crate::clock::Clock {
        &*self.clock
    }

    // ── Ingest ──────────────────────────────────────────────────────────────

    /// Apply a snapshot batch; returns how many jobs were **seen**.
    ///
    /// Ended rows count too: the producer reported them, and
    /// `{"applied":N}` answers "how much of your batch did I read".
    pub fn remember_hook(&mut self, producer: &str, id: &str) -> bool {
        self.seen.remember(&format!("hook/{producer}/{id}"))
    }

    pub fn apply_snapshot(&mut self, jobs: Vec<Job>) -> usize {
        let seen = jobs.len();
        for job in jobs {
            self.store_snapshot(job);
        }
        seen
    }

    /// Apply one event; `false` means it changed nothing (duplicate id, stale
    /// version, or an unknown job with nothing to create from).
    pub fn apply_event(&mut self, event: Event) -> bool {
        self.revision += 1;
        if !self.seen.remember(&event.id) {
            return false;
        }
        if let Some(full) = self.body_to_apply(&event) {
            let title = if event.kind == EventKind::Snapshot {
                "Snapshot"
            } else {
                "Created"
            };
            let job_id = full.id.clone();
            self.store_snapshot(full);
            self.timelines.record(
                &job_id,
                event.kind.wire(),
                title.to_string(),
                event.timestamp,
            );
            return true;
        }
        if self.jobs.contains_key(&event.job_id) {
            self.patch_existing(&event)
        } else {
            self.open_on_miss(&event)
        }
    }

    /// The full job body an event carries, when the store applies it as a
    /// snapshot rather than a patch.
    fn body_to_apply(&self, event: &Event) -> Option<Job> {
        let full = event.job.clone()?;
        let as_snapshot = event.kind == EventKind::Snapshot
            || event.kind == EventKind::JobCreated
            || !self.jobs.contains_key(&event.job_id);
        as_snapshot.then_some(full)
    }

    fn store_snapshot(&mut self, mut job: Job) {
        self.revision += 1;
        // Job-level alias fallback, after envelope-level normalisation.
        if job.alias.is_empty() {
            job.alias.clone_from(&self.machine_alias);
        }
        if let Some(stored) = self.jobs.get(&job.id) {
            if job.version < stored.version {
                return;
            }
            // Tool chatter rewrites the snapshot. Keep the anchors the panel
            // sorts on, the same way `sealed` keeps them when a job ends.
            job.created_at = stored.created_at;
            job.started_at = Some(stored.started_at.unwrap_or(stored.created_at));
            for key in STICKY_EXTENSIONS {
                if job.extensions.contains_key(key) {
                    continue;
                }
                if let Some(value) = stored.extensions.get(key) {
                    job.extensions.insert(key.to_string(), value.clone());
                }
            }
        }
        if job.is_ended() {
            let ended = self.sealed(job);
            self.evict_ended(ended);
            return;
        }
        self.remember_pid_start(&mut job);
        self.jobs.insert(job.id.clone(), job);
        self.keep_under_cap();
    }

    fn patch_existing(&mut self, event: &Event) -> bool {
        let Some(stored) = self.jobs.get(&event.job_id) else {
            return false;
        };
        if event
            .version
            .is_some_and(|version| version < stored.version)
        {
            return false;
        }
        let mut next = stored.patched(event);
        next.version = match event.version {
            Some(version) => next.version.max(version),
            None => next.version.saturating_add(1),
        };
        next.updated_at = next.updated_at.max(event.timestamp);
        self.keep_or_evict(next, event)
    }

    /// Create-on-miss: only a `job.created` event, or one carrying a name, may
    /// open a job that the hub has never heard of.
    fn open_on_miss(&mut self, event: &Event) -> bool {
        if event.kind != EventKind::JobCreated && event.name.is_none() {
            return false;
        }
        let opened = Job::opened_by(event, &self.machine_alias);
        let next = opened.patched(event);
        self.keep_or_evict(next, event)
    }

    /// Store the patched job, or let it leave if the event closed it. A closed
    /// session is never inserted into the panel first.
    fn keep_or_evict(&mut self, mut next: Job, event: &Event) -> bool {
        if next.is_ended() {
            self.evict_ended(next);
            return true;
        }
        self.remember_pid_start(&mut next);
        self.timelines.record(
            &next.id,
            event.kind.wire(),
            event.timeline_title(),
            event.timestamp,
        );
        self.jobs.insert(next.id.clone(), next);
        self.keep_under_cap();
        true
    }

    /// A quiet row stays until its session ends or its process is gone
    /// (`reaper`): a conversation may wait days for its human. Only past
    /// [`MAX_LOCAL_JOBS`], far beyond any real desk, does the least recently
    /// updated one leave, so a producer that never ends its sessions cannot
    /// grow the hub without bound.
    fn keep_under_cap(&mut self) {
        while self.jobs.len() > MAX_LOCAL_JOBS {
            let Some(oldest) = self
                .jobs
                .values()
                .min_by_key(|job| job.updated_at)
                .map(|job| job.id.clone())
            else {
                return;
            };
            tracing::warn!(job = oldest, "too many open jobs; the stalest one leaves");
            self.end_locally(&oldest, "evicted", "Too many open jobs", Outcome::Cancelled);
            if self.jobs.contains_key(&oldest) {
                return;
            }
        }
    }

    // ── Leaving ─────────────────────────────────────────────────────────────

    /// A closing job with its stored duration anchors kept, and `endedAt`
    /// filled from the injected clock when the producer left it out.
    fn sealed(&self, job: Job) -> Job {
        let mut ended = job;
        if let Some(stored) = self.jobs.get(&ended.id) {
            ended.created_at = stored.created_at;
            ended.started_at = Some(stored.started_at.unwrap_or(stored.created_at));
        }
        if ended.ended_at.is_none() {
            ended.ended_at = Some(self.now());
        }
        ended
    }

    /// Session closed: keep the terminal state for subscribers, then drop the
    /// row. There is no Success linger — only open work stays visible.
    fn evict_ended(&mut self, ended: Job) {
        self.revision += 1;
        let id = ended.id.clone();
        self.jobs.remove(&id);
        self.timelines.forget(&id);
        self.departed.push(ended);
    }

    /// Terminal states since the last call, drained.
    pub fn take_departed(&mut self) -> Vec<Job> {
        std::mem::take(&mut self.departed)
    }

    /// The same terminal states, drained and deduplicated.
    ///
    /// One rule the typed drain above does not carry, and it belongs to the
    /// frame that publishes them: one id appears at most once — a producer that
    /// reports the end twice inside a window leaves only its last word.
    pub(crate) fn drain_departed_deduped(&mut self) -> Vec<Job> {
        let mut last: BTreeMap<String, Job> = BTreeMap::new();
        for job in self.take_departed() {
            last.insert(job.id.clone(), job);
        }
        last.into_values().collect()
    }

    /// Record the producer process's start token beside `extensions.pid`.
    ///
    /// Taken when the producer checks in, so a later `kill(pid, 0)` that still
    /// says alive can be told from the process that reported. No pid, or a pid
    /// the OS will not time, leaves no token — absence is not an exit. A
    /// failed read keeps the token already stored for this same pid.
    fn remember_pid_start(&self, job: &mut Job) {
        let previous = self
            .jobs
            .get(&job.id)
            .filter(|stored| stored.producer_pid() == job.producer_pid())
            .and_then(|stored| stored.pid_start().map(str::to_string));
        let Some(pid) = job.producer_pid() else {
            job.set_pid_start(None);
            return;
        };
        if let Some(token) = self.reaper.start_of(pid) {
            job.set_pid_start(Some(token));
            return;
        }
        job.set_pid_start(previous);
    }

    /// Local policy closes a row when its producer process is gone: the pid
    /// died, or it now belongs to a process that started later. Producers are
    /// not told — the hub never signals an agent.
    fn end_locally(&mut self, id: &str, reason: &str, summary: &str, outcome: Outcome) {
        let now = self.now();
        let Some(stored) = self.jobs.get(id) else {
            return;
        };
        if stored.is_ended() {
            return;
        }
        let mut ended = stored.clone();
        ended.lifecycle = Lifecycle::Ended;
        ended.outcome = Some(outcome);
        ended.ended_at = Some(now);
        ended.updated_at = now;
        ended.version = ended.version.saturating_add(1);
        ended.attention = Attention::default();
        ended.health = Health::Ok;
        ended.current = Some(Current {
            kind: "idle".to_string(),
            name: None,
            summary: Some(summary.to_string()),
            detail: None,
            started_at: None,
        });
        ended
            .extensions
            .insert("endReason".to_string(), Value::String(reason.to_string()));
        self.evict_ended(ended);
    }

    // ── Maintenance ─────────────────────────────────────────────────────────

    /// Periodic tick: end the rows whose local producer process is gone.
    ///
    /// Reports whether it changed anything, so a caller driving it on a timer
    /// can tell a quiet tick from one that closed a row — the hub publishes a
    /// frame for the second kind only.
    pub fn reap(&mut self) -> bool {
        let now = self.now();
        let victims = self.reaper.victims(self.jobs.values(), now);
        let reaped = !victims.is_empty();
        for victim in victims {
            self.end_locally(
                &victim.job_id,
                "process_gone",
                &victim.summary,
                Outcome::Cancelled,
            );
        }
        if reaped {
            self.revision += 1;
        }
        reaped
    }

    /// Seed the demo rows.
    ///
    /// They enter through the same door as any reported job, so a demo row is
    /// subject to every rule a real one is — including this machine's alias.
    pub fn load_demo(&mut self) {
        let now = self.now();
        for job in DemoRows::new(self.machine_alias.clone(), now).jobs() {
            let id = job.id.clone();
            self.store_snapshot(job);
            self.timelines
                .record(&id, "snapshot", "Demo loaded".to_string(), now);
        }
    }

    /// Admin wipe. Not a lifecycle transition, so nothing departs.
    pub fn clear(&mut self) {
        self.revision += 1;
        self.jobs.clear();
        self.departed.clear();
        self.timelines.clear();
        self.seen.clear();
        self.last_hooks.clear();
    }

    // ── Publication ─────────────────────────────────────────────────────────

    /// Live conversation rows for this producer in this workspace.
    ///
    /// Used by hook ingest to close a superseded session when the in-memory
    /// slot map was empty (hub restart) or the new session never sent
    /// `SessionStart`.
    pub fn live_ids_in_workspace(&self, producer_id: &str, workspace: &str) -> Vec<String> {
        if workspace.is_empty() {
            return Vec::new();
        }
        self.jobs
            .values()
            .filter(|job| {
                job.producer.id == producer_id
                    && job
                        .context
                        .as_ref()
                        .and_then(|context| context.workspace.as_deref())
                        == Some(workspace)
            })
            .map(|job| job.id.clone())
            .collect()
    }

    pub(crate) fn live_job(&self, id: &str) -> Option<&Job> {
        self.jobs.get(id)
    }

    /// Stored UI slot for `id`, when the row recorded one.
    pub fn stored_slot(&self, id: &str) -> Option<&str> {
        let text = self.jobs.get(id)?.extensions.get("slot")?.as_str()?;
        let text = text.trim();
        if text.is_empty() { None } else { Some(text) }
    }

    /// Every stored job as a bare JSON array, each with its timeline.
    ///
    /// Same [`JobsSeq`] walk as an SSE frame — no intermediate `Vec<JobView>`.
    pub fn jobs_json(&self) -> Value {
        let mut rows = self
            .local_jobs_json()
            .as_array()
            .cloned()
            .unwrap_or_default();
        for jobs in self.remote_jobs.values() {
            rows.extend(jobs.iter().cloned());
        }
        rows.sort_by(|a, b| {
            a["display"]["orderKey"]
                .as_str()
                .cmp(&b["display"]["orderKey"].as_str())
                .then_with(|| a["id"].as_str().cmp(&b["id"].as_str()))
        });
        for (index, row) in rows.iter_mut().enumerate() {
            let online = row["machineId"].as_str() == Some(&self.machine_id)
                || self
                    .machines
                    .values()
                    .any(|m| m["machineId"] == row["machineId"] && m["state"] == "connected");
            row["display"]["sourceOnline"] = serde_json::json!(online);
            row["display"]["machineGroup"] = row["machineId"].clone();
            if !online {
                let label = row["display"]["statusLabel"].as_str().unwrap_or("Task");
                row["display"]["statusLabel"] = serde_json::json!(format!("{label} · Offline"));
            }
            row["display"]["order"] = serde_json::json!(index);
            row["extensions"]["hub"] = row["display"].clone();
        }
        Value::Array(rows)
    }

    pub fn remember_raw_hook(&mut self, producer: &str, session: &str, payload: &Value) -> bool {
        let key = (producer.to_owned(), session.to_owned());
        let raw = payload.to_string();
        if self.last_hooks.get(&key) == Some(&raw) {
            return false;
        }
        if self.last_hooks.len() >= 200 {
            self.last_hooks.pop_first();
        }
        self.last_hooks.insert(key, raw);
        true
    }
    pub fn local_jobs_json(&self) -> Value {
        let mut rows =
            serde_json::to_value(JobsSeq(self)).unwrap_or_else(|_| Value::Array(Vec::new()));
        if let Some(jobs) = rows.as_array_mut() {
            for job in jobs {
                job["machineId"] = Value::String(self.machine_id.clone());
                job["originJobId"] = job["id"].clone();
                job["display"]["machineLabel"] = serde_json::json!(self.machine_alias);
                if let Some(name) = &self.machine_name
                    && job["extensions"]["terminal"].is_object()
                {
                    job["extensions"]["terminal"]["host"] = serde_json::json!(name);
                }
            }
        }
        rows
    }

    fn now(&self) -> WireTime {
        WireTime::new(self.clock.now())
    }
}

//! State-core contract tests.
//!
//! What `model/` and `state/` expose, and the behaviour each part keeps.
//!
//! ─────────────────────────────────────────────────────────────────────────
//! API CONTRACT
//! ─────────────────────────────────────────────────────────────────────────
//!
//! ```text
//! nervi_hub::model
//!   pub struct Job      // serde, camelCase wire names, Clone + Debug
//!   pub struct Event    // serde, camelCase wire names, Clone + Debug
//!   pub struct Envelope // {alias?, machineKind?, jobs?, events?} — declared
//!                       // for the HTTP routes; NOT exercised in this file.
//!
//! nervi_hub::state
//!   pub const MAX_SEEN_EVENTS: usize          // 4000
//!   pub const SEEN_EVENT_EVICT_BATCH: usize   // 500
//!
//!   #[derive(Clone, Copy, Debug, PartialEq, Eq)]
//!   pub enum PidState { Alive, Dead, Denied }  // Denied == EPERM: exists, unsignalable
//!
//!   pub trait PidProbe: Send + Sync {
//!       fn state(&self, pid: i32) -> PidState;
//!   }
//!
//!   pub struct JobStore;
//!   impl JobStore {
//!       pub fn new(
//!           clock: Arc<dyn nervi_hub::clock::Clock>,
//!           machine_alias: String,
//!           probe: Arc<dyn PidProbe>,
//!       ) -> Self;
//!
//!       pub fn apply_snapshot(&mut self, jobs: Vec<Job>) -> usize;
//!       pub fn apply_event(&mut self, event: Event) -> bool;
//!       pub fn jobs_json(&self) -> serde_json::Value;
//!       pub fn take_departed(&mut self) -> Vec<Job>;
//!       pub fn reap(&mut self) -> bool;
//!       pub fn clear(&mut self);
//!   }
//! ```
//!
//! Semantics the signatures do not carry:
//!
//! * `apply_snapshot` returns the number of jobs **seen**, not stored — ended
//!   rows still count (`./scripts/nervi.sh --verify-loop` expects `applied:5`).
//! * `jobs_json` is a **bare array**; every element is the job's wire JSON plus
//!   a hub-maintained `"timeline"` array (always present, newest first, ≤ 40,
//!   entries `{id, jobId, kind, title, timestamp}` — `id` opaque, no uuid dep).
//! * Wire dates are RFC3339 **second precision, no fraction, `Z`**; `version`
//!   is a `u64` millisecond stamp (`hook::build` stamps the hub clock).
//! * Job decoding requires `id`, `createdAt`, `updatedAt`, `version`; the
//!   remaining fields may carry serde defaults. Event decoding requires `id`,
//!   `jobId`, `kind`, `timestamp`, `producerId`.
//! * `take_departed` drains: each evicted job's **terminal state**, once.
//! * `reap` is the maintenance tick: it ends rows whose local producer PID is
//!   gone, and reports whether anything changed.
//! * Producer actions are echoed verbatim; the hub never adds Open/Copy.
//!
//! Determinism: fake clock + fake `PidProbe`, hard-coded goldens, no wall
//! clock, no network, no filesystem.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use time::macros::datetime;

use nervi_hub::clock::FakeClock;
use nervi_hub::model::{Event, Job};
use nervi_hub::state::{JobStore, PidProbe, PidState};

// ── Fixtures ────────────────────────────────────────────────────────────────

/// Wire instant every fixture is anchored to (same value `./scripts/nervi.sh --verify-loop` uses).
const T0: &str = "2026-07-19T00:00:00Z";

/// The alias injected into `JobStore::new` — "this machine" for reaper rules.
const MACHINE_ALIAS: &str = "test-mac";

struct Fixture {
    store: JobStore,
    clock: Arc<FakeClock>,
    probe: Arc<FakeProbe>,
}

/// Store whose clock reads `T0` and whose probe calls every pid alive.
fn fixture() -> Fixture {
    fixture_with_default_pid(PidState::Alive)
}

fn fixture_with_default_pid(default: PidState) -> Fixture {
    let clock = Arc::new(FakeClock::new(datetime!(2026-07-19 00:00:00 UTC)));
    let probe = Arc::new(FakeProbe::new(default));
    let store = JobStore::new(clock.clone(), MACHINE_ALIAS.to_string(), probe.clone());
    Fixture {
        store,
        clock,
        probe,
    }
}

/// Fake `PidProbe`: a default verdict plus per-pid overrides and start tokens.
struct FakeProbe {
    default: PidState,
    inner: Mutex<ProbeTable>,
}

struct ProbeTable {
    states: HashMap<i32, PidState>,
    starts: HashMap<i32, String>,
    asked: Vec<i32>,
}

impl FakeProbe {
    fn new(default: PidState) -> Self {
        Self {
            default,
            inner: Mutex::new(ProbeTable {
                states: HashMap::new(),
                starts: HashMap::new(),
                asked: Vec::new(),
            }),
        }
    }

    fn set(&self, pid: i32, state: PidState) {
        self.lock().states.insert(pid, state);
    }

    fn set_start(&self, pid: i32, token: Option<&str>) {
        let mut inner = self.lock();
        match token {
            Some(token) => {
                inner.starts.insert(pid, token.to_string());
            }
            None => {
                inner.starts.remove(&pid);
            }
        }
    }

    fn asked(&self) -> Vec<i32> {
        self.lock().asked.clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ProbeTable> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl PidProbe for FakeProbe {
    fn state(&self, pid: i32) -> PidState {
        let mut inner = self.lock();
        inner.asked.push(pid);
        inner.states.get(&pid).copied().unwrap_or(self.default)
    }

    fn start(&self, pid: i32) -> Option<String> {
        let mut inner = self.lock();
        inner.asked.push(pid);
        inner.starts.get(&pid).cloned()
    }
}

/// Full wire job (every field the wire model requires) with `overrides` applied
/// on top, so each test states only the fields it is about.
fn job_fixture(id: &str, overrides: Value) -> Job {
    let base = json!({
        "id": id,
        "kind": "session",
        "name": id,
        "alias": MACHINE_ALIAS,
        "lifecycle": "active",
        "attention": { "level": "none" },
        "health": "ok",
        "progress": { "kind": "none" },
        "producer": { "id": "t" },
        "capabilities": [],
        "actions": [],
        "createdAt": T0,
        "startedAt": T0,
        "updatedAt": T0,
        "version": 1,
        "extensions": {}
    });
    serde_json::from_value(merged(base, overrides)).expect("job fixture must decode")
}

fn event_fixture(id: &str, job_id: &str, kind: &str, overrides: Value) -> Event {
    let base = json!({
        "id": id,
        "jobId": job_id,
        "kind": kind,
        "timestamp": T0,
        "producerId": "t"
    });
    serde_json::from_value(merged(base, overrides)).expect("event fixture must decode")
}

/// Shallow key overwrite — fixtures are flat enough that nested merging would
/// only hide which object a test actually asserts on.
fn merged(base: Value, overrides: Value) -> Value {
    let (Value::Object(mut base), Value::Object(overrides)) = (base, overrides) else {
        panic!("fixture and overrides must both be JSON objects");
    };
    for (key, value) in overrides {
        base.insert(key, value);
    }
    Value::Object(base)
}

// ── Assertion helpers ───────────────────────────────────────────────────────

fn at<'a>(value: &'a Value, pointer: &str) -> &'a Value {
    value
        .pointer(pointer)
        .unwrap_or_else(|| panic!("missing `{pointer}` in {value}"))
}

fn text(value: &Value, pointer: &str) -> String {
    at(value, pointer)
        .as_str()
        .unwrap_or_else(|| panic!("`{pointer}` is not a string in {value}"))
        .to_string()
}

fn number(value: &Value, pointer: &str) -> u64 {
    at(value, pointer)
        .as_u64()
        .unwrap_or_else(|| panic!("`{pointer}` is not a u64 in {value}"))
}

fn array(value: &Value) -> &Vec<Value> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("expected a bare JSON array, got {value}"))
}

fn job_in(jobs: &Value, id: &str) -> Value {
    array(jobs)
        .iter()
        .find(|job| job.get("id").and_then(Value::as_str) == Some(id))
        .cloned()
        .unwrap_or_else(|| panic!("job `{id}` missing from {jobs}"))
}

fn has_job(jobs: &Value, id: &str) -> bool {
    array(jobs)
        .iter()
        .any(|job| job.get("id").and_then(Value::as_str) == Some(id))
}

fn timeline_of(jobs: &Value, id: &str) -> Vec<Value> {
    let job = job_in(jobs, id);
    array(at(&job, "/timeline")).clone()
}

fn wire(job: &Job) -> Value {
    serde_json::to_value(job).expect("job must serialize")
}

// ── 1. Serde: wire fidelity ─────────────────────────────────────────────────

#[test]
fn test_job_dates_roundtrip_at_second_precision_utc() {
    let job = job_fixture(
        "claude-code:s1",
        json!({
            "createdAt": "2026-07-19T00:00:00Z",
            "startedAt": "2026-07-19T07:00:00Z",
            "updatedAt": "2026-07-19T08:10:00Z"
        }),
    );

    let value = wire(&job);

    assert_eq!(text(&value, "/createdAt"), "2026-07-19T00:00:00Z");
    assert_eq!(text(&value, "/startedAt"), "2026-07-19T07:00:00Z");
    assert_eq!(text(&value, "/updatedAt"), "2026-07-19T08:10:00Z");
}

#[test]
fn test_job_version_roundtrips_as_u64_millis() {
    // `hook::build` stamps epoch milliseconds — past u32 range.
    let job = job_fixture("claude-code:s1", json!({ "version": 1_766_400_000_000u64 }));

    assert_eq!(number(&wire(&job), "/version"), 1_766_400_000_000);

    let mut fixture = fixture();
    fixture.store.apply_snapshot(vec![job]);

    let stored = job_in(&fixture.store.jobs_json(), "claude-code:s1");
    assert_eq!(number(&stored, "/version"), 1_766_400_000_000);
}

// ── 2. Snapshot ordering and counting ───────────────────────────────────────

#[test]
fn test_snapshot_with_older_version_does_not_overwrite() {
    let mut fixture = fixture();
    fixture.store.apply_snapshot(vec![job_fixture(
        "a1",
        json!({ "name": "A", "version": 3 }),
    )]);

    fixture.store.apply_snapshot(vec![job_fixture(
        "a1",
        json!({
            "name": "B",
            "version": 2,
            "attention": { "level": "urgent", "reason": "input" }
        }),
    )]);

    let stored = job_in(&fixture.store.jobs_json(), "a1");
    assert_eq!(text(&stored, "/name"), "A");
    assert_eq!(number(&stored, "/version"), 3);
    assert_eq!(text(&stored, "/attention/level"), "none");
}

#[test]
fn test_last_prompt_survives_the_snapshots_that_follow_it() {
    // The prompt exists in exactly one hook run; every later event posts a
    // snapshot that has never heard of it.
    let mut fixture = fixture();
    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({
            "version": 1,
            "extensions": { "lastPrompt": "fix the sidebar", "lastPromptAt": T0 }
        }),
    )]);

    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({ "version": 2, "extensions": { "hookEvent": "PreToolUse" } }),
    )]);

    let stored = job_in(&fixture.store.jobs_json(), "claude-code:s1");
    assert_eq!(text(&stored, "/extensions/lastPrompt"), "fix the sidebar");
    assert_eq!(text(&stored, "/extensions/hookEvent"), "PreToolUse");
}

#[test]
fn test_this_machine_names_its_terminals_whatever_the_hook_saw() {
    let mut fixture = fixture();
    fixture.store = fixture
        .store
        .with_machine_name(Some("roydemacbook-air.local".into()));
    // The kernel name a hook read on a university network, then at home.
    for (version, seen) in [(1, "roydeair.kemi.uu.se"), (2, "roydemacbook-air.local")] {
        fixture.store.apply_snapshot(vec![job_fixture(
            "claude-code:s1",
            json!({ "version": version, "extensions": {
                "terminal": {"host": seen, "terminal": "/dev/ttys003"} } }),
        )]);
        let jobs = fixture.store.jobs_json();
        let stored = job_in(&jobs, "claude-code:s1");
        assert_eq!(
            text(&stored, "/extensions/terminal/host"),
            "roydemacbook-air.local"
        );
        assert_eq!(
            nervi_hub::projection::tab_indicators(&jobs)[0]["target"],
            json!({"host":"roydemacbook-air.local","terminal":"/dev/ttys003"})
        );
    }
}

#[test]
fn test_terminal_identity_stays_when_a_later_snapshot_omits_it() {
    let mut fixture = fixture();
    let terminal = json!({"host":"studio","terminal":"/dev/ttys003"});
    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({ "version": 1, "extensions": { "terminal": terminal, "pid": 7 } }),
    )]);
    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({ "version": 2, "extensions": { "pid": 7 } }),
    )]);

    let stored = job_in(&fixture.store.jobs_json(), "claude-code:s1");
    assert_eq!(stored.pointer("/extensions/terminal"), Some(&terminal));

    let moved = json!({"host":"studio","terminal":"/dev/ttys009"});
    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({ "version": 3, "extensions": { "terminal": moved } }),
    )]);
    let stored = job_in(&fixture.store.jobs_json(), "claude-code:s1");
    assert_eq!(stored.pointer("/extensions/terminal"), Some(&moved));
    assert!(stored.pointer("/extensions/pid").is_none());
}

#[test]
fn test_apply_snapshot_counts_every_job_including_ended() {
    let mut fixture = fixture();

    let applied = fixture.store.apply_snapshot(vec![
        job_fixture("a1", json!({})),
        job_fixture("a5", json!({ "lifecycle": "ended", "outcome": "failure" })),
    ]);

    // `./scripts/nervi.sh --verify-loop` asserts `"applied":5` for a batch whose 5th job is ended.
    assert_eq!(applied, 2);
    assert_eq!(array(&fixture.store.jobs_json()).len(), 1);
}

#[test]
fn test_ended_snapshot_leaves_the_store_and_keeps_anchors() {
    let mut fixture = fixture();
    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({
            "createdAt": "2026-07-18T23:00:00Z",
            "startedAt": "2026-07-18T23:30:00Z",
            "version": 1
        }),
    )]);

    fixture.clock.advance(Duration::from_secs(300));
    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({
            "lifecycle": "ended",
            "outcome": "success",
            // A late snapshot re-states the anchors; the stored ones win.
            "createdAt": "2026-07-19T00:00:00Z",
            "startedAt": "2026-07-19T00:00:00Z",
            "version": 2
        }),
    )]);

    assert!(!has_job(&fixture.store.jobs_json(), "claude-code:s1"));

    let departed = fixture.store.take_departed();
    assert_eq!(departed.len(), 1);
    let gone = wire(&departed[0]);
    assert_eq!(text(&gone, "/id"), "claude-code:s1");
    assert_eq!(text(&gone, "/lifecycle"), "ended");
    assert_eq!(text(&gone, "/createdAt"), "2026-07-18T23:00:00Z");
    assert_eq!(text(&gone, "/startedAt"), "2026-07-18T23:30:00Z");
    // Missing `endedAt` is filled from the injected clock, never wall time.
    assert_eq!(text(&gone, "/endedAt"), "2026-07-19T00:05:00Z");
}

#[test]
fn test_take_departed_drains_the_buffer() {
    let mut fixture = fixture();
    fixture
        .store
        .apply_snapshot(vec![job_fixture("a1", json!({}))]);
    fixture.store.apply_snapshot(vec![job_fixture(
        "a1",
        json!({ "lifecycle": "ended", "version": 2 }),
    )]);

    assert_eq!(fixture.store.take_departed().len(), 1);
    assert!(fixture.store.take_departed().is_empty());
}

#[test]
fn test_snapshot_fills_empty_job_alias_with_machine_alias() {
    let mut fixture = fixture();

    fixture.store.apply_snapshot(vec![
        job_fixture("a1", json!({ "alias": "" })),
        job_fixture("a2", json!({ "alias": "remote-box" })),
    ]);

    let jobs = fixture.store.jobs_json();
    assert_eq!(text(&job_in(&jobs, "a1"), "/alias"), MACHINE_ALIAS);
    assert_eq!(text(&job_in(&jobs, "a2"), "/alias"), "remote-box");
}

#[test]
fn test_hub_publishes_display_actions() {
    // Surfaces consume these actions without rewriting the task.
    let mut fixture = fixture();

    fixture.store.apply_snapshot(vec![job_fixture(
        "a1",
        json!({
            "actions": [],
            "location": { "openURL": "file:///tmp", "focusHint": "Demo · nervi" }
        }),
    )]);

    let stored = job_in(&fixture.store.jobs_json(), "a1");
    assert_eq!(text(&stored, "/actions/0/kind"), "open");
    assert_eq!(text(&stored, "/actions/1/kind"), "copy_summary");
}

// ── 3. Events: dedupe, ordering, create-on-miss ─────────────────────────────

#[test]
fn test_repeated_event_id_is_ignored() {
    let mut fixture = fixture();
    fixture
        .store
        .apply_snapshot(vec![job_fixture("a1", json!({}))]);

    let patch = json!({ "attention": { "level": "urgent", "reason": "input" } });
    assert!(fixture.store.apply_event(event_fixture(
        "ev1",
        "a1",
        "attention.changed",
        patch.clone()
    )));
    assert!(
        !fixture
            .store
            .apply_event(event_fixture("ev1", "a1", "attention.changed", patch))
    );
}

#[test]
fn test_event_with_older_version_is_rejected() {
    let mut fixture = fixture();
    fixture
        .store
        .apply_snapshot(vec![job_fixture("a1", json!({ "version": 5 }))]);

    let applied = fixture.store.apply_event(event_fixture(
        "ev2",
        "a1",
        "attention.changed",
        json!({
            "version": 3,
            "attention": { "level": "urgent", "reason": "input" }
        }),
    ));

    assert!(!applied);
    let stored = job_in(&fixture.store.jobs_json(), "a1");
    assert_eq!(text(&stored, "/attention/level"), "none");
    assert_eq!(number(&stored, "/version"), 5);
}

#[test]
fn test_event_creates_job_on_miss_when_name_present() {
    let mut fixture = fixture();

    let applied = fixture.store.apply_event(event_fixture(
        "ev1",
        "claude-code:s9",
        "current.changed",
        json!({
            "name": "nervi",
            "current": { "type": "thinking", "summary": "planning" }
        }),
    ));

    assert!(applied);
    let created = job_in(&fixture.store.jobs_json(), "claude-code:s9");
    assert_eq!(text(&created, "/name"), "nervi");
    assert_eq!(text(&created, "/kind"), "session");
    assert_eq!(text(&created, "/lifecycle"), "active");
    assert_eq!(text(&created, "/current/type"), "thinking");
    assert_eq!(text(&created, "/producer/id"), "t");
    // No `alias` on the event → the injected machine alias.
    assert_eq!(text(&created, "/alias"), MACHINE_ALIAS);
}

#[test]
fn test_event_for_unknown_job_without_name_is_ignored() {
    let mut fixture = fixture();

    let applied = fixture.store.apply_event(event_fixture(
        "ev1",
        "claude-code:s9",
        "current.changed",
        json!({ "current": { "type": "thinking" } }),
    ));

    assert!(!applied);
    assert!(array(&fixture.store.jobs_json()).is_empty());
}

// ── 4. Timeline ─────────────────────────────────────────────────────────────

#[test]
fn test_timeline_keeps_only_the_newest_forty_entries() {
    let mut fixture = fixture();
    fixture
        .store
        .apply_snapshot(vec![job_fixture("a1", json!({}))]);

    for step in 0..45 {
        let applied = fixture.store.apply_event(event_fixture(
            &format!("ev{step}"),
            "a1",
            "current.changed",
            json!({ "current": { "type": "thinking", "summary": format!("step-{step}") } }),
        ));
        assert!(applied, "event ev{step} must apply");
    }

    let timeline = timeline_of(&fixture.store.jobs_json(), "a1");
    assert_eq!(timeline.len(), 40);
    // Newest first; `current.changed` titles come from `current.summary`.
    assert_eq!(text(&timeline[0], "/title"), "step-44");
    assert_eq!(text(&timeline[39], "/title"), "step-5");
    assert_eq!(text(&timeline[0], "/kind"), "current.changed");
    assert_eq!(text(&timeline[0], "/jobId"), "a1");
}

// ── 5. Reaper ───────────────────────────────────────────────────────────────

#[test]
fn test_reaper_ends_job_when_pid_probe_reports_dead() {
    let mut fixture = fixture();
    fixture.probe.set(4242, PidState::Dead);
    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({ "extensions": { "pid": 4242 } }),
    )]);

    fixture.clock.advance(Duration::from_secs(10));
    fixture.store.reap();

    assert!(!has_job(&fixture.store.jobs_json(), "claude-code:s1"));
    let departed = fixture.store.take_departed();
    assert_eq!(departed.len(), 1);
    let gone = wire(&departed[0]);
    assert_eq!(text(&gone, "/lifecycle"), "ended");
    assert_eq!(text(&gone, "/outcome"), "cancelled");
    assert_eq!(text(&gone, "/extensions/endReason"), "process_gone");
    assert_eq!(text(&gone, "/endedAt"), "2026-07-19T00:00:10Z");
}

#[test]
fn test_reaper_treats_denied_probe_as_alive() {
    // EPERM: the process exists, we just cannot signal it.
    let mut fixture = fixture();
    fixture.probe.set(4242, PidState::Denied);
    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({ "extensions": { "pid": 4242 } }),
    )]);

    fixture.clock.advance(Duration::from_secs(10));
    fixture.store.reap();

    assert!(has_job(&fixture.store.jobs_json(), "claude-code:s1"));
    assert!(fixture.store.take_departed().is_empty());
}

#[test]
fn test_reaper_skips_jobs_younger_than_min_age() {
    // Min age 3s: a pid may not be published yet right after spawn.
    let mut fixture = fixture();
    fixture.probe.set(4242, PidState::Dead);
    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({ "extensions": { "pid": 4242 } }),
    )]);

    fixture.clock.advance(Duration::from_secs(2));
    fixture.store.reap();

    assert!(has_job(&fixture.store.jobs_json(), "claude-code:s1"));
}

#[test]
fn test_alias_does_not_change_local_authority() {
    let mut fixture = fixture();
    fixture.probe.set(4242, PidState::Dead);
    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({
            "alias": "remote-box",
            "extensions": { "pid": 4242 }
        }),
    )]);

    fixture.clock.advance(Duration::from_secs(10));
    fixture.store.reap();

    assert!(!has_job(&fixture.store.jobs_json(), "claude-code:s1"));
    assert_eq!(fixture.store.take_departed().len(), 1);
}

#[test]
fn test_reaper_ignores_pid_below_two() {
    // Every pid reads Dead here — pid 0/1 must still never be probed or reaped.
    let mut fixture = fixture_with_default_pid(PidState::Dead);
    fixture.store.apply_snapshot(vec![
        job_fixture("job-pid-one", json!({ "extensions": { "pid": 1 } })),
        job_fixture("job-pid-zero", json!({ "extensions": { "pid": 0 } })),
    ]);

    fixture.clock.advance(Duration::from_secs(10));
    fixture.store.reap();

    let jobs = fixture.store.jobs_json();
    assert!(has_job(&jobs, "job-pid-one"));
    assert!(has_job(&jobs, "job-pid-zero"));
    assert!(
        fixture.probe.asked().is_empty(),
        "pid <= 1 must not be probed"
    );
}

#[test]
fn test_reaper_ends_job_when_pid_start_no_longer_matches() {
    // kill(pid, 0) still says alive: the number was recycled onto a process
    // that started later than the one the job recorded.
    let mut fixture = fixture();
    fixture.probe.set(4242, PidState::Alive);
    fixture.probe.set_start(4242, Some("100"));
    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({ "extensions": { "pid": 4242 } }),
    )]);
    let stored = job_in(&fixture.store.jobs_json(), "claude-code:s1");
    assert_eq!(text(&stored, "/extensions/pidStart"), "100");

    fixture.probe.set_start(4242, Some("200"));
    fixture.clock.advance(Duration::from_secs(10));
    fixture.store.reap();

    assert!(!has_job(&fixture.store.jobs_json(), "claude-code:s1"));
    let departed = fixture.store.take_departed();
    assert_eq!(departed.len(), 1);
    let gone = wire(&departed[0]);
    assert_eq!(text(&gone, "/extensions/endReason"), "process_gone");
    assert_eq!(text(&gone, "/outcome"), "cancelled");
}

#[test]
fn test_reaper_retargets_pid_start_when_the_producer_reports_again() {
    // The producer checked in from the process that now owns the pid. That
    // row is live; the token moves with the report.
    let mut fixture = fixture();
    fixture.probe.set_start(4242, Some("100"));
    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({ "version": 1, "extensions": { "pid": 4242 } }),
    )]);
    fixture.probe.set_start(4242, Some("200"));
    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({ "version": 2, "extensions": { "pid": 4242 } }),
    )]);

    let stored = job_in(&fixture.store.jobs_json(), "claude-code:s1");
    assert_eq!(text(&stored, "/extensions/pidStart"), "200");

    fixture.clock.advance(Duration::from_secs(10));
    fixture.store.reap();

    assert!(has_job(&fixture.store.jobs_json(), "claude-code:s1"));
}

#[test]
fn test_reaper_keeps_job_when_start_time_is_missing() {
    // A token we never recorded, or can no longer read, is not proof of death.
    let mut fixture = fixture();
    fixture.probe.set(4242, PidState::Alive);
    fixture.probe.set_start(4242, Some("100"));
    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({ "extensions": { "pid": 4242 } }),
    )]);
    fixture.probe.set_start(4242, None);

    fixture.clock.advance(Duration::from_secs(10));
    fixture.store.reap();

    assert!(has_job(&fixture.store.jobs_json(), "claude-code:s1"));
    let stored = job_in(&fixture.store.jobs_json(), "claude-code:s1");
    assert_eq!(text(&stored, "/extensions/pidStart"), "100");
}

#[test]
fn test_reaper_does_not_reap_a_job_with_no_pid() {
    // Silence is not an exit. There is no process to ask about.
    let mut fixture = fixture_with_default_pid(PidState::Dead);
    fixture
        .store
        .apply_snapshot(vec![job_fixture("claude-code:s1", json!({}))]);

    fixture.clock.advance(Duration::from_secs(10));
    fixture.store.reap();

    assert!(has_job(&fixture.store.jobs_json(), "claude-code:s1"));
    assert!(fixture.probe.asked().is_empty());
}

#[test]
fn test_reaper_forgets_pid_start_when_the_snapshot_drops_pid() {
    let mut fixture = fixture_with_default_pid(PidState::Dead);
    fixture.probe.set_start(4242, Some("100"));
    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({ "version": 1, "extensions": { "pid": 4242 } }),
    )]);
    fixture.store.apply_snapshot(vec![job_fixture(
        "claude-code:s1",
        json!({ "version": 2, "extensions": {} }),
    )]);

    let stored = job_in(&fixture.store.jobs_json(), "claude-code:s1");
    assert!(stored.pointer("/extensions/pid").is_none());
    assert!(stored.pointer("/extensions/pidStart").is_none());

    fixture.clock.advance(Duration::from_secs(10));
    fixture.store.reap();

    assert!(has_job(&fixture.store.jobs_json(), "claude-code:s1"));
}

// ── 6. Clear ────────────────────────────────────────────────────────────────

#[test]
fn test_clear_empties_jobs_without_emitting_departed() {
    let mut fixture = fixture();
    fixture
        .store
        .apply_snapshot(vec![job_fixture("a1", json!({}))]);

    fixture.store.clear();

    assert!(array(&fixture.store.jobs_json()).is_empty());
    // `clear` is an admin wipe, not a lifecycle transition.
    assert!(fixture.store.take_departed().is_empty());
}

#[test]
fn test_past_the_cap_the_stalest_open_job_leaves() {
    use nervi_hub::state::MAX_LOCAL_JOBS;
    let mut fixture = fixture();
    // `stale` was updated before every other row.
    fixture.store.apply_snapshot(vec![job_fixture(
        "stale",
        json!({ "updatedAt": "2026-07-18T00:00:00Z" }),
    )]);
    let others: Vec<Job> = (0..MAX_LOCAL_JOBS)
        .map(|index| job_fixture(&format!("job-{index}"), json!({})))
        .collect();
    fixture.store.apply_snapshot(others);

    let jobs = fixture.store.jobs_json();
    let rows = jobs.as_array().expect("jobs are an array");
    assert_eq!(rows.len(), MAX_LOCAL_JOBS);
    assert!(rows.iter().all(|job| job["id"] != "stale"));
    let departed = fixture.store.take_departed();
    assert_eq!(departed.len(), 1);
    assert_eq!(departed[0].id, "stale");
}

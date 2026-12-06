//! Shared, hard-coded frame fixtures for every surface's test suite.
//!
//! Behind the `testkit` feature so it never ships in a surface binary. It lives
//! in `src/` rather than each crate's `tests/` because two surfaces need the
//! same frames, and a fixture duplicated per crate is a fixture that drifts.
//!
//! Everything here is a literal or a compile-time include. No clock (a caller
//! that wants real ages passes its own `now`), no socket, no filesystem read at
//! run time, no live hub.

#![allow(dead_code)]

use serde_json::{Value, json};
use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};

use crate::frame::{Frame, JobView};

/// One hub frame carrying exactly one job per derived status, plus a departed
/// row.
///
/// Shaped like what `GET /v1/stream` actually publishes
/// (`crates/nervi-hub/src/sse/frame.rs` → `{"jobs":[…],"departed":[…]}`, each
/// job carrying the hub-only `timeline` key from
/// `crates/nervi-hub/src/state/store.rs:457`), so the surface is proved to
/// tolerate fields it does not model.
///
/// The expected class of each row, and the rule of the hub's status
/// derivation (`display` in `crates/nervi-hub/src/projection.rs`) that
/// decides it:
///
/// | id | facets | class | rule |
/// |----|--------|-------|------|
/// | `claude-code:problem` | `outcome=failure` | problem | a failure outranks every other facet |
/// | `claude-code:attention` | `attention{required,input}` | attention | an ask reason at informational or above |
/// | `claude-code:waiting` | `attention{suggested,resource}` | waiting | a wait reason at informational or above |
/// | `claude-code:running` | `current.type=thinking`, poisoned summary | running | busy activity on an open job |
/// | `claude-code:success` | `active` + `outcome=partial` + `monitor` | monitor | an open job with a partial outcome |
/// | `claude-code:inactive` | `current.type=starting` | inactive | an idle, starting or booting activity |
/// | `claude-code:departed` | `ended` + `outcome=failure` | (never counted) | — |
///
/// `claude-code:running` carries `current.summary = "build failed!!"` and a
/// matching `current.name`: free text that would flip a naive classifier to
/// `problem`. Structured facets say the job is healthy, so it stays `running`
/// (CLAUDE.md invariant 3).
pub const SIX_STATE_FRAME: &str = r#"{
  "jobs": [
    {
      "id": "claude-code:problem",
      "kind": "session",
      "name": "nervi",
      "alias": "local",
      "lifecycle": "active",
      "current": { "type": "tool", "name": "Bash", "summary": "Running tests" },
      "attention": { "level": "none" },
      "health": "ok",
      "outcome": "failure",
      "progress": { "kind": "none" },
      "producer": { "id": "claude-code", "name": "Claude Code", "kind": "agent" },
      "capabilities": [],
      "actions": [],
      "createdAt": "2026-07-19T07:00:00Z",
      "startedAt": "2026-07-19T07:00:00Z",
      "updatedAt": "2026-07-19T08:10:00Z",
      "version": 7,
      "extensions": { "pid": 4242 },
      "timeline": [
        { "kind": "attention.changed", "title": "Tool failed", "timestamp": "2026-07-19T08:09:00Z" }
      ]
    },
    {
      "id": "claude-code:attention",
      "kind": "session",
      "name": "index-page",
      "alias": "local",
      "lifecycle": "active",
      "current": { "type": "idle" },
      "attention": { "level": "required", "reason": "input", "title": "Your turn" },
      "health": "ok",
      "producer": { "id": "claude-code", "name": "Claude Code" },
      "createdAt": "2026-07-19T07:30:00Z",
      "updatedAt": "2026-07-19T08:11:00Z",
      "version": 4,
      "timeline": []
    },
    {
      "id": "claude-code:waiting",
      "kind": "build",
      "name": "cargo build Nervi",
      "alias": "local",
      "lifecycle": "active",
      "attention": { "level": "suggested", "reason": "resource" },
      "health": "ok",
      "producer": { "id": "cargo" },
      "createdAt": "2026-07-19T08:00:00Z",
      "updatedAt": "2026-07-19T08:12:00Z",
      "version": 2,
      "timeline": []
    },
    {
      "id": "claude-code:running",
      "kind": "session",
      "name": "hub",
      "alias": "local",
      "lifecycle": "active",
      "current": {
        "type": "thinking",
        "name": "build failed!!",
        "summary": "build failed!!",
        "detail": "error: cannot continue"
      },
      "attention": { "level": "none", "title": "build failed!!" },
      "health": "ok",
      "producer": { "id": "claude-code", "name": "Claude Code" },
      "createdAt": "2026-07-19T08:01:00Z",
      "updatedAt": "2026-07-19T08:13:00Z",
      "version": 9,
      "timeline": [],
      "futureField": { "invented": ["by", "a", "later", "hub"] }
    },
    {
      "id": "claude-code:success",
      "kind": "session",
      "name": "docs",
      "alias": "local",
      "lifecycle": "active",
      "current": { "type": "monitor", "summary": "Waiting for stream feedback" },
      "attention": { "level": "none" },
      "health": "ok",
      "outcome": "partial",
      "producer": { "id": "claude-code", "name": "Claude Code" },
      "createdAt": "2026-07-19T07:45:00Z",
      "updatedAt": "2026-07-19T08:14:00Z",
      "version": 3,
      "timeline": []
    },
    {
      "id": "claude-code:inactive",
      "kind": "session",
      "name": "scratch",
      "alias": "local",
      "lifecycle": "active",
      "current": { "type": "starting", "summary": "Ready" },
      "attention": { "level": "none" },
      "health": "ok",
      "producer": { "id": "claude-code", "name": "Claude Code" },
      "createdAt": "2026-07-19T08:14:30Z",
      "updatedAt": "2026-07-19T08:14:30Z",
      "version": 1,
      "timeline": []
    }
  ],
  "departed": [
    {
      "id": "claude-code:departed",
      "kind": "session",
      "name": "gone",
      "alias": "local",
      "lifecycle": "ended",
      "outcome": "failure",
      "attention": { "level": "urgent", "reason": "failure" },
      "health": "unresponsive",
      "producer": { "id": "claude-code", "name": "Claude Code" },
      "createdAt": "2026-07-19T06:00:00Z",
      "endedAt": "2026-07-19T08:09:00Z",
      "updatedAt": "2026-07-19T08:09:00Z",
      "version": 12,
      "timeline": []
    }
  ]
}"#;

/// The machine the sample jobs call this one. It names nobody's Mac.
pub const SAMPLE_MACHINE: &str = "studio";

/// The sample job that needs you: the one a picture opens or selects.
pub const SAMPLE_ASK: &str = "claude-code:ask";

/// The jobs every surface's snapshot draws, aged from `now` so a picture
/// reads real ages, in the hub's order; [`frame`] projects them.
///
/// The macOS app's Try Demo rows on [`SAMPLE_MACHINE`], a Codex session on
/// `build` and a finished run on `lab`: sample machines, sample projects.
pub fn sample_jobs(now: OffsetDateTime) -> Value {
    let ago = |seconds: i64| {
        (now - Duration::seconds(seconds))
            .replace_nanosecond(0)
            .expect("whole seconds")
            .format(&Rfc3339)
            .expect("a wire time")
    };
    let this = SAMPLE_MACHINE;
    let claude = json!({"id": "claude-code", "name": "Claude Code", "kind": "agent"});
    let open = json!({"id": "open", "kind": "open", "title": "Open"});
    let copy = json!({"id": "copy", "kind": "copy_summary", "title": "Copy"});
    json!([
        {
            "id": "process:long-job", "kind": "process", "name": "long-job",
            "alias": this, "machineId": this, "lifecycle": "active",
            "current": {"type": "computing", "summary": "No heartbeat", "startedAt": ago(900)},
            "attention": {"level": "suggested", "reason": "stale",
                          "title": "Possibly stuck", "summary": "No update for 15m"},
            "health": "unresponsive",
            "producer": {"id": "process", "name": "Process", "kind": "process"},
            "actions": [copy],
            "createdAt": ago(900), "startedAt": ago(900), "updatedAt": ago(900),
        },
        {
            "id": SAMPLE_ASK, "kind": "session", "name": "nervi",
            "alias": this, "machineId": this, "lifecycle": "active",
            "current": {"type": "idle", "summary": "Your turn — continue in the agent UI",
                        "startedAt": ago(60)},
            "attention": {"level": "suggested", "reason": "input",
                          "title": "Your turn in agent",
                          "summary": "Return to the agent to continue"},
            "health": "ok", "producer": claude,
            "context": {"project": "nervi-site"},
            "extensions": {"lastPrompt": "Tighten the panel's empty state copy and check it in both appearances."},
            "location": {"openURL": "file:///tmp", "focusHint": "nervi · Terminal · /tmp"},
            "actions": [open, copy],
            "timeline": [
                {"kind": "attention.changed", "title": "Your turn in agent", "timestamp": ago(60)},
                {"kind": "tool", "title": "Edited empty.rs", "timestamp": ago(140)},
                {"kind": "prompt", "title": "Prompt submitted", "timestamp": ago(300)},
            ],
            "createdAt": ago(300), "startedAt": ago(300), "updatedAt": ago(60),
        },
        {
            "id": "cargo:build", "kind": "build", "name": "cargo build Nervi",
            "alias": this, "machineId": this, "lifecycle": "active",
            "current": {"type": "building", "summary": "Compiling 42 files", "startedAt": ago(90)},
            "progress": {"kind": "indeterminate", "label": "Building"},
            "health": "ok",
            "producer": {"id": "cargo", "name": "Cargo", "kind": "build"},
            "actions": [copy],
            "createdAt": ago(600), "startedAt": ago(600), "updatedAt": ago(90),
        },
        {
            "id": "claude-code:ribbon", "kind": "session", "name": "nervi",
            "alias": this, "machineId": this, "lifecycle": "active",
            "current": {"type": "editing", "name": "Implement ribbon",
                        "summary": "Drawing menu-bar ribbon", "startedAt": ago(120)},
            "health": "ok", "producer": claude,
            "location": {"openURL": "file:///tmp", "focusHint": "nervi · session · /tmp"},
            "actions": [open, copy],
            "createdAt": ago(3600), "startedAt": ago(3600), "updatedAt": ago(120),
        },
        {
            "id": "codex:hub", "kind": "session", "name": "hub",
            "alias": "build", "machineId": "build", "lifecycle": "active",
            "current": {"type": "tool", "name": "Bash", "summary": "Running cargo test",
                        "startedAt": ago(40)},
            "health": "ok",
            "producer": {"id": "codex", "name": "Codex", "kind": "agent"},
            "actions": [copy],
            "createdAt": ago(1500), "startedAt": ago(1500), "updatedAt": ago(40),
        },
        {
            "id": "process:train", "kind": "process", "name": "train.py",
            "alias": "lab", "machineId": "lab", "lifecycle": "ended", "outcome": "success",
            "current": {"type": "computing", "summary": "Epoch 40/40"},
            "health": "ok",
            "producer": {"id": "process", "name": "Process", "kind": "process"},
            "actions": [copy],
            "createdAt": ago(7200), "startedAt": ago(7200), "endedAt": ago(240),
            "updatedAt": ago(240),
        },
    ])
}

/// Decode a frame, failing the test with the raw text on any error.
pub fn frame(raw: &str) -> Frame {
    Frame::decode(&frame_json(raw).to_string()).expect("projected hub fixture")
}

/// `raw`'s jobs as the hub publishes them: a protocol-v2 frame with each row
/// and the summary projected by the hub's own code.
pub fn frame_json(raw: &str) -> Value {
    let mut value: Value = serde_json::from_str(raw).expect("fixture JSON");
    value["protocolVersion"] = serde_json::json!(2);
    value["hubInstanceId"] = serde_json::json!("fixture");
    value["revision"] = serde_json::json!(1);
    for key in ["jobs", "departed"] {
        if value[key].is_null() {
            value[key] = serde_json::json!([]);
        }
        if let Some(rows) = value[key].as_array_mut() {
            for row in rows {
                *row = nervi_hub::projection::project_json(row.clone());
            }
        }
    }
    value["summary"] = nervi_hub::projection::summarize(&value["jobs"]);
    value
}

/// Build one `JobView` from a JSON literal.
pub fn job(value: Value) -> JobView {
    serde_json::from_value(nervi_hub::projection::project_json(value.clone()))
        .unwrap_or_else(|err| panic!("job must decode ({err}): {value}"))
}

pub fn jobs(value: Value) -> Vec<JobView> {
    value
        .as_array()
        .expect("fixture job array")
        .iter()
        .cloned()
        .map(job)
        .collect()
}

pub fn summary(jobs: &[JobView]) -> crate::frame::HubSummary {
    let values=serde_json::json!(jobs.iter().map(|j|serde_json::json!({"id":j.id,"display":{"status":j.extensions.hub.status,"ask":j.extensions.hub.ask,"statusRank":j.extensions.hub.status_rank},"attention":{"level":j.attention.level.wire()}})).collect::<Vec<_>>());
    serde_json::from_value(nervi_hub::projection::summarize(&values)).unwrap()
}

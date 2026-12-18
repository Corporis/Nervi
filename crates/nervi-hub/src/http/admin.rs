//! Reading the hub and resetting it: health, the job list, refresh, demo, clear.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};

use super::HubState;

/// Pinned by the contract, not by the crate version: producers and
/// `./scripts/nervi.sh --verify-loop` match this exact literal.
const SERVICE_VERSION: &str = "0.1.0";

/// This build's release, which `nervi-hub ensure` compares to decide whether
/// a running hub is older and should make way.
pub const RELEASE: &str = env!("CARGO_PKG_VERSION");

/// Stop this hub, the way SIGTERM does. `nervi-hub ensure` asks an older hub
/// to make way for its own release; jobs live in RAM and go with it.
pub(super) async fn shutdown(State(state): State<HubState>) -> (StatusCode, Json<Value>) {
    tracing::info!("asked to stop");
    state.stop.send_replace(true);
    (StatusCode::ACCEPTED, Json(json!({ "ok": true })))
}

pub(super) async fn health(State(state): State<HubState>) -> (StatusCode, Json<Value>) {
    let roster = state.roster();
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "service": "nervi",
            "protocolVersion": 2,
            "version": SERVICE_VERSION,
            "release": RELEASE,
            "watchers": roster.watchers(),
            "notifying": roster.executors(),
            "activity": roster.activity_json(std::time::Instant::now()),
        })),
    )
}

/// Every stored job as a **bare array** — never an object wrapper — each with
/// the timeline the hub maintains for it.
pub(super) async fn jobs(State(state): State<HubState>) -> (StatusCode, Json<Value>) {
    let jobs = state.store().jobs_json();
    (StatusCode::OK, Json(jobs))
}

/// Surface Refresh: run the maintenance tick now, always republish a frame,
/// and answer the same bare job array as `GET /v1/jobs`.
///
/// The panel's refresh is this write, not a local re-read. Reaping dead local
/// PIDs is hub work; a GET would just echo
/// whatever was already in RAM.
pub(super) async fn refresh(State(state): State<HubState>) -> (StatusCode, Json<Value>) {
    let changed = state.store().reap();
    state.changed();
    tracing::info!(changed, "refresh");
    (StatusCode::OK, Json(state.store().jobs_json()))
}

/// Seed the four demo rows. The body is ignored:
/// this route is a button, not a report.
pub(super) async fn demo(State(state): State<HubState>) -> (StatusCode, Json<Value>) {
    state.store().load_demo();
    state.changed();
    tracing::info!("demo loaded");
    (StatusCode::OK, Json(json!({ "ok": true, "demo": true })))
}

/// Drop every job, timeline and seen event id.
pub(super) async fn clear(State(state): State<HubState>) -> (StatusCode, Json<Value>) {
    state.store().clear();
    state.changed();
    tracing::info!("cleared");
    (StatusCode::OK, Json(json!({ "ok": true })))
}

pub(super) async fn frame(State(state): State<HubState>) -> Json<Value> {
    let raw = crate::sse::Frame::connect(&state.store()).render();
    Json(serde_json::from_str(&raw).expect("hub frame is valid JSON"))
}

pub(super) async fn machines(State(state): State<HubState>) -> Json<Value> {
    Json(state.machines.list())
}
pub(super) async fn configure_machine(
    State(state): State<HubState>,
    Json(config): Json<crate::federation::MachineConfig>,
) -> (StatusCode, Json<Value>) {
    match state.machines.configure(config) {
        Ok(()) => (StatusCode::OK, Json(state.machines.list())),
        Err(error) => (StatusCode::BAD_REQUEST, Json(json!({"error":error}))),
    }
}
pub(super) async fn connect_machine(
    State(state): State<HubState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> (StatusCode, Json<Value>) {
    match state.machines.connect(&id) {
        Ok(()) => (StatusCode::ACCEPTED, Json(json!({"ok":true}))),
        Err(error) => (StatusCode::BAD_REQUEST, Json(json!({"error":error}))),
    }
}
pub(super) async fn disconnect_machine(
    State(state): State<HubState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Json<Value> {
    state.machines.disconnect(&id);
    Json(json!({"ok":true}))
}

pub(super) async fn configure_client(
    State(state): State<HubState>,
    axum::extract::Path(id): axum::extract::Path<String>,
    Json(preferences): Json<crate::lifecycle::roster::ClientPreferences>,
) -> Json<Value> {
    state.roster().configure_client(id, preferences);
    Json(json!({"ok":true}))
}
/// The desktop surface's report of the person at this machine: two OS
/// facts. Who hears a notification because of it is the hub's to decide.
pub(super) async fn report_activity(
    State(state): State<HubState>,
    Json(report): Json<crate::lifecycle::ActivityReport>,
) -> Json<Value> {
    state
        .roster()
        .report_activity(report, std::time::Instant::now());
    Json(json!({"ok":true}))
}
pub(super) async fn notification_result(Json(result): Json<Value>) -> Json<Value> {
    tracing::info!(notification_id = ?result["id"], delivered = ?result["delivered"], "notification execution result");
    Json(json!({"ok":true}))
}

pub(super) async fn discover_machines(State(state): State<HubState>) -> (StatusCode, Json<Value>) {
    match state.machines.discover() {
        Ok(()) => (StatusCode::OK, Json(state.machines.list())),
        Err(error) => (StatusCode::BAD_REQUEST, Json(json!({"error":error}))),
    }
}

/// How long an asker waits for an opener. Under a sandboxed asker's own
/// five-second limit on a write.
const OPEN_WAIT: std::time::Duration = std::time::Duration::from_secs(4);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OpenJob {
    job_id: String,
}

/// Open a job for a surface that cannot reach it: `200` once a surface that
/// opens for others (`opens=true`) got there, `503` when none is attached,
/// `409` when none could.
pub(super) async fn open_job(
    State(state): State<HubState>,
    Json(request): Json<OpenJob>,
) -> (StatusCode, Json<Value>) {
    let known = state.store().jobs_json().as_array().is_some_and(|rows| {
        rows.iter()
            .any(|job| job["id"].as_str() == Some(request.job_id.as_str()))
    });
    if !known {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({"error":"job not found"})),
        );
    }
    let Some((id, answer)) = state.roster().ask_open(&request.job_id) else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"error":"no surface opens jobs"})),
        );
    };
    let opened = matches!(tokio::time::timeout(OPEN_WAIT, answer).await, Ok(Ok(true)));
    state.roster().forget_open(id);
    if opened {
        (StatusCode::OK, Json(json!({"opened":true})))
    } else {
        (
            StatusCode::CONFLICT,
            Json(json!({"error":"no surface could open it"})),
        )
    }
}

#[derive(Deserialize)]
pub(super) struct OpenResult {
    id: u64,
    opened: bool,
}

/// An opener's word on a request it was handed.
pub(super) async fn open_result(
    State(state): State<HubState>,
    Json(result): Json<OpenResult>,
) -> Json<Value> {
    state.roster().answer_open(result.id, result.opened);
    Json(json!({"ok":true}))
}

#[derive(Deserialize)]
pub(super) struct RemoteFocus {
    host: String,
    pid: u32,
}
pub(super) async fn remote_focus(
    State(state): State<HubState>,
    Json(request): Json<RemoteFocus>,
) -> (StatusCode, Json<Value>) {
    let jobs = state.store().jobs_json();
    let authorized = jobs.as_array().is_some_and(|rows| {
        rows.iter().any(|job| {
            job["extensions"]["sshHost"].as_str() == Some(&request.host)
                && job["extensions"]["pid"].as_u64() == Some(u64::from(request.pid))
        })
    });
    if !authorized {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error":"remote job not found"})),
        );
    }
    let result = tokio::task::spawn_blocking(move || {
        crate::remote_focus::select_job(&request.host, request.pid)
    })
    .await;
    (
        StatusCode::OK,
        Json(json!({"result":format!("{result:?}")})),
    )
}

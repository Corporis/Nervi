//! HTTP contract tests.
//!
//! The HTTP surface `nervi_hub::http` exposes, pinned route by route.
//!
//! ─────────────────────────────────────────────────────────────────────────
//! API CONTRACT
//! ─────────────────────────────────────────────────────────────────────────
//!
//! ```text
//! nervi_hub::http
//!   #[derive(Clone)]
//!   pub struct HubState;                       // Arc<Mutex<JobStore>> inside
//!   impl HubState {
//!       pub fn new(store: JobStore) -> Self;   // the store carries clock,
//!                                              // machine alias and PidProbe
//!   }
//!
//!   pub fn router(state: HubState) -> axum::Router;   // Router<()>: ready for
//!                                                     // `axum::serve` and for
//!                                                     // `ServiceExt::oneshot`
//! ```
//!
//! * `GET /v1/stream` (SSE) is **not** in this file — see `sse_stream.rs`.
//! * The loopback guard reads the peer from `ConnectInfo<SocketAddr>`, so the
//!   binary must serve with
//!   `router.into_make_service_with_connect_info::<SocketAddr>()`. These tests
//!   inject the extension directly and never bind a port, so they cannot
//!   collide with a running Nervi on 17890.
//! * Handlers return `(StatusCode, Json<_>)`: no input may panic, and nothing
//!   may answer 5xx.
//!
//! Response bodies are asserted against the contract's literals **as parsed
//! JSON**, not as bytes: `serde_json` sorts object keys, and key order was
//! never part of the contract.
//!
//! ─────────────────────────────────────────────────────────────────────────
//! INGEST RULES THIS FILE PINS
//! ─────────────────────────────────────────────────────────────────────────
//!
//! 1. **One envelope.** `/v1/snapshot` and `/v1/events` take
//!    `{alias, machineKind?, jobs?, events?}` and refuse unknown keys, so a
//!    bare job, event or array is a 400 rather than a silent no-op.
//! 2. **Alias first.** The alias guard runs before the payload is applied: the
//!    envelope alias, else the first job's, else 400 `alias required` — an
//!    empty `{}` body included.
//! 3. **The envelope alias names every row.** Jobs and events whose own alias
//!    is empty take the envelope's; the machine alias is the store's last
//!    resort for anything still empty.
//!
//! Determinism: fake clock, fake `PidProbe`, injected machine alias, hard-coded
//! goldens. No wall clock, no socket, no filesystem, no third-party oracle.

use std::net::{Ipv6Addr, SocketAddr};
use std::sync::Arc;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use time::macros::datetime;
use tower::ServiceExt;

use nervi_hub::clock::FakeClock;
use nervi_hub::http::{HubState, router};
use nervi_hub::state::{JobStore, PidProbe, PidState};

// ── Fixtures ────────────────────────────────────────────────────────────────

/// Wire instant every fixture is anchored to (same value `./scripts/nervi.sh --verify-loop` uses).
const T0: &str = "2026-07-19T00:00:00Z";

/// The alias injected into `JobStore::new` — "this machine" for the hub.
const MACHINE_ALIAS: &str = "test-mac";

/// A hub whose store reads a frozen clock and calls every pid alive.
fn hub() -> Router {
    let clock = Arc::new(FakeClock::new(datetime!(2026-07-19 00:00:00 UTC)));
    let store = JobStore::new(clock, MACHINE_ALIAS.to_string(), Arc::new(EveryPidAlive));
    router(HubState::new(store))
}

/// Liveness oracle that never reaps: these tests are about HTTP, not the reaper.
struct EveryPidAlive;

impl PidProbe for EveryPidAlive {
    fn state(&self, _pid: i32) -> PidState {
        PidState::Alive
    }
}

/// Full wire job with `overrides` applied on top, so each test states only the
/// fields it is about.
fn job(id: &str, overrides: Value) -> Value {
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
    merged(base, overrides)
}

fn event(id: &str, job_id: &str, kind: &str, overrides: Value) -> Value {
    let base = json!({
        "id": id,
        "jobId": job_id,
        "kind": kind,
        "timestamp": T0,
        "producerId": "t"
    });
    merged(base, overrides)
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

// ── Driving the router ──────────────────────────────────────────────────────

/// Peer address a producer on this machine connects from.
fn loopback() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], 54_321))
}

fn request(method: &str, uri: &str, body: Body, peer: SocketAddr) -> Request<Body> {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(body)
        .expect("test request must build");
    // What `into_make_service_with_connect_info::<SocketAddr>()` installs in
    // production; injected here so no socket is ever bound.
    request.extensions_mut().insert(ConnectInfo(peer));
    request
}

fn get(uri: &str) -> Request<Body> {
    request("GET", uri, Body::empty(), loopback())
}

fn post(uri: &str, body: &str) -> Request<Body> {
    request("POST", uri, Body::from(body.to_string()), loopback())
}

/// One request, one response, fully read.
async fn call(router: &Router, request: Request<Body>) -> Reply {
    let response = router
        .clone()
        .oneshot(request)
        .await
        .expect("router must answer every request");
    let status = response.status();
    let headers = response.headers().clone();
    let body = response
        .into_body()
        .collect()
        .await
        .expect("response body must be readable")
        .to_bytes();
    Reply {
        status,
        headers,
        body,
    }
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    body: Bytes,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_else(|err| {
            panic!(
                "response body is not JSON ({err}): {}",
                String::from_utf8_lossy(&self.body)
            )
        })
    }
}

// ── Assertion helpers ───────────────────────────────────────────────────────

/// `GET /v1/jobs`, parsed.
async fn jobs_of(router: &Router) -> Value {
    call(router, get("/v1/jobs")).await.json()
}

fn array(value: &Value) -> &Vec<Value> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("expected a bare JSON array, got {value}"))
}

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

fn job_in(jobs: &Value, id: &str) -> Value {
    array(jobs)
        .iter()
        .find(|job| job.get("id").and_then(Value::as_str) == Some(id))
        .cloned()
        .unwrap_or_else(|| panic!("job `{id}` missing from {jobs}"))
}

// ════════════════════════════════════════════════════════════════════════════
// 1. Route table parity
// ════════════════════════════════════════════════════════════════════════════

#[tokio::test]
async fn test_health_returns_the_service_literal() {
    let reply = call(&hub(), get("/v1/health")).await;

    assert_eq!(reply.status, StatusCode::OK);
    // Literal, including the pinned version string.
    assert_eq!(
        reply.json(),
        json!({
            "ok": true,
            "service": "nervi",
            "protocolVersion": 2,
            "version": "0.1.0",
            "release": nervi_hub::http::RELEASE,
            "watchers": 0,
            "notifying": [],
            "activity": null
        })
    );
}

#[tokio::test]
async fn test_an_activity_report_is_kept_and_shown_on_health() {
    let hub = hub();
    let body = json!({ "locked": true, "idleSeconds": 42.0 }).to_string();
    let reply = call(
        &hub,
        request("PUT", "/v1/activity", Body::from(body), loopback()),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK);

    let health = call(&hub, get("/v1/health")).await.json();
    assert_eq!(health["activity"]["locked"], true);
    assert_eq!(health["activity"]["idleSeconds"], 42.0);
}

#[tokio::test]
async fn test_an_activity_report_missing_a_fact_is_refused() {
    let body = json!({ "locked": true }).to_string();
    let reply = call(
        &hub(),
        request("PUT", "/v1/activity", Body::from(body), loopback()),
    )
    .await;
    assert!(reply.status.is_client_error(), "{}", reply.status);
}

#[tokio::test]
async fn test_snapshot_makes_the_job_readable_on_get_jobs() {
    let hub = hub();
    let body = json!({
        "alias": MACHINE_ALIAS,
        "jobs": [job("a2", json!({ "kind": "custom.foo", "name": "A2", "version": 7 }))]
    })
    .to_string();

    call(&hub, post("/v1/snapshot", &body)).await;

    let stored = job_in(&jobs_of(&hub).await, "a2");
    assert_eq!(text(&stored, "/kind"), "custom.foo");
    assert_eq!(text(&stored, "/name"), "A2");
    assert_eq!(at(&stored, "/version"), &json!(7));
}

#[tokio::test]
async fn test_demo_loads_four_jobs() {
    // The demo seeds exactly four open jobs, all from producer
    // `demo`, all on this machine. Ended rows are deliberately not demo'd.
    let hub = hub();

    call(&hub, post("/v1/demo", "")).await;

    let jobs = jobs_of(&hub).await;
    assert_eq!(array(&jobs).len(), 4);
    for demo in array(&jobs) {
        assert_eq!(text(demo, "/producer/id"), "demo");
        assert_eq!(text(demo, "/alias"), MACHINE_ALIAS);
    }
}

#[tokio::test]
async fn test_clear_empties_the_job_list() {
    let hub = hub();
    call(&hub, post("/v1/demo", "")).await;

    call(&hub, post("/v1/clear", "")).await;

    assert_eq!(jobs_of(&hub).await, json!([]));
}

#[tokio::test]
async fn test_refresh_returns_the_job_list() {
    let hub = hub();
    call(&hub, post("/v1/demo", "")).await;

    let reply = call(&hub, post("/v1/refresh", "")).await;

    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(array(&reply.json()).len(), 4);
    assert_eq!(jobs_of(&hub).await, reply.json());
}

#[tokio::test]
async fn test_actions_invoke_is_not_served() {
    // Deliberately dropped: invoking an action is an
    // NSWorkspace side effect and belongs to a surface. The body is whatever
    // the generic fallback says; only the status is contract.
    let body = json!({ "jobId": "a1", "actionId": "open" }).to_string();

    let reply = call(&hub(), post("/v1/actions/invoke", &body)).await;

    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_unknown_path_returns_the_not_found_literal() {
    let reply = call(&hub(), get("/v1/nope")).await;

    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    assert_eq!(reply.json(), json!({ "error": "not found" }));
}

#[tokio::test]
async fn test_no_response_lets_a_web_page_read_it() {
    // No CORS header on any reply: a browser keeps every answer from a page.
    let hub = hub();
    let replies = [
        call(&hub, get("/v1/health")).await,
        call(&hub, post("/v1/snapshot", "{}")).await,
        call(&hub, get("/v1/nope")).await,
    ];
    for reply in &replies {
        assert!(
            reply.headers.get("access-control-allow-origin").is_none(),
            "status {} carries a CORS header",
            reply.status
        );
    }
}

fn with_header(mut request: Request<Body>, name: &'static str, value: &str) -> Request<Body> {
    request
        .headers_mut()
        .insert(name, value.parse().expect("test header must parse"));
    request
}

#[tokio::test]
async fn test_shutdown_raises_the_stop_switch() {
    let clock = Arc::new(FakeClock::new(datetime!(2026-07-19 00:00:00 UTC)));
    let store = JobStore::new(clock, MACHINE_ALIAS.to_string(), Arc::new(EveryPidAlive));
    let stop = tokio::sync::watch::Sender::new(false);
    let hub = router(HubState::new(store).with_stop(stop.clone()));

    let reply = call(&hub, post("/v1/shutdown", "")).await;

    assert_eq!(reply.status, StatusCode::ACCEPTED);
    assert!(*stop.borrow(), "the runtime was not told to stop");
}

#[tokio::test]
async fn test_a_web_page_is_refused() {
    let hub = hub();
    let refused = [
        with_header(get("/v1/jobs"), "origin", "https://evil.example"),
        with_header(post("/v1/clear", "{}"), "origin", "null"),
        // DNS rebinding: a page's own name that resolves to loopback.
        with_header(get("/v1/jobs"), "host", "evil.example:17890"),
    ];
    for request in refused {
        let reply = call(&hub, request).await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN);
        assert_eq!(reply.json(), json!({ "error": "not from this machine" }));
    }
}

#[tokio::test]
async fn test_this_machine_s_clients_pass() {
    let hub = hub();
    let allowed = [
        get("/v1/health"),
        with_header(get("/v1/health"), "host", "127.0.0.1:17890"),
        with_header(get("/v1/health"), "host", "localhost"),
        with_header(get("/v1/health"), "host", "[::1]:17890"),
        // Another hub, through an ssh forward on a random port.
        with_header(get("/v1/health"), "host", "127.0.0.1:54321"),
        with_header(get("/v1/health"), "origin", "http://localhost:3000"),
    ];
    for request in allowed {
        assert_eq!(call(&hub, request).await.status, StatusCode::OK);
    }
}

// ════════════════════════════════════════════════════════════════════════════
// 2. Envelope shape asymmetry
// ════════════════════════════════════════════════════════════════════════════

#[tokio::test]
async fn test_events_accepts_an_envelope_body() {
    let body = json!({
        "alias": MACHINE_ALIAS,
        "events": [event("ev1", "claude-code:s1", "job.created", json!({}))]
    })
    .to_string();

    let reply = call(&hub(), post("/v1/events", &body)).await;

    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json(), json!({ "applied": 1 }));
}

// ════════════════════════════════════════════════════════════════════════════
// 3. Two-stage alias fill
// ════════════════════════════════════════════════════════════════════════════

#[tokio::test]
async fn test_envelope_borrows_alias_from_a_job_and_backfills_the_rest() {
    // No envelope alias: the first job with a non-empty one lends it, and every
    // empty job alias is filled from it — not from the machine alias.
    let hub = hub();
    let body = json!({
        "jobs": [
            job("a1", json!({ "alias": "" })),
            job("a2", json!({ "alias": "borrowed-box" })),
            job("a3", json!({ "alias": "" }))
        ]
    })
    .to_string();

    let reply = call(&hub, post("/v1/snapshot", &body)).await;

    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json(), json!({ "applied": 3 }));
    let jobs = jobs_of(&hub).await;
    assert_eq!(text(&job_in(&jobs, "a1"), "/alias"), "borrowed-box");
    assert_eq!(text(&job_in(&jobs, "a2"), "/alias"), "borrowed-box");
    assert_eq!(text(&job_in(&jobs, "a3"), "/alias"), "borrowed-box");
}

#[tokio::test]
async fn test_snapshot_without_any_alias_is_rejected() {
    // Nothing to borrow anywhere — including the degenerate `{}` body, which
    // decodes to an empty envelope and then fails the guard.
    let hub = hub();

    let empty = call(&hub, post("/v1/snapshot", "{}")).await;
    let aliasless = call(
        &hub,
        post(
            "/v1/snapshot",
            &json!({ "jobs": [job("a1", json!({ "alias": "" }))] }).to_string(),
        ),
    )
    .await;

    for reply in [empty, aliasless] {
        assert_eq!(reply.status, StatusCode::BAD_REQUEST);
        assert_eq!(reply.json(), json!({ "error": "alias required" }));
    }
}

#[tokio::test]
async fn test_any_non_empty_alias_is_accepted() {
    // Open ingest: no allow-list and no rename, whatever the string.
    let hub = hub();
    let body = json!({
        "alias": "__not_configured__",
        "jobs": [job("a1", json!({ "alias": "" }))]
    })
    .to_string();

    let reply = call(&hub, post("/v1/snapshot", &body)).await;

    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json(), json!({ "applied": 1 }));
    assert_eq!(
        text(&job_in(&jobs_of(&hub).await, "a1"), "/alias"),
        "__not_configured__"
    );
}

#[tokio::test]
async fn test_an_event_takes_the_envelope_alias() {
    let hub = hub();
    let body = json!({
        "alias": "edge-box",
        "events": [event("ev1", "e1", "job.created", json!({}))]
    })
    .to_string();

    let reply = call(&hub, post("/v1/events", &body)).await;

    assert_eq!(reply.json(), json!({ "applied": 1 }));
    assert_eq!(
        text(&job_in(&jobs_of(&hub).await, "e1"), "/alias"),
        "edge-box"
    );
}

#[tokio::test]
async fn test_a_body_without_the_envelope_is_refused() {
    let hub = hub();
    let single = event(
        "ev1",
        "e1",
        "job.created",
        json!({ "alias": MACHINE_ALIAS }),
    );
    let bare = json!([single.clone()]);

    for (route, body) in [
        ("/v1/events", single.to_string()),
        ("/v1/events", bare.to_string()),
        ("/v1/snapshot", job("a1", json!({})).to_string()),
    ] {
        let reply = call(&hub, post(route, &body)).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{route} {body}");
    }
    assert_eq!(array(&jobs_of(&hub).await).len(), 0);
}

// ════════════════════════════════════════════════════════════════════════════
// 4. Cross-cutting guards
// ════════════════════════════════════════════════════════════════════════════

#[tokio::test]
async fn test_non_loopback_peer_is_forbidden() {
    // The guard runs before routing, so even the harmless health route is shut.
    let reply = call(
        &hub(),
        request(
            "GET",
            "/v1/health",
            Body::empty(),
            SocketAddr::from(([10, 0, 0, 5], 1_234)),
        ),
    )
    .await;

    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.json(), json!({ "error": "loopback only" }));
}

#[tokio::test]
async fn test_loopback_subnet_peer_is_allowed() {
    // The whole `127.0.0.0/8` block is loopback, not just `127.0.0.1`.
    let reply = call(
        &hub(),
        request(
            "GET",
            "/v1/health",
            Body::empty(),
            SocketAddr::from(([127, 0, 0, 53], 9)),
        ),
    )
    .await;

    assert_eq!(reply.status, StatusCode::OK);
}

#[tokio::test]
async fn test_ipv6_loopback_peer_is_allowed() {
    // `::1` is the only IPv6 loopback.
    let reply = call(
        &hub(),
        request(
            "GET",
            "/v1/health",
            Body::empty(),
            SocketAddr::from((Ipv6Addr::LOCALHOST, 54_321)),
        ),
    )
    .await;

    assert_eq!(reply.status, StatusCode::OK);
}

#[tokio::test]
async fn test_body_over_one_megabyte_is_rejected() {
    // 1 MiB ceiling with its own literal, so the
    // limit cannot be delegated to axum's silent `DefaultBodyLimit`.
    let body = json!({
        "alias": MACHINE_ALIAS,
        "jobs": [],
        "pad": "A".repeat(1024 * 1024)
    })
    .to_string();
    assert!(body.len() > 1024 * 1024, "fixture must exceed the limit");

    let reply = call(&hub(), post("/v1/snapshot", &body)).await;

    assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(reply.json(), json!({ "error": "too large" }));
}

#[tokio::test]
async fn test_no_input_shape_makes_a_handler_fail() {
    // Handlers return `(StatusCode, Json)` for everything: a panic would abort
    // the `oneshot` future, and a 5xx would mean an unhandled path. Neither is
    // allowed, whatever a producer sends.
    let hub = hub();
    let cases: Vec<(&str, &str, String)> = vec![
        ("POST", "/v1/snapshot", String::new()),
        ("POST", "/v1/snapshot", "null".to_string()),
        ("POST", "/v1/snapshot", "[]".to_string()),
        ("POST", "/v1/snapshot", "\"just a string\"".to_string()),
        (
            "POST",
            "/v1/snapshot",
            json!({ "alias": MACHINE_ALIAS, "jobs": [{ "id": "a1" }] }).to_string(),
        ),
        (
            "POST",
            "/v1/snapshot",
            json!({ "alias": MACHINE_ALIAS, "jobs": "not-an-array" }).to_string(),
        ),
        ("POST", "/v1/events", "null".to_string()),
        (
            "POST",
            "/v1/events",
            json!({ "alias": MACHINE_ALIAS, "events": [{ "id": "ev1" }] }).to_string(),
        ),
        ("POST", "/v1/demo", "not json at all".to_string()),
        ("POST", "/v1/clear", "[1,2,3]".to_string()),
        ("POST", "/v1/refresh", String::new()),
        ("GET", "/v1/jobs?producerId=", String::new()),
    ];

    for (method, uri, body) in cases {
        let reply = call(
            &hub,
            request(method, uri, Body::from(body.clone()), loopback()),
        )
        .await;
        assert!(
            reply.status.as_u16() < 500,
            "{method} {uri} with body {body:?} answered {}",
            reply.status
        );
    }
}

// ════════════════════════════════════════════════════════════════════════════
// 5. Job serialization: the embedded timeline
// ════════════════════════════════════════════════════════════════════════════

#[tokio::test]
async fn test_timeline_records_an_applied_event() {
    let hub = hub();
    let snapshot = json!({ "alias": MACHINE_ALIAS, "jobs": [job("a1", json!({}))] }).to_string();
    call(&hub, post("/v1/snapshot", &snapshot)).await;
    let patch = json!({
        "alias": MACHINE_ALIAS,
        "events": [event(
            "ev1",
            "a1",
            "attention.changed",
            json!({
                "version": 2,
                "attention": { "level": "urgent", "reason": "input", "title": "Need input" }
            })
        )]
    })
    .to_string();

    call(&hub, post("/v1/events", &patch)).await;

    let timeline = at(&job_in(&jobs_of(&hub).await, "a1"), "/timeline").clone();
    assert_eq!(array(&timeline).len(), 1);
    assert_eq!(text(&timeline[0], "/kind"), "attention.changed");
    assert_eq!(text(&timeline[0], "/title"), "Attention → urgent");
    assert_eq!(text(&timeline[0], "/jobId"), "a1");
}

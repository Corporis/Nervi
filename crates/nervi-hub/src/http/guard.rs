//! Cross-cutting request rules: who may talk to the hub, how much they may
//! send, and the header every answer carries.
//!
//! These run as layers rather than inside handlers so that a route added later
//! cannot forget one, and so that they apply to the fallbacks too: the peer is
//! checked before the request line is looked at at all.

use std::net::SocketAddr;

use axum::Json;
use axum::body::Body;
use axum::extract::{ConnectInfo, Request};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde_json::json;

/// The largest body the hub will read.
///
/// A body of exactly this size is accepted; one byte more is refused.
pub(super) const MAX_BODY_BYTES: usize = 1024 * 1024;

/// Refuse a web page. The hub's clients are hooks, surfaces and other hubs,
/// none of them a browser; a page the user merely visits must not read jobs
/// and prompts, or write to the hub.
///
/// Two checks, and no CORS header on any answer, so a browser keeps every
/// response from a page:
///
/// - `Host` must name loopback (`127.0.0.1`, `localhost`, `[::1]`, any port:
///   a remote hub is reached through a forward on a random one). A name that
///   only resolves to loopback is DNS rebinding.
/// - an `Origin`, which a browser attaches to a cross-site fetch and to every
///   form POST, must itself be a loopback page.
///
/// A request with neither header, as every client here sends, passes.
pub(super) async fn same_machine_only(request: Request, next: Next) -> Response {
    let headers = request.headers();
    let text = |name| {
        headers
            .get(name)
            .map(|value: &HeaderValue| value.to_str().unwrap_or(""))
    };
    let host = text(header::HOST);
    let origin = text(header::ORIGIN);
    let host_ok = host.is_none_or(is_loopback_authority);
    let origin_ok = origin.is_none_or(is_loopback_origin);
    if host_ok && origin_ok {
        return next.run(request).await;
    }
    tracing::warn!(
        host = host.unwrap_or(""),
        origin = origin.unwrap_or(""),
        path = request.uri().path(),
        "refused a request from a web page"
    );
    (
        StatusCode::FORBIDDEN,
        Json(json!({ "error": "not from this machine" })),
    )
        .into_response()
}

/// `127.0.0.1:17890`, `localhost`, `[::1]:5`: a loopback name, any port.
fn is_loopback_authority(authority: &str) -> bool {
    let name = match authority.strip_prefix('[') {
        Some(rest) => rest.split_once(']').map_or("", |(name, _)| name),
        None => authority.split(':').next().unwrap_or(""),
    };
    let name = name.to_ascii_lowercase();
    name == "localhost"
        || name
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// `http://localhost:3000`: a page served from this machine itself.
fn is_loopback_origin(origin: &str) -> bool {
    origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
        .is_some_and(|authority| !authority.contains('/') && is_loopback_authority(authority))
}

/// Refuse anyone who is not on this machine.
///
/// `IpAddr::is_loopback`: the whole `127.0.0.0/8` block
/// for IPv4 and `::1` alone for IPv6.
///
/// A request with no peer is refused rather than waved through: the hub cannot
/// prove such a request is local. In production it cannot happen — the listener
/// binds loopback and the service installs `ConnectInfo` — so refusing costs
/// nothing and keeps the guard honest if the assembly ever drifts.
pub(super) async fn loopback_only(request: Request, next: Next) -> Response {
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(peer)| *peer);

    match peer {
        Some(peer) if peer.ip().is_loopback() => next.run(request).await,
        _ => (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "loopback only" })),
        )
            .into_response(),
    }
}

/// Read the body once, under the ceiling, and hand the collected bytes on.
///
/// Buffering here rather than in each handler keeps the limit in one place and
/// gives every handler a `Bytes` body it can decode more than once.
///
/// Reading can also fail because a producer died mid-body. That case is not
/// told apart from the ceiling: only one of the two has a reader left to
/// receive the answer, so both get the ceiling's literal.
pub(super) async fn limit_body(request: Request, next: Next) -> Response {
    let (parts, body) = request.into_parts();
    let Ok(body) = axum::body::to_bytes(body, MAX_BODY_BYTES).await else {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(json!({ "error": "too large" })),
        )
            .into_response();
    };
    next.run(Request::from_parts(parts, Body::from(body))).await
}

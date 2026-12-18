//! `GET /v1/stream` — the SSE surface.
//!
//! Its own router rather than a row in [`super::routes`]: this route needs the
//! frame pump and the surface count, which no other route may reach, while the
//! contract table needs only the store. The two cross-cutting guards are
//! applied here as well, so merging the two routers still leaves no route
//! unguarded and no answer carrying two CORS headers.

use std::convert::Infallible;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use axum::extract::{Query, State};
use axum::response::sse::{Event, KeepAlive, KeepAliveStream, Sse};
use axum::routing::get;
use axum::{Router, middleware};
use futures_core::Stream;
use serde::Deserialize;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, mpsc};

use crate::lifecycle::{RosterGuard, SurfaceRoster};
use crate::sse::Broadcaster;

use super::{guard, routes};

/// Frames one connection may be behind before it blocks its relay.
const CONNECTION_BACKLOG: usize = 4;

/// What `GET /v1/stream` needs: frames to send, and the presence count a live
/// stream holds open.
#[derive(Clone)]
pub struct StreamState {
    frames: Arc<Broadcaster>,
    roster: SurfaceRoster,
}

impl StreamState {
    pub fn new(frames: Arc<Broadcaster>, roster: SurfaceRoster) -> Self {
        Self { frames, roster }
    }
}

/// The stream route, guarded exactly like the contract table.
pub fn stream_router(state: StreamState) -> Router {
    Router::new()
        .route("/v1/stream", get(stream))
        // The table's answer for a known path with the wrong method, so merging
        // the two routers does not leave one route answering 405 and the rest
        // 404. The unknown-path fallback stays in `routes.rs`: two of those
        // cannot be merged, and there is only one of them.
        .method_not_allowed_fallback(routes::not_found)
        .with_state(state)
        .layer(middleware::from_fn(guard::same_machine_only))
        .layer(middleware::from_fn(guard::loopback_only))
}

/// `?surface=<label>` names this connection for the notify lease. Every
/// surface still sees every frame — there is no per-surface job filtering.
#[derive(Debug, Deserialize)]
struct SurfaceQuery {
    surface: Option<String>,
    #[serde(default, rename = "localOnly")]
    local_only: bool,
    #[serde(rename = "instanceId")]
    instance: Option<String>,
    /// A second executor instance this connection delivers for
    /// (`RosterGuard::add_relay`).
    #[serde(rename = "relayInstanceId")]
    relay: Option<String>,
    #[serde(default)]
    notifications: bool,
    /// This connection opens jobs for surfaces that cannot reach them
    /// (`RosterGuard::open_for_others`).
    #[serde(default)]
    opens: bool,
}

async fn stream(
    State(state): State<StreamState>,
    Query(query): Query<SurfaceQuery>,
) -> Sse<KeepAliveStream<FrameStream>> {
    let label = query.surface.as_deref().unwrap_or("anonymous");
    let mut presence = state.roster.subscribe_client(
        label,
        query.instance.as_deref().unwrap_or(""),
        query.notifications && !query.local_only,
    );
    if let Some(relay) = query
        .relay
        .as_deref()
        .map(str::trim)
        .filter(|relay| !relay.is_empty() && query.notifications && !query.local_only)
        .filter(|relay| Some(*relay) != query.instance.as_deref())
    {
        presence.add_relay(relay);
    }
    if query.opens && !query.local_only {
        presence.open_for_others();
    }
    let connection = presence.connection_id();
    tracing::info!(surface = label, "surface attached");

    let (updates, connect) = state.frames.join();
    let (outgoing, incoming) = mpsc::channel(CONNECTION_BACKLOG);
    // The connect frame is queued before the relay starts, so a surface that
    // never sees another change still renders the current state.
    let _ = outgoing.try_send(local_frame(connect, query.local_only, connection));
    tokio::spawn(relay(
        Arc::clone(&state.frames),
        updates,
        outgoing,
        query.local_only,
        connection,
    ));

    Sse::new(FrameStream {
        frames: incoming,
        _presence: presence,
    })
    .keep_alive(KeepAlive::new())
}

/// Feed one connection until it goes away.
///
/// A task per connection rather than a shared loop: it is what lets a slow
/// surface be resynchronised on its own without holding up the others, and it
/// ends the moment its connection does.
async fn relay(
    frames: Arc<Broadcaster>,
    mut updates: broadcast::Receiver<Arc<str>>,
    outgoing: mpsc::Sender<Arc<str>>,
    local_only: bool,
    connection: u64,
) {
    loop {
        let frame = tokio::select! {
            () = outgoing.closed() => return,
            received = updates.recv() => match received {
                Ok(frame) => frame,
                // Too far behind to catch up. `jobs` is authoritative, so one
                // fresh full frame restores this surface. Join again to skip
                // buffered frames older than the snapshot.
                Err(RecvError::Lagged(_)) => {
                    let (fresh_updates, snapshot) = frames.join();
                    updates = fresh_updates;
                    snapshot
                }
                Err(RecvError::Closed) => return,
            },
        };
        if outgoing
            .send(local_frame(frame, local_only, connection))
            .await
            .is_err()
        {
            return;
        }
    }
}

/// The response body: the frames this connection has not written yet, and the
/// presence reference it holds.
///
/// Dropping the body — which is what a disconnect does — releases the
/// reference, so the lifecycle needs no notion of sockets at all.
struct FrameStream {
    frames: mpsc::Receiver<Arc<str>>,
    _presence: RosterGuard,
}

impl Stream for FrameStream {
    type Item = Result<Event, Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.frames
            .poll_recv(context)
            .map(|frame| frame.map(|frame| Ok(Event::default().data(frame))))
    }
}

fn local_frame(frame: Arc<str>, local_only: bool, connection: u64) -> Arc<str> {
    let mut value: serde_json::Value = serde_json::from_str(&frame).expect("hub frame");
    for targeted in ["notifications", "openRequests"] {
        if let Some(events) = value[targeted].as_array_mut() {
            events.retain(|e| e["connectionId"].as_u64() == Some(connection));
        }
    }
    if !local_only {
        return Arc::from(value.to_string());
    }
    let origin = value["machineId"].clone();
    if let Some(jobs) = value["jobs"].as_array_mut() {
        jobs.retain(|job| job["machineId"] == origin);
    }
    value["summary"] = crate::projection::summarize(&value["jobs"]);
    value["tabIndicators"] = crate::projection::tab_indicators(&value["jobs"]);
    value["order"] = serde_json::json!(
        value["jobs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|j| j["id"].clone())
            .collect::<Vec<_>>()
    );
    value["machines"] = serde_json::json!([]);
    value["notifications"] = serde_json::json!([]);
    value["openRequests"] = serde_json::json!([]);
    value["departed"] = serde_json::json!([]);
    Arc::from(value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::SystemClock;
    use crate::sse::ChangeSignal;
    use crate::state::{JobStore, SignalProbe};
    use std::sync::Mutex;
    use std::time::Duration;

    #[tokio::test(start_paused = true)]
    async fn lagged_relay_resumes_after_the_resync_snapshot() {
        let store = JobStore::new(Arc::new(SystemClock), "test".into(), Arc::new(SignalProbe));
        let changes = ChangeSignal::new();
        let roster = SurfaceRoster::new(changes.clone());
        let _windows = roster.subscribe("windows");
        let frames = Arc::new(Broadcaster::new(
            Arc::new(Mutex::new(store)),
            changes.clone(),
            Broadcaster::WINDOW,
            roster.clone(),
        ));
        let (updates, _) = frames.join();
        let (mut observer, _) = frames.join();
        let pump = tokio::spawn(Arc::clone(&frames).pump());

        // Fill more than the broadcast backlog while only the observer reads.
        for _ in 0..32 {
            changes.raise();
            tokio::time::timeout(Duration::from_secs(2), observer.recv())
                .await
                .unwrap()
                .unwrap();
        }
        changes.raise();
        let latest = tokio::time::timeout(Duration::from_secs(2), observer.recv())
            .await
            .unwrap()
            .unwrap();

        let (outgoing, mut incoming) = mpsc::channel(CONNECTION_BACKLOG);
        let connection = tokio::spawn(relay(frames, updates, outgoing, false, 0));
        assert_eq!(
            next_frame(&mut incoming).await,
            local_frame(latest, false, 0)
        );

        changes.raise();
        let next = tokio::time::timeout(Duration::from_secs(2), observer.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(next_frame(&mut incoming).await, local_frame(next, false, 0));
        drop(incoming);
        connection.await.unwrap();
        pump.abort();
    }

    async fn next_frame(incoming: &mut mpsc::Receiver<Arc<str>>) -> Arc<str> {
        tokio::time::timeout(Duration::from_secs(2), incoming.recv())
            .await
            .expect("relay timed out")
            .expect("relay closed")
    }
}

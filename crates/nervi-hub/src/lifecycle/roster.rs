//! Hub-owned client registrations and notification capabilities.
//!
//! Every connection that registered as a notification executor
//! (`notifications=true`) and whose instance preferences accept an event is a
//! target: the hub broadcasts. Each instance's own switches, filters, quiet
//! hours and mutes decide what it shows.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::sse::ChangeSignal;

use super::refcount::{Presence, Subscription, Watchers};

/// Live surface connections and the notification preferences they sent.
#[derive(Clone)]
pub struct SurfaceRoster {
    presence: Presence,
    inner: Arc<Mutex<Inner>>,
    next_id: Arc<AtomicU64>,
    changes: ChangeSignal,
}

struct Inner {
    clients: HashMap<u64, Client>,
    preferences: HashMap<String, ClientPreferences>,
}

impl SurfaceRoster {
    /// More instances' preferences than this, and the disconnected ones go.
    const KEPT_PREFERENCES: usize = 64;

    /// Nobody watching.
    pub fn new(changes: ChangeSignal) -> Self {
        Self {
            presence: Presence::new(),
            inner: Arc::new(Mutex::new(Inner {
                clients: HashMap::new(),
                preferences: HashMap::new(),
            })),
            next_id: Arc::new(AtomicU64::new(1)),
            changes,
        }
    }

    /// The subscription count used for observation and routing.
    pub fn presence(&self) -> Presence {
        self.presence.clone()
    }

    /// Follow the count — same channel [`Presence::watch`] publishes.
    pub fn watch(&self) -> tokio::sync::watch::Receiver<Watchers> {
        self.presence.watch()
    }

    /// One surface arrives, labelled with `?surface=`.
    pub fn subscribe(&self, surface: impl AsRef<str>) -> RosterGuard {
        self.subscribe_client(surface.as_ref(), "", false)
    }

    pub fn subscribe_client(&self, surface: &str, instance: &str, capable: bool) -> RosterGuard {
        let label = surface_label(Some(surface));
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        {
            let mut inner = self.lock();
            let instance = if instance.is_empty() {
                format!("connection-{id}")
            } else {
                instance.to_owned()
            };
            inner.clients.insert(
                id,
                Client {
                    surface: label.clone(),
                    instance,
                    capable,
                },
            );
        }
        let subscription = self.presence.subscribe();
        // A draw-only watcher has everything on its connect frame. An
        // executor does not: connect frames carry no notifications, so an Ask
        // that arrived with nobody eligible still needs one published frame.
        if capable {
            self.changes.raise();
        }
        RosterGuard {
            subscription: Some(subscription),
            id,
            label,
            inner: Arc::clone(&self.inner),
        }
    }

    /// Every open connection, executor or not.
    pub fn watchers(&self) -> usize {
        self.lock().clients.len()
    }

    /// The labels of the connections that deliver notifications, sorted and
    /// without repeats.
    pub fn executors(&self) -> Vec<String> {
        let mut labels: Vec<String> = self
            .lock()
            .clients
            .values()
            .filter(|client| client.capable)
            .map(|client| client.surface.clone())
            .collect();
        labels.sort_unstable();
        labels.dedup();
        labels
    }

    /// Keep `preferences` for the surface instance `id`. Every launch of a
    /// surface is a new instance, so past [`Self::KEPT_PREFERENCES`] the
    /// entries of instances with no connection are let go.
    pub fn configure_client(&self, id: String, preferences: ClientPreferences) {
        let changed = {
            let mut inner = self.lock();
            if inner.preferences.get(&id) == Some(&preferences) {
                false
            } else {
                inner.preferences.insert(id.clone(), preferences);
                if inner.preferences.len() > Self::KEPT_PREFERENCES {
                    let Inner {
                        clients,
                        preferences,
                    } = &mut *inner;
                    // The instance just written stays: it may not have
                    // connected its stream yet.
                    preferences.retain(|instance, _| {
                        *instance == id
                            || clients.values().any(|client| &client.instance == instance)
                    });
                }
                true
            }
        };
        if changed {
            self.changes.raise();
        }
    }
    /// None while no notification surface is connected. An empty list means
    /// the connected surfaces' preferences suppressed this event.
    pub(crate) fn targets(
        &self,
        job: &serde_json::Value,
        level: u64,
        kind: &str,
    ) -> Option<Vec<(String, u64, bool)>> {
        let inner = self.lock();
        if !inner.clients.values().any(|client| client.capable) {
            return None;
        }
        let fallback = ClientPreferences::notifying();
        let mut clients: Vec<_> = inner
            .clients
            .iter()
            .filter(|(_, client)| {
                if !client.capable {
                    return false;
                }
                let p = inner.preferences.get(&client.instance).unwrap_or(&fallback);
                if !p.enabled {
                    return false;
                }
                match kind {
                    "ask" => {
                        if level < p.floor || (level < 4 && !p.ask) || (level == 4 && !p.urgent) {
                            return false;
                        }
                    }
                    "failure" => {
                        if !p.failure {
                            return false;
                        }
                    }
                    "unresponsive" => {
                        if !p.unresponsive {
                            return false;
                        }
                    }
                    "turnComplete" => {
                        if !p.turn_complete {
                            return false;
                        }
                    }
                    "longSuccess" => {
                        if !p.long_success {
                            return false;
                        }
                        let parse = |v: &serde_json::Value| {
                            v.as_str().and_then(|s| {
                                time::OffsetDateTime::parse(
                                    s,
                                    &time::format_description::well_known::Rfc3339,
                                )
                                .ok()
                            })
                        };
                        let start = parse(&job["startedAt"]).or_else(|| parse(&job["createdAt"]));
                        let end = parse(&job["endedAt"]);
                        if !start.zip(end).is_some_and(|(start, end)| {
                            (end - start).as_seconds_f64() >= p.long_success_seconds
                        }) {
                            return false;
                        }
                    }
                    _ => return false,
                }
                if p.dnd_enabled {
                    let utc = time::OffsetDateTime::now_utc();
                    let minutes = (i64::from(utc.hour()) * 60
                        + i64::from(utc.minute())
                        + p.utc_offset_minutes)
                        .rem_euclid(1440);
                    let quiet = if p.dnd_start == p.dnd_end {
                        true
                    } else if p.dnd_start < p.dnd_end {
                        minutes >= p.dnd_start && minutes < p.dnd_end
                    } else {
                        minutes >= p.dnd_start || minutes < p.dnd_end
                    };
                    if quiet {
                        return false;
                    }
                }
                let producer = job["producer"]["id"].as_str().unwrap_or("");
                let project = job["context"]["project"].as_str().unwrap_or("");
                let workspace = job["context"]["workspace"].as_str().unwrap_or("");
                !p.muted_producers.iter().any(|s| s == producer)
                    && !p
                        .muted_projects
                        .iter()
                        .any(|s| s == project || s == workspace)
            })
            .collect();
        // One delivery per instance: its oldest open connection.
        clients.sort_by_key(|(id, client)| (&client.instance, **id));
        clients.dedup_by(|a, b| a.1.instance == b.1.instance);
        let targets = clients
            .into_iter()
            .map(|(id, c)| {
                (
                    c.instance.clone(),
                    *id,
                    inner
                        .preferences
                        .get(&c.instance)
                        .unwrap_or(&fallback)
                        .sound
                        && level >= 3,
                )
            })
            .collect();
        Some(targets)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// One surface's presence, with its label.
///
/// Dropping it *is* the disconnect: the SSE response body owns one.
pub struct RosterGuard {
    subscription: Option<Subscription>,
    id: u64,
    label: String,
    inner: Arc<Mutex<Inner>>,
}

impl RosterGuard {
    pub fn connection_id(&self) -> u64 {
        self.id
    }
}
impl Drop for RosterGuard {
    fn drop(&mut self) {
        let remaining = {
            let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            inner.clients.remove(&self.id);
            inner.clients.len()
        };
        tracing::info!(surface = self.label.as_str(), remaining, "surface detached");
        drop(self.subscription.take());
    }
}

/// Normalise `?surface=` into a roster label: empty, missing and
/// whitespace-only become `anonymous`, and case is folded.
fn surface_label(raw: Option<&str>) -> String {
    let trimmed = raw.map(str::trim).unwrap_or("");
    if trimmed.is_empty() {
        return "anonymous".to_string();
    }
    let mut label = trimmed.to_ascii_lowercase();
    label.truncate(64);
    label
}

struct Client {
    surface: String,
    instance: String,
    capable: bool,
}
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientPreferences {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub failure: bool,
    #[serde(default)]
    pub unresponsive: bool,
    #[serde(default)]
    pub long_success: bool,
    #[serde(default = "success_threshold")]
    pub long_success_seconds: f64,
    /// Off unless a surface asks: older surfaces never offered it.
    #[serde(default)]
    pub turn_complete: bool,
    #[serde(default = "yes")]
    pub ask: bool,
    #[serde(default)]
    pub dnd_enabled: bool,
    #[serde(default)]
    pub dnd_start: i64,
    #[serde(default)]
    pub dnd_end: i64,
    #[serde(default)]
    pub utc_offset_minutes: i64,
    #[serde(default)]
    pub sound: bool,
    #[serde(default = "default_floor")]
    pub floor: u64,
    #[serde(default = "yes")]
    pub urgent: bool,
    #[serde(default)]
    pub muted_producers: Vec<String>,
    #[serde(default)]
    pub muted_projects: Vec<String>,
}
impl ClientPreferences {
    /// A surface that asked to execute notifications and has not PUT its own
    /// settings yet. An explicit PUT still wins, including `enabled: false`.
    fn notifying() -> Self {
        serde_json::from_value(serde_json::json!({
            "enabled": true,
            "failure": true,
            "unresponsive": true,
            "longSuccess": true,
            "sound": true
        }))
        .expect("notification defaults")
    }
}

fn default_floor() -> u64 {
    2
}
fn yes() -> bool {
    true
}

fn success_threshold() -> f64 {
    300.0
}

//! Hub-owned client registrations and notification capabilities.
//!
//! Every connection that registered as a notification executor
//! (`notifications=true`) and whose instance preferences accept an event is a
//! target: the hub broadcasts. Each instance's own switches, filters, quiet
//! hours and mutes decide what it shows, and an instance that asks for
//! `deliverWhen: away` hears only while the person is away from this machine
//! ([`super::activity`]).
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use crate::sse::ChangeSignal;

use super::activity::{Activity, ActivityReport, SURFACE_SILENT};
use super::opening::Openings;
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
    /// What was last seen of the person at this machine.
    activity: Option<Activity>,
    /// When a desktop surface last said so itself.
    surface_reported: Option<Instant>,
    /// Open requests on their way to the connections that open for others.
    openings: Openings,
}

impl Inner {
    /// The instances that hear only while the person is away and are now.
    fn away_instances(&self, now: Instant) -> Vec<String> {
        self.preferences
            .iter()
            .filter(|(_, p)| {
                p.deliver_when == DeliverWhen::Away
                    && Activity::away(self.activity.as_ref(), p.away_after_seconds, now)
            })
            .map(|(instance, _)| instance.clone())
            .collect()
    }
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
                activity: None,
                surface_reported: None,
                openings: Openings::default(),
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
                    opens: false,
                    connection: id,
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
            relays: Vec::new(),
            label,
            inner: Arc::clone(&self.inner),
            next_id: Arc::clone(&self.next_id),
        }
    }

    /// Every open connection, executor or not. A relay instance is not one.
    pub fn watchers(&self) -> usize {
        self.lock()
            .clients
            .iter()
            .filter(|(id, client)| client.connection == **id)
            .count()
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
                        ..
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
    /// Keep what the desktop surface saw at `now`. It changes no frame, but
    /// an instance that hears only while the person is away and has just
    /// become so is owed what still waits for them: one frame is raised.
    pub fn report_activity(&self, report: ActivityReport, now: Instant) {
        self.lock().surface_reported = Some(now);
        self.note_activity(report, now);
    }

    /// The hub's own look at the machine, `read` only while no surface
    /// reports: a surface hears of a lock at once, and its word stands.
    pub fn watch_activity(&self, read: impl FnOnce() -> Option<ActivityReport>, now: Instant) {
        let reported = self.lock().surface_reported;
        if reported.is_some_and(|at| now.saturating_duration_since(at) < SURFACE_SILENT) {
            return;
        }
        if let Some(report) = read() {
            self.note_activity(report, now);
        }
    }

    fn note_activity(&self, report: ActivityReport, now: Instant) {
        let left = {
            let mut inner = self.lock();
            let before = inner.away_instances(now);
            inner.activity = Some(Activity::new(report, now));
            inner
                .away_instances(now)
                .iter()
                .any(|instance| !before.contains(instance))
        };
        if left {
            self.changes.raise();
        }
    }

    /// Whether `instance` asked to hear only while the person is away.
    pub(crate) fn hears_when_away(&self, instance: &str) -> bool {
        self.lock()
            .preferences
            .get(instance)
            .is_some_and(|p| p.deliver_when == DeliverWhen::Away)
    }

    /// The last activity report and its age at `now`, or null.
    pub fn activity_json(&self, now: Instant) -> serde_json::Value {
        Activity::describe(self.lock().activity.as_ref(), now)
    }

    /// None while no notification surface is connected. An empty list means
    /// the connected surfaces' preferences suppressed this event.
    pub(crate) fn targets(
        &self,
        job: &serde_json::Value,
        level: u64,
        kind: &str,
        now: Instant,
    ) -> Option<Vec<(String, u64, bool)>> {
        let inner = self.lock();
        if !inner.clients.values().any(|client| client.capable) {
            return None;
        }
        let fallback = ClientPreferences::notifying();
        let mut clients: Vec<_> = inner
            .clients
            .iter()
            .filter(|(id, client)| {
                if !client.capable {
                    return false;
                }
                // A relay rides another instance's connection and hears
                // nothing until it says what it wants.
                let relay = client.connection != **id;
                let Some(p) = inner
                    .preferences
                    .get(&client.instance)
                    .or((!relay).then_some(&fallback))
                else {
                    return false;
                };
                if !p.enabled {
                    return false;
                }
                if p.deliver_when == DeliverWhen::Away
                    && !Activity::away(inner.activity.as_ref(), p.away_after_seconds, now)
                {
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
            .map(|(_, c)| {
                (
                    c.instance.clone(),
                    c.connection,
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

    /// Ask every connection that opens jobs for others to open `job_id`:
    /// `None` when there is none, else the request and whether one did.
    pub fn ask_open(&self, job_id: &str) -> Option<(u64, tokio::sync::oneshot::Receiver<bool>)> {
        let asked = {
            let mut inner = self.lock();
            let mut openers: Vec<u64> = inner
                .clients
                .iter()
                .filter(|(id, client)| client.opens && client.connection == **id)
                .map(|(id, _)| *id)
                .collect();
            if openers.is_empty() {
                return None;
            }
            openers.sort_unstable();
            inner.openings.ask(job_id, &openers)
        };
        self.changes.raise();
        Some(asked)
    }

    /// An opener's word on request `id`.
    pub fn answer_open(&self, id: u64, opened: bool) {
        self.lock().openings.answer(id, opened);
    }

    /// The asker stopped waiting for request `id`.
    pub fn forget_open(&self, id: u64) {
        self.lock().openings.forget(id);
    }

    /// The open requests the next frame carries, each naming its connection.
    pub(crate) fn take_open_requests(&self) -> Vec<serde_json::Value> {
        self.lock().openings.take()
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
    /// Relay instances this connection also delivers for.
    relays: Vec<u64>,
    label: String,
    inner: Arc<Mutex<Inner>>,
    next_id: Arc<AtomicU64>,
}

impl RosterGuard {
    pub fn connection_id(&self) -> u64 {
        self.id
    }

    /// Deliver notifications for `instance` on this connection too: an
    /// executor that hands them on elsewhere (a phone) and may hold only one
    /// stream. It has its own preferences and leaves with the connection.
    pub fn add_relay(&mut self, instance: &str) {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(surface) = inner.clients.get(&self.id).map(|own| own.surface.clone()) else {
            return;
        };
        inner.clients.insert(
            id,
            Client {
                surface,
                instance: instance.to_owned(),
                capable: true,
                opens: false,
                connection: self.id,
            },
        );
        self.relays.push(id);
    }

    /// This connection opens jobs for surfaces that cannot reach them.
    pub fn open_for_others(&mut self) {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(own) = inner.clients.get_mut(&self.id) {
            own.opens = true;
        }
    }
}
impl Drop for RosterGuard {
    fn drop(&mut self) {
        let remaining = {
            let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            inner.clients.remove(&self.id);
            for relay in &self.relays {
                inner.clients.remove(relay);
            }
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
    /// It opens jobs for others (`opens=true`).
    opens: bool,
    /// The connection that delivers for it: its own id, or for a relay the
    /// connection that carries it.
    connection: u64,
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
    /// `away`: only while the person is away from this machine — a relay to
    /// another device. Every other surface notifies `always`.
    #[serde(default)]
    pub deliver_when: DeliverWhen,
    /// No input for this long is away, for a `deliverWhen: away` instance:
    /// a minute at least, so a pause to read is not leaving.
    #[serde(default = "away_threshold", deserialize_with = "at_least_a_minute")]
    pub away_after_seconds: f64,
}

/// When an instance wants its notifications.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeliverWhen {
    #[default]
    Always,
    Away,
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

/// The shortest away threshold an instance may ask for.
const SHORTEST_AWAY: f64 = 60.0;

fn at_least_a_minute<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    let seconds = <f64 as serde::Deserialize>::deserialize(d)?;
    Ok(if seconds.is_finite() {
        seconds.max(SHORTEST_AWAY)
    } else {
        away_threshold()
    })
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

fn away_threshold() -> f64 {
    180.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(locked: bool, idle_seconds: f64) -> ActivityReport {
        ActivityReport {
            locked,
            idle_seconds,
        }
    }

    #[test]
    fn leaving_the_machine_raises_a_frame_only_when_an_instance_becomes_away() {
        let changes = ChangeSignal::new();
        let roster = SurfaceRoster::new(changes.clone());
        let away_only = serde_json::from_value(
            serde_json::json!({"enabled":true,"deliverWhen":"away","awayAfterSeconds":180}),
        )
        .unwrap();
        roster.configure_client("phone".into(), away_only);
        changes.take();
        let now = Instant::now();
        roster.report_activity(report(false, 3.0), now);
        assert!(!changes.take(), "a first report of presence owes nobody");
        roster.report_activity(report(false, 10.0), now);
        assert!(!changes.take(), "still here");
        roster.report_activity(report(true, 0.0), now);
        assert!(changes.take(), "locked: away");
        roster.report_activity(report(false, 500.0), now);
        assert!(!changes.take(), "still away");
        roster.report_activity(report(false, 1.0), now);
        roster.report_activity(report(false, 200.0), now);
        assert!(changes.take(), "input stopped: away");
    }

    #[test]
    fn the_hub_looks_for_itself_only_while_no_surface_reports() {
        let roster = SurfaceRoster::new(ChangeSignal::new());
        let now = Instant::now();
        let idle = |at| roster.activity_json(at)["idleSeconds"].clone();
        roster.watch_activity(|| None, now);
        assert!(roster.activity_json(now).is_null(), "nothing to read here");
        roster.watch_activity(|| Some(report(false, 1.0)), now);
        assert_eq!(idle(now), 1.0);
        roster.report_activity(report(false, 2.0), now);
        roster.watch_activity(|| Some(report(false, 3.0)), now);
        assert_eq!(idle(now), 2.0, "the surface's word stands");
        let later = now + SURFACE_SILENT;
        roster.watch_activity(|| Some(report(false, 4.0)), later);
        assert_eq!(idle(later), 4.0, "the surface is gone");
    }

    #[test]
    fn an_away_threshold_is_a_minute_at_least() {
        for (asked, kept) in [(0.0, 60.0), (-5.0, 60.0), (90.0, 90.0)] {
            let p: ClientPreferences = serde_json::from_value(
                serde_json::json!({"deliverWhen":"away","awayAfterSeconds":asked}),
            )
            .unwrap();
            assert_eq!(p.away_after_seconds, kept);
        }
    }

    #[test]
    fn a_relay_that_said_nothing_hears_nothing() {
        let roster = SurfaceRoster::new(ChangeSignal::new());
        let mut guard = roster.subscribe_client("cordis", "cordis", true);
        guard.add_relay("cordis-phone");
        let job = serde_json::json!({"id":"codex:s"});
        let targets = roster.targets(&job, 3, "failure", Instant::now()).unwrap();
        let instances: Vec<_> = targets.iter().map(|(i, ..)| i.as_str()).collect();
        assert_eq!(instances, ["cordis"]);
    }
}

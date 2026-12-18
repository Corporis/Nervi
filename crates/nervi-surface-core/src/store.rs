//! Hub job store — one SSE reader thread, many TUI readers.

use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::thread;
use std::time::Duration;

use crate::frame::{Frame, JobView};
use crate::hub::Hub;
use crate::launch::{DetachedSpawner, HttpHealth, HubLauncher, Launch};
use crate::locate::{FileProbe, HubLocator};
use crate::notify::NotificationPreferences;
use crate::stream::{Backoff, FrameSource, HubFrameSource};

#[derive(Clone, Debug, Default)]
pub struct JobsSnapshot {
    pub jobs: Vec<JobView>,
    pub summary: crate::frame::HubSummary,
    pub awake: crate::frame::HubAwake,
    pub hub_instance_id: String,
    pub revision: u64,
    pub error: Option<String>,
    pub machines: Vec<serde_json::Value>,
    pub offline: bool,
    /// Why no hub is serving, when the reader knows: what a surface can tell
    /// the user beyond "offline". Cleared by the next frame.
    pub problem: Option<HubProblem>,
}

/// Why the reader cannot reach a hub, in terms a surface can act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HubProblem {
    /// No `nervi-hub` was found and nothing serves the port.
    Missing,
    /// `nervi-hub ensure` failed; its own words (for example, the port is
    /// held by another service).
    Failed(String),
    /// The hub that answered speaks another protocol version.
    Incompatible,
}

impl HubProblem {
    /// What a launch attempt says about the hub, if anything is wrong.
    fn of_launch(launch: Launch, error: Option<&str>) -> Option<Self> {
        match launch {
            Launch::Missing => Some(Self::Missing),
            Launch::Failed => Some(Self::Failed(error.unwrap_or_default().to_owned())),
            Launch::AlreadyServing | Launch::Spawned => None,
        }
    }
}

#[derive(Clone)]
pub struct JobsStore {
    inner: Arc<RwLock<Arc<JobsSnapshot>>>,
    instance_id: Arc<String>,
    notifications: Arc<Mutex<Vec<crate::frame::HubNotification>>>,
    open_requests: Arc<Mutex<Vec<crate::frame::OpenRequest>>>,
    preferences: Arc<Mutex<NotificationPreferences>>,
    /// Set by [`JobsStore::retry_now`]; the reader's backoff wait ends on it.
    retry: Arc<(Mutex<bool>, Condvar)>,
}

/// Whether a surface executes the notifications the hub routes to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notifications {
    /// The surface raises what the hub sends it, so the hub targets it.
    Deliver,
    /// The surface only draws. It never registers as an executor, so the hub
    /// can never route a notification to a connection that would drop it.
    DrawOnly,
}

impl JobsStore {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RwLock::new(Arc::new(JobsSnapshot::default()))),
            instance_id: Arc::new(format!(
                "client-{}-{}",
                std::process::id(),
                time::OffsetDateTime::now_utc().unix_timestamp_nanos()
            )),
            notifications: Arc::default(),
            open_requests: Arc::default(),
            preferences: Arc::new(Mutex::new(NotificationPreferences::default())),
            retry: Arc::default(),
        }
    }

    /// End the reader's reconnect wait now: the user asked to retry.
    pub fn retry_now(&self) {
        let (requested, wake) = &*self.retry;
        if let Ok(mut requested) = requested.lock() {
            *requested = true;
            wake.notify_all();
        }
    }

    /// Sleep for `delay`, or less when [`JobsStore::retry_now`] is called;
    /// `true` when a retry cut it short.
    fn wait_for_retry(&self, delay: Duration) -> bool {
        let (requested, wake) = &*self.retry;
        let Ok(guard) = requested.lock() else {
            thread::sleep(delay);
            return false;
        };
        let Ok((mut guard, _)) = wake.wait_timeout_while(guard, delay, |requested| !*requested)
        else {
            return false;
        };
        std::mem::take(&mut *guard)
    }

    /// Share the current snapshot. Readers get an `Arc`, not a deep copy of
    /// every job's timeline — the TUI reads this on every loop wake.
    pub fn snapshot(&self) -> Arc<JobsSnapshot> {
        self.inner
            .read()
            .map(|guard| Arc::clone(&guard))
            .unwrap_or_default()
    }

    /// Pull the hub's current job list before subscribing to SSE.
    ///
    /// Fail-open: a bad read leaves whatever the store already held.
    pub fn fetch_from_hub(&self) {
        let Ok(raw) = Hub::loopback().get("/v1/frame") else {
            return;
        };
        let frame = match Frame::decode(&raw) {
            Ok(frame) => frame,
            Err(error) => {
                if error.is_incompatible() {
                    self.set_problem(Some(HubProblem::Incompatible));
                }
                self.set_error(error.to_string());
                return;
            }
        };
        self.apply_frame(frame);
    }

    /// Replace the whole set from one SSE frame, lease included.
    pub fn apply_frame(&self, frame: Frame) {
        if let Ok(mut guard) = self.inner.write() {
            if guard.hub_instance_id == frame.hub_instance_id && frame.revision < guard.revision {
                return;
            }
            self.notifications.lock().unwrap().extend(
                frame
                    .notifications
                    .iter()
                    .filter(|e| e.target == *self.instance_id)
                    .cloned(),
            );
            self.open_requests
                .lock()
                .unwrap()
                .extend(frame.open_requests.iter().cloned());
            *guard = Arc::new(JobsSnapshot {
                jobs: frame.jobs,
                summary: frame.summary,
                awake: frame.awake,
                hub_instance_id: frame.hub_instance_id,
                revision: frame.revision,
                error: None,
                machines: frame.machines,
                offline: false,
                problem: None,
            });
        }
    }

    /// Replace the whole set, wholesale.
    ///
    /// Never merged: a frame is the authoritative full list, which is exactly
    /// what makes a dropped connection cost nothing. Also how a surface's tests
    /// seed a store without a hub.
    #[cfg(feature = "testkit")]
    pub fn set_jobs(&self, jobs: Vec<JobView>) {
        if let Ok(mut guard) = self.inner.write() {
            *guard = Arc::new(JobsSnapshot {
                jobs,
                summary: guard.summary.clone(),
                awake: guard.awake,
                hub_instance_id: guard.hub_instance_id.clone(),
                revision: guard.revision,
                error: guard.error.clone(),
                machines: guard.machines.clone(),
                offline: false,
                problem: None,
            });
        }
    }

    pub fn drain_notifications(&self) -> Vec<crate::frame::HubNotification> {
        std::mem::take(&mut *self.notifications.lock().unwrap())
    }
    /// The open requests the hub handed this surface since the last call.
    pub fn drain_open_requests(&self) -> Vec<crate::frame::OpenRequest> {
        std::mem::take(&mut *self.open_requests.lock().unwrap())
    }

    /// Tell the hub whether this surface got to the job it was asked to open.
    pub fn open_result(&self, id: u64, opened: bool) {
        std::thread::spawn(move || {
            if let Err(error) = Hub::loopback().send_json(
                "/v1/focus/result",
                reqwest::Method::POST,
                &serde_json::json!({"id":id,"opened":opened}),
            ) {
                tracing::warn!(%error, id, opened, "open result not reported");
            }
        });
    }

    /// Tell the hub what this delivering surface notifies for, once per change.
    ///
    /// Before the reader has attached, the hub may not be up yet; the reader
    /// sends the latest preferences on every attach, so a miss then is
    /// expected and only logged at debug level.
    pub fn configure_notifications(&self, value: NotificationPreferences) {
        let mut preferences = self.preferences.lock().unwrap();
        if *preferences == value {
            return;
        }
        *preferences = value.clone();
        let snapshot = self.snapshot();
        let attached = !snapshot.offline && !snapshot.hub_instance_id.is_empty();
        let instance_id = Arc::clone(&self.instance_id);
        std::thread::spawn(move || put_preferences(&instance_id, &value, attached));
    }
    pub fn notification_result(&self, id: String, delivered: bool) {
        std::thread::spawn(move || {
            if let Err(error) = Hub::loopback().send_json(
                "/v1/notifications/result",
                reqwest::Method::POST,
                &serde_json::json!({"id":id,"delivered":delivered}),
            ) {
                tracing::warn!(%error, id, delivered, "notification result not reported");
            }
        });
    }
    fn set_error(&self, error: String) {
        if let Ok(mut guard) = self.inner.write() {
            let mut next = (**guard).clone();
            next.error = Some(error);
            next.offline = true;
            *guard = Arc::new(next);
        }
    }
    fn set_problem(&self, problem: Option<HubProblem>) {
        if let Ok(mut guard) = self.inner.write() {
            if guard.problem == problem {
                return;
            }
            let mut next = (**guard).clone();
            next.problem = problem;
            *guard = Arc::new(next);
        }
    }
    fn set_offline(&self) {
        if let Ok(mut guard) = self.inner.write() {
            if guard.offline {
                return;
            }
            *guard = Arc::new(JobsSnapshot {
                jobs: guard.jobs.clone(),
                summary: guard.summary.clone(),
                awake: guard.awake,
                hub_instance_id: guard.hub_instance_id.clone(),
                revision: guard.revision,
                error: guard.error.clone(),
                machines: guard.machines.clone(),
                offline: true,
                problem: guard.problem.clone(),
            });
        }
    }

    /// Attach to the hub forever, on a thread of its own, and call
    /// `on_update` after every change so the surface's loop can wake.
    ///
    /// `stream_path` names which surface is asking; the hub logs it and lists
    /// it in `/v1/health`.
    /// `notifications` is the surface's promise about delivering what the hub
    /// routes to it. The stream is what the surface sees through, so the
    /// thread outlives any window.
    pub fn spawn_reader(
        self,
        locator: HubLocator<FileProbe>,
        stream_path: impl Into<String>,
        notifications: Notifications,
        on_update: impl Fn() + Send + 'static,
    ) -> thread::JoinHandle<()> {
        let stream_path = reader_path(&stream_path.into(), &self.instance_id, notifications);
        thread::spawn(move || {
            let mut launcher =
                HubLauncher::new(DetachedSpawner::new(), HttpHealth::new(Hub::loopback()));
            let mut source = HubFrameSource::new(Hub::loopback(), stream_path.clone());
            let mut backoff = Backoff::new();
            loop {
                let launch = launcher.ensure(locator.locate().as_deref());
                if let Some(error) = &launcher.last_error {
                    tracing::error!(%error,"hub ensure failed");
                    self.set_error(error.clone());
                }
                self.set_problem(HubProblem::of_launch(
                    launch,
                    launcher.last_error.as_deref(),
                ));
                tracing::debug!(?launch, path = stream_path.as_str(), "hub launch");
                if notifications == Notifications::Deliver {
                    let preferences = self.preferences.lock().unwrap().clone();
                    put_preferences(&self.instance_id, &preferences, true);
                }
                self.fetch_from_hub();
                on_update();
                if let Err(error) = source.open() {
                    tracing::warn!(?error, path = stream_path.as_str(), "stream open failed");
                    self.set_offline();
                    on_update();
                    if self.wait_for_retry(backoff.fail()) {
                        backoff.reset();
                    }
                    continue;
                }
                tracing::info!(path = stream_path.as_str(), "stream attached");
                let mut frames = 0usize;
                loop {
                    match source.next_frame() {
                        Ok(Some(frame)) => {
                            frames += 1;
                            tracing::debug!(jobs = frame.jobs.len(), "frame");
                            self.apply_frame(frame);
                            on_update();
                        }
                        Ok(None) => {
                            tracing::info!(path = stream_path.as_str(), frames, "stream closed");
                            break;
                        }
                        Err(error) => {
                            self.set_error(error.to_string());
                            tracing::warn!(
                                ?error,
                                path = stream_path.as_str(),
                                frames,
                                "stream ended"
                            );
                            break;
                        }
                    }
                }
                self.set_offline();
                on_update();
                if frames > 0 {
                    backoff.reset();
                }
                let delay = backoff.fail();
                tracing::debug!(?delay, "reconnect");
                if self.wait_for_retry(delay) {
                    tracing::info!("reconnect requested");
                    backoff.reset();
                }
            }
        })
    }
}

/// The stream a reader opens: its instance, and whether it executes notifications.
///
/// Public so a draw-only surface can test that its own reader never asks.
pub fn reader_path(stream_path: &str, instance_id: &str, notifications: Notifications) -> String {
    let path = format!("{stream_path}&instanceId={instance_id}");
    match notifications {
        Notifications::Deliver => format!("{path}&notifications=true"),
        Notifications::DrawOnly => path,
    }
}

/// `PUT /v1/clients/{id}`. A failure is logged — as a warning only when the
/// hub was `expected` to answer; the next attach sends it again either way.
fn put_preferences(instance_id: &str, preferences: &NotificationPreferences, expected: bool) {
    let path = format!("/v1/clients/{instance_id}");
    if let Err(error) = Hub::loopback().send_json(&path, reqwest::Method::PUT, preferences) {
        if expected {
            tracing::warn!(%error, path, "notification preferences not sent");
        } else {
            tracing::debug!(%error, path, "notification preferences wait for the stream");
        }
    }
}

impl Default for JobsStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{HubProblem, JobsStore, Launch, Notifications, reader_path};

    #[test]
    fn a_launch_names_the_problem_only_when_no_hub_can_serve() {
        assert_eq!(
            HubProblem::of_launch(Launch::Missing, None),
            Some(HubProblem::Missing)
        );
        assert_eq!(
            HubProblem::of_launch(Launch::Failed, Some("port 17890 is occupied")),
            Some(HubProblem::Failed("port 17890 is occupied".into()))
        );
        assert_eq!(HubProblem::of_launch(Launch::AlreadyServing, None), None);
        assert_eq!(HubProblem::of_launch(Launch::Spawned, None), None);
    }

    #[test]
    fn a_retry_cuts_the_reconnect_wait_short_once() {
        let store = JobsStore::new();
        let waiting = store.clone();
        let started = Instant::now();
        let waiter = std::thread::spawn(move || waiting.wait_for_retry(Duration::from_secs(30)));
        std::thread::sleep(Duration::from_millis(50));
        store.retry_now();
        assert!(waiter.join().unwrap(), "the retry ended the wait");
        assert!(started.elapsed() < Duration::from_secs(5));
        assert!(
            !store.wait_for_retry(Duration::from_millis(10)),
            "a retry is consumed by the wait it ended"
        );
    }

    #[test]
    fn only_a_delivering_surface_asks_the_hub_for_notifications() {
        assert_eq!(
            reader_path(
                "/v1/stream?surface=windows",
                "client-1",
                Notifications::Deliver
            ),
            "/v1/stream?surface=windows&instanceId=client-1&notifications=true"
        );
        assert_eq!(
            reader_path(
                "/v1/stream?surface=macos",
                "client-1",
                Notifications::DrawOnly
            ),
            "/v1/stream?surface=macos&instanceId=client-1"
        );
    }
}

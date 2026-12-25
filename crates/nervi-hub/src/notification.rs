//! Transition detection, channels, routing and deduplication belong to the hub.
use crate::lifecycle::SurfaceRoster;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// How long a state stands before anyone is told. Agents pass through some
/// for a moment — a turn that ends and goes straight on, an approval answered
/// by a rule — and one gone by then was never news.
pub const SETTLE: Duration = Duration::from_secs(10);
/// The same for an ask that may well go by without the person
/// (`attention.deferrable`): long enough that it did, yet one that stands
/// after all is told.
pub const SETTLE_DEFERRABLE: Duration = Duration::from_secs(5 * 60);

#[derive(Default)]
pub struct Notifications {
    previous: HashMap<(String, String), u64>,
    fired: HashMap<(String, String, u64), Instant>,
    /// Held for want of any executor, so the log says so once, not per frame.
    held: HashSet<(String, String, u64)>,
    /// Since when each state not yet told has stood, without a break.
    standing: HashMap<(String, String, u64), Instant>,
    /// When the next of them will have stood long enough.
    due: Option<Instant>,
    /// The instances each still-standing notification reached. One that
    /// hears only while the person is away (`deliverWhen: away`) and was
    /// passed over because they were here hears it once they leave, while
    /// the job still waits for them.
    reached: HashMap<(String, String, u64), HashSet<String>>,
    sequence: u64,
}

/// The `(instance, connection, sound)` a notification goes to.
type Target = (String, u64, bool);
impl Notifications {
    /// How long until a state now settling is due, if one is: no change
    /// brings a frame for it, so the caller evaluates again then.
    pub fn due_in(&self, now: Instant) -> Option<Duration> {
        self.due.map(|due| due.saturating_duration_since(now))
    }

    pub fn evaluate(&mut self, jobs: &Value, roster: &SurfaceRoster) -> Vec<Value> {
        self.evaluate_frame(jobs, &json!([]), roster)
    }
    pub fn evaluate_frame(
        &mut self,
        jobs: &Value,
        departed: &Value,
        roster: &SurfaceRoster,
    ) -> Vec<Value> {
        self.evaluate_frame_at(jobs, departed, roster, Instant::now())
    }
    pub fn evaluate_frame_at(
        &mut self,
        jobs: &Value,
        departed: &Value,
        roster: &SurfaceRoster,
        now: Instant,
    ) -> Vec<Value> {
        self.fired
            .retain(|_, t| now.duration_since(*t) < Duration::from_secs(120));
        let mut next = HashMap::new();
        let mut held = HashSet::new();
        let mut standing = HashMap::new();
        let mut due: Option<Instant> = None;
        let mut reached = HashMap::new();
        let mut events = Vec::new();
        for job in jobs
            .as_array()
            .into_iter()
            .flatten()
            .chain(departed.as_array().into_iter().flatten())
        {
            let Some(id) = job["id"].as_str() else {
                continue;
            };
            let ask = if job["display"]["ask"] == true && job["lifecycle"] != "ended" {
                match job["attention"]["level"].as_str() {
                    Some("suggested") => 2,
                    Some("required") => 3,
                    Some("urgent") => 4,
                    _ => 0,
                }
            } else {
                0
            };
            let failure = job["outcome"] == "failure" || job["attention"]["reason"] == "failure";
            let unresponsive = job["health"] == "unresponsive";
            let success = job["lifecycle"] == "ended" && job["outcome"] == "success";
            let turn_complete =
                job["lifecycle"] == "active" && job["current"]["type"] == "completed";
            for (kind, rank) in [
                ("ask", ask),
                ("failure", if failure { 3 } else { 0 }),
                ("unresponsive", if unresponsive { 3 } else { 0 }),
                ("longSuccess", if success { 3 } else { 0 }),
                ("turnComplete", if turn_complete { 3 } else { 0 }),
            ] {
                let key = (id.to_owned(), kind.to_owned());
                // Every turn ends the same way, so its start tells two apart:
                // a quick next turn is not the one already announced.
                let occurrence = if kind == "turnComplete" {
                    format!(
                        "{kind}@{}",
                        job["current"]["startedAt"].as_str().unwrap_or("")
                    )
                } else {
                    kind.to_owned()
                };
                let fired = (id.to_owned(), occurrence, rank);
                let previous = self.previous.get(&key).copied().unwrap_or(0);
                if rank < 2 || previous >= rank || self.fired.contains_key(&fired) {
                    next.insert(key, rank);
                    if let Some(mut heard) = self.reached.remove(&fired) {
                        let late: Vec<Target> = roster
                            .targets(job, rank, kind, now)
                            .unwrap_or_default()
                            .into_iter()
                            .filter(|(instance, ..)| {
                                !heard.contains(instance) && roster.hears_when_away(instance)
                            })
                            .collect();
                        heard.extend(late.iter().map(|(instance, ..)| instance.clone()));
                        self.route(job, kind, late, &mut events);
                        reached.insert(fired, heard);
                    }
                    continue;
                }
                let since = self.standing.get(&fired).copied().unwrap_or(now);
                standing.insert(fired.clone(), since);
                // An ended job does not change its mind, and is shown once.
                let deferrable = kind == "ask" && job["attention"]["deferrable"] == true;
                let settles = since
                    + if deferrable {
                        SETTLE_DEFERRABLE
                    } else {
                        SETTLE
                    };
                if job["lifecycle"] != "ended" && now < settles {
                    due = Some(due.map_or(settles, |due| due.min(settles)));
                    if let Some(old) = self.previous.get(&key) {
                        next.insert(key, *old);
                    }
                    continue;
                }
                let Some(targets) = roster.targets(job, rank, kind, now) else {
                    if !self.held.contains(&fired) {
                        tracing::info!(
                            job = id,
                            kind,
                            "notification held: no surface delivers notifications"
                        );
                    }
                    held.insert(fired);
                    // A first executor can still deliver a pending ask.
                    if let Some(old) = self.previous.get(&key) {
                        next.insert(key, *old);
                    }
                    continue;
                };
                standing.remove(&fired);
                self.fired.insert(fired.clone(), now);
                next.insert(key, rank);
                reached.insert(
                    fired,
                    targets
                        .iter()
                        .map(|(instance, ..)| instance.clone())
                        .collect(),
                );
                self.route(job, kind, targets, &mut events);
            }
        }
        self.previous = next;
        self.held = held;
        self.standing = standing;
        self.due = due;
        self.reached = reached;
        events
    }

    /// One event per target for `job`'s `kind`.
    fn route(&mut self, job: &Value, kind: &str, targets: Vec<Target>, events: &mut Vec<Value>) {
        let id = job["id"].as_str().unwrap_or("");
        for (target, connection, sound) in targets {
            self.sequence += 1;
            tracing::info!(
                job = id,
                kind,
                target = target.as_str(),
                "notification routed"
            );
            let name = job["name"].as_str().unwrap_or("Task");
            let title = match kind {
                "failure" => format!("Failed: {name}"),
                "unresponsive" => format!("Unresponsive: {name}"),
                "longSuccess" => format!("Completed: {name}"),
                "turnComplete" => format!("Turn complete: {name}"),
                _ => job["attention"]["title"]
                    .as_str()
                    .unwrap_or("Return to your agent")
                    .to_owned(),
            };
            events.push(json!({"id":format!("n-{}-{}",std::process::id(),self.sequence),"target":target,"connectionId":connection,"jobId":id,"kind":kind,"title":title,
      // The turn's own summary is "Turn complete", already the title.
      "body":if kind=="turnComplete" {""} else {job["attention"]["summary"].as_str().or(job["current"]["summary"].as_str()).unwrap_or("")},"level":if kind=="ask" {job["attention"]["level"].clone()}else{json!("required")},"sound":sound}));
        }
    }
}

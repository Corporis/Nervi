//! Whether the rows are live: Swift's `connectionAvailable`, with its grace.
//!
//! A stream that drops and reattaches within a few seconds is not news.
//! Swift keeps calling the hub available until 8 s have passed since the
//! last frame (`SubjectStore.hubUnavailable`); the preview does the same, from
//! the moment the app saw the snapshot go offline. The app keeps that moment
//! in [`OfflineSince`], so the panel and the menu bar item agree on it.

use std::time::{Duration, Instant};

use gpui::Global;
use nerve_surface_core::store::JobsSnapshot;

/// How long an offline stream still counts as connected.
pub(crate) const GRACE: Duration = Duration::from_secs(8);

/// When the app saw the stream drop; `None` while live. Updated with every
/// snapshot by the composition root.
#[derive(Clone, Copy, Default)]
pub(crate) struct OfflineSince(pub(crate) Option<Instant>);

impl Global for OfflineSince {}

/// Offline for longer than [`GRACE`]: what is shown is the last received
/// status, not live. `None` while offline means the drop time is unknown.
pub(crate) fn lost(snapshot: &JobsSnapshot, offline_since: Option<Instant>, now: Instant) -> bool {
    let in_grace = offline_since.is_some_and(|since| now.duration_since(since) < GRACE);
    snapshot.offline && !in_grace
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Connection {
    /// No frame has arrived from any hub yet.
    Connecting,
    /// Live, or offline for less than [`GRACE`].
    Live,
    /// Offline for longer: what is shown is the last received status.
    Lost,
}

impl Connection {
    /// `offline_since` is [`OfflineSince`]: when the app saw the stream drop.
    pub(super) fn of(
        snapshot: &JobsSnapshot,
        offline_since: Option<Instant>,
        now: Instant,
    ) -> Self {
        if snapshot.hub_instance_id.is_empty() {
            Self::Connecting
        } else if lost(snapshot, offline_since, now) {
            Self::Lost
        } else {
            Self::Live
        }
    }

    pub(super) fn is_live(self) -> bool {
        self == Self::Live
    }
}

/// When the stream went offline, carried across one more snapshot.
pub(crate) fn offline_since(
    previous: Option<Instant>,
    was_offline: bool,
    snapshot: &JobsSnapshot,
    now: Instant,
) -> Option<Instant> {
    match (was_offline, snapshot.offline) {
        (_, false) => None,
        (false, true) => Some(now),
        (true, true) => previous,
    }
}

/// Whether this process has ever shown a job: "Connect your first agent"
/// until it has, "No active conversations" after (Swift's `hasSeenJobs`).
#[derive(Clone, Copy, Default)]
pub(super) struct SeenJobs(pub(super) bool);

impl Global for SeenJobs {}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(hub: &str, offline: bool) -> JobsSnapshot {
        JobsSnapshot {
            hub_instance_id: hub.into(),
            offline,
            ..Default::default()
        }
    }

    #[test]
    fn a_short_drop_stays_live_and_a_long_one_is_lost() {
        let now = Instant::now();
        let down = snapshot("hub", true);
        assert_eq!(
            Connection::of(&snapshot("hub", false), None, now),
            Connection::Live
        );
        assert_eq!(
            Connection::of(&down, Some(now), now + GRACE / 2),
            Connection::Live
        );
        assert_eq!(
            Connection::of(&down, Some(now), now + GRACE),
            Connection::Lost
        );
        assert_eq!(Connection::of(&down, None, now), Connection::Lost);
        assert_eq!(
            Connection::of(&snapshot("", true), None, now),
            Connection::Connecting
        );
        assert_eq!(
            Connection::of(&snapshot("", false), None, now),
            Connection::Connecting
        );
    }

    #[test]
    fn a_hub_that_never_answered_is_lost_after_the_grace_too() {
        let now = Instant::now();
        let never = snapshot("", true);
        assert!(!lost(&never, Some(now), now + GRACE / 2));
        assert!(lost(&never, Some(now), now + GRACE));
        assert!(!lost(&snapshot("", false), None, now));
    }

    #[test]
    fn the_drop_time_is_kept_until_the_stream_returns() {
        let first = Instant::now();
        let later = first + Duration::from_secs(3);
        let down = snapshot("hub", true);
        assert_eq!(offline_since(None, false, &down, first), Some(first));
        assert_eq!(offline_since(Some(first), true, &down, later), Some(first));
        assert_eq!(
            offline_since(Some(first), true, &snapshot("hub", false), later),
            None
        );
    }
}

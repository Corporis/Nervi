//! Whether the rows are live, with a grace period.
//!
//! A stream that drops and reattaches within a few seconds is not news.
//! The hub counts as available until 8 s have passed since the app saw the
//! snapshot go offline. The app keeps that moment
//! in [`OfflineSince`], so the panel and the menu bar item agree on it.

use std::time::{Duration, Instant};

use gpui::Global;
use nervi_surface_core::{
    frame::JobView,
    store::{HubProblem, JobsSnapshot},
    tooltip::{self, Offline},
};
const ATTENTION_SECTION: &str = "attention";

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
    /// No frame has arrived from any hub yet, and the grace has not passed.
    Connecting,
    /// Live, or offline for less than [`GRACE`].
    Live,
    /// Offline for longer, whether or not a hub ever answered: what is
    /// shown, if anything, is the last received status.
    Lost,
}

impl Connection {
    /// `offline_since` is [`OfflineSince`]: when the app saw the stream drop.
    pub(super) fn of(
        snapshot: &JobsSnapshot,
        offline_since: Option<Instant>,
        now: Instant,
    ) -> Self {
        if lost(snapshot, offline_since, now) {
            Self::Lost
        } else if snapshot.hub_instance_id.is_empty() {
            Self::Connecting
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

/// The menu bar item's hover text: how many jobs are active and the first
/// one that needs you, or that the hub is gone once the panel's grace has
/// passed.
pub(crate) fn tray_tooltip(
    snapshot: &JobsSnapshot,
    offline_since: Option<Instant>,
    now: Instant,
) -> String {
    let offline = match (lost(snapshot, offline_since, now), &snapshot.problem) {
        (false, _) => Offline::No,
        (true, Some(HubProblem::Missing)) => Offline::NotInstalled,
        (true, _) => Offline::HubDown,
    };
    tooltip::render(snapshot.summary.total, needs_you(snapshot), offline)
}

/// The first job, in the hub's order, that waits on the user.
pub(crate) fn needs_you(snapshot: &JobsSnapshot) -> Option<&JobView> {
    snapshot
        .jobs
        .iter()
        .filter(|job| !super::list::is_member(job))
        .find(|job| job.extensions.hub.section == ATTENTION_SECTION)
}

/// A tooltip's first line, for the menu's status item.
pub(crate) fn headline(tooltip: &str) -> String {
    tooltip.lines().next().unwrap_or_default().to_owned()
}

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
            Connection::of(&snapshot("", true), Some(now), now + GRACE / 2),
            Connection::Connecting
        );
        assert_eq!(
            Connection::of(&snapshot("", true), Some(now), now + GRACE),
            Connection::Lost,
            "a hub that never answered stops saying Connecting after the grace"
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

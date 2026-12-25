//! Whether the person is at this machine, from what its desktop surface sees.
//!
//! Two OS facts: the screen is locked, and how long since the last keyboard or
//! mouse input. A desktop surface reports them with `PUT /v1/activity`; while
//! none does, the hub reads them itself where it can
//! (`nervi_platform::presence`). The hub alone turns them into "away" for each
//! executor's own threshold (CLAUDE.md invariant 7). Neither, or a report gone
//! stale, is away: nobody is known to be at the machine.
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};

/// A report older than this says nothing about now. The macOS surface
/// reports every 15 seconds.
pub const FRESH_FOR: Duration = Duration::from_secs(90);

/// With no surface's report for this long — two it should have sent — the hub
/// reads for itself.
pub(crate) const SURFACE_SILENT: Duration = Duration::from_secs(30);

/// One report, as the surface sent it.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityReport {
    pub locked: bool,
    /// Seconds since the last input, when the surface looked.
    pub idle_seconds: f64,
}

/// The last report and when it arrived.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Activity {
    report: ActivityReport,
    at: Instant,
}

impl Activity {
    pub(crate) fn new(report: ActivityReport, at: Instant) -> Self {
        Self { report, at }
    }

    /// Away at `now` for a threshold of `away_after` seconds of no input.
    /// Idle time keeps growing between reports.
    pub(crate) fn away(seen: Option<&Self>, away_after: f64, now: Instant) -> bool {
        let Some(seen) = seen else {
            return true;
        };
        let age = now.saturating_duration_since(seen.at);
        if age > FRESH_FOR || seen.report.locked {
            return true;
        }
        seen.report.idle_seconds + age.as_secs_f64() >= away_after
    }

    /// What `/v1/health` shows: the last report and its age.
    pub(crate) fn describe(seen: Option<&Self>, now: Instant) -> Value {
        seen.map_or(Value::Null, |seen| {
            json!({
                "locked": seen.report.locked,
                "idleSeconds": seen.report.idle_seconds,
                "ageSeconds": now.saturating_duration_since(seen.at).as_secs(),
            })
        })
    }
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
    fn nobody_reporting_is_away() {
        assert!(Activity::away(None, 180., Instant::now()));
    }

    #[test]
    fn locked_is_away_and_recent_input_is_present() {
        let now = Instant::now();
        let locked = Activity::new(report(true, 0.), now);
        let typing = Activity::new(report(false, 5.), now);
        assert!(Activity::away(Some(&locked), 180., now));
        assert!(!Activity::away(Some(&typing), 180., now));
    }

    #[test]
    fn idle_time_grows_between_reports() {
        let at = Instant::now();
        let seen = Activity::new(report(false, 150.), at);
        assert!(!Activity::away(
            Some(&seen),
            180.,
            at + Duration::from_secs(10)
        ));
        assert!(Activity::away(
            Some(&seen),
            180.,
            at + Duration::from_secs(40)
        ));
    }

    #[test]
    fn a_stale_report_is_away() {
        let at = Instant::now();
        let seen = Activity::new(report(false, 0.), at);
        let later = at + FRESH_FOR + Duration::from_secs(1);
        assert!(Activity::away(Some(&seen), 3600., later));
    }
}

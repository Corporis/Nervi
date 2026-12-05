//! Job → the text a row prints.
//!
//! Derivations, not layout: what a cell *says*, with no opinion about how wide
//! it is or which characters a terminal counts as one column. A tmux row, a
//! tray tooltip and a panel line all want the same answers here; only one of
//! them has cells to pad.

use time::OffsetDateTime;

use crate::frame::{JobView, Lifecycle, WireTime};

/// Shown when a cell has nothing to print.
pub const MISSING: &str = "-";

/// Activity / attention title.
///
/// Borrowed from the job: every row asks for this on every repaint, and the
/// answer is always a field the job already holds. A busy turn (tool, shell,
/// thinking) keeps its own summary; the ask title waits until that turn ends.
pub fn activity_text(job: &JobView) -> &str {
    &job.extensions.hub.activity
}
pub fn status_label(job: &JobView) -> &str {
    &job.extensions.hub.status_label
}

/// Status words a producer may also put in its activity summary.
///
/// Presentation only — it never decides a status (CLAUDE.md invariant 3). A
/// row that prints its status label beside the activity uses
/// [`detail_activity`] so the same word is not written twice. Rows that
/// print no label (tmux) keep [`activity_text`]: there the summary is the
/// only status word on the row. The Tether web model keeps its own copy.
const STATUS_PHRASES: &[&str] = &[
    "active",
    "actived",
    "turn complete",
    "turn completed",
    "needs you",
    "needs attention",
    "running",
    "completed",
    "waiting",
    "problem",
    "monitor",
    "ready / idle",
    "ready",
    "approval needed",
    "input needed",
    "review needed",
    "decision needed",
];

/// Whether `text` only names a status ("Running", " turn complete ").
///
/// The one check behind every place a row drops a producer's words because
/// the status dot already says them.
pub fn is_status_phrase(text: &str) -> bool {
    let value = text.trim();
    STATUS_PHRASES
        .iter()
        .any(|phrase| value.eq_ignore_ascii_case(phrase))
}

/// The activity summary, or nothing when it only repeats the status label.
pub fn detail_activity(job: &JobView) -> &str {
    let activity = activity_text(job);
    let value = activity.trim();
    let repeats = value.eq_ignore_ascii_case(status_label(job).trim()) || is_status_phrase(value);
    if repeats { "" } else { activity }
}

/// What a cell prints, with [`MISSING`] standing in for nothing at all.
pub fn cell_text(value: &str) -> &str {
    if value.trim().is_empty() {
        MISSING
    } else {
        value
    }
}

/// How long ago the job last said anything.
///
/// One ladder for the sidebar and the popup, so the two cannot drift.
pub fn age_label(now: OffsetDateTime, job: &JobView) -> String {
    job.updated_at.map_or_else(
        || MISSING.to_string(),
        |updated| elapsed_label(now, updated),
    )
}

/// What an elapsed-time column measures from:
/// the end of an ended job, else its start, else its last update.
pub fn elapsed_since(job: &JobView) -> Option<WireTime> {
    let end = job.ended_at.filter(|_| job.lifecycle == Lifecycle::Ended);
    end.or(job.started_at).or(job.updated_at)
}

/// Whole seconds until [`elapsed_label`] for `since` reads differently:
/// every second under a minute, then on each minute, hour or day.
pub fn seconds_until_label_changes(now: OffsetDateTime, since: WireTime) -> i64 {
    let seconds = (now - since.instant()).whole_seconds().max(0);
    let step = match seconds {
        0..=59 => 1,
        60..=3_599 => 60,
        3_600..=86_399 => 3_600,
        _ => 86_400,
    };
    step - seconds % step
}

/// `5s`, `10m`, `3h`, `2d`: the time from `since` to `now`, on one ladder.
///
/// A producer whose clock runs ahead reads as `0s` rather than as a negative
/// age.
pub fn elapsed_label(now: OffsetDateTime, since: WireTime) -> String {
    let seconds = (now - since.instant()).whole_seconds().max(0);
    match seconds {
        0..=59 => format!("{seconds}s"),
        60..=3_599 => format!("{}m", seconds / 60),
        3_600..=86_399 => format!("{}h", seconds / 3_600),
        _ => format!("{}d", seconds / 86_400),
    }
}

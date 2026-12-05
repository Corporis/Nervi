//! The preferences a delivering surface sends the hub.

use crate::frame::AttentionLevel;

/// What a delivering surface tells the hub about its notifications, in the
/// exact shape `PUT /v1/clients/{instance}` reads
/// (`ClientPreferences` in `crates/nerve-hub/src/lifecycle/roster.rs`).
///
/// [`Default`] is the hub's own default for every field, so a surface that
/// sets only what it offers sends the same eligibility as one that leaves
/// the rest out.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationPreferences {
    pub enabled: bool,
    pub failure: bool,
    pub unresponsive: bool,
    pub long_success: bool,
    pub long_success_seconds: f64,
    pub turn_complete: bool,
    pub ask: bool,
    pub urgent: bool,
    /// The lowest Ask level that notifies, as the hub ranks it.
    pub floor: u64,
    pub sound: bool,
    pub dnd_enabled: bool,
    /// Minutes after local midnight.
    pub dnd_start: i64,
    pub dnd_end: i64,
    pub utc_offset_minutes: i64,
    pub muted_producers: Vec<String>,
    pub muted_projects: Vec<String>,
}

/// The hub's floor when a surface does not name one: `suggested`.
const DEFAULT_FLOOR: AttentionLevel = AttentionLevel::Suggested;
/// How long a success must have run before it notifies, in seconds.
const DEFAULT_LONG_SUCCESS_SECONDS: f64 = 300.0;

impl Default for NotificationPreferences {
    fn default() -> Self {
        Self {
            enabled: false,
            failure: false,
            unresponsive: false,
            long_success: false,
            long_success_seconds: DEFAULT_LONG_SUCCESS_SECONDS,
            turn_complete: false,
            ask: true,
            urgent: true,
            floor: level_rank(DEFAULT_FLOOR),
            sound: false,
            dnd_enabled: false,
            dnd_start: 0,
            dnd_end: 0,
            utc_offset_minutes: 0,
            muted_producers: Vec::new(),
            muted_projects: Vec::new(),
        }
    }
}

impl NotificationPreferences {
    /// Notify for Asks at `level` and above; below `suggested` is not an Ask.
    pub fn with_floor(self, level: AttentionLevel) -> Self {
        Self {
            floor: level_rank(level.max(DEFAULT_FLOOR)),
            ..self
        }
    }
}

/// The number the hub compares an Ask's level against.
fn level_rank(level: AttentionLevel) -> u64 {
    match level {
        AttentionLevel::None => 0,
        AttentionLevel::Informational => 1,
        AttentionLevel::Suggested => 2,
        AttentionLevel::Required => 3,
        AttentionLevel::Urgent => 4,
    }
}

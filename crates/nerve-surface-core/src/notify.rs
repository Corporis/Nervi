//! The hub's notify lease, and the preferences a delivering surface sends it.

use serde::Deserialize;
use serde::de::Deserializer;

use crate::frame::AttentionLevel;

/// How the hub is spreading the interrupt channel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotifyPolicy {
    /// Every connected surface that has notifications on may fire.
    ///
    /// Default for a *missing* `notify` object, so a surface talking to an
    /// older hub does not go silent. A present object with a missing or
    /// unknown `policy` is [`Self::Single`] — the hub's own default — so two
    /// surfaces do not both banner.
    All,
    /// Only [`NotifyLease::owner`] may fire.
    #[default]
    Single,
}

/// The lease one SSE frame (or `/v1/health`) carries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotifyLease {
    pub policy: NotifyPolicy,
    pub owner: Option<String>,
    pub surfaces: Vec<String>,
    pub watchers: usize,
}

impl<'de> Deserialize<'de> for NotifyLease {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Raw {
            #[serde(default)]
            policy: Option<String>,
            #[serde(default)]
            owner: Option<String>,
            #[serde(default)]
            surfaces: Vec<String>,
            #[serde(default)]
            watchers: usize,
        }
        let raw = Raw::deserialize(deserializer)?;
        let policy = match raw
            .policy
            .as_deref()
            .map(str::trim)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("all") => NotifyPolicy::All,
            Some("single") => NotifyPolicy::Single,
            // Present object, policy missing or not a spelling we know.
            Some(_) | None => NotifyPolicy::Single,
        };
        Ok(Self {
            policy,
            owner: raw.owner,
            surfaces: raw.surfaces,
            watchers: raw.watchers,
        })
    }
}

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
    pub muted_sources: Vec<String>,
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
            muted_sources: Vec::new(),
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

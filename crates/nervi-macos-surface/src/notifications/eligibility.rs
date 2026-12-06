//! What this surface tells the hub it notifies for, from the shared blob.
//!
//! Notifications are `enabled` when authorized, not paused, and at least
//! one kind is on. Nothing here decides whether a
//! notification fires — the hub does (CLAUDE.md invariant 7).

use nervi_surface_core::notify::NotificationPreferences;
use serde::Deserialize;

/// Defaults for fields the blob does not set.
const DEFAULT_LONG_SUCCESS_SECONDS: f64 = 300.;
const DEFAULT_DND_START: i64 = 22 * 60;
const DEFAULT_DND_END: i64 = 8 * 60;

/// The notification fields of the shared blob.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct NotificationSettings {
    notifications_paused: bool,
    /// A timed pause: notifications resume at this Unix time.
    notifications_paused_until: Option<i64>,
    notify_required: bool,
    notify_urgent: bool,
    notify_failure: bool,
    notify_unresponsive: bool,
    notify_long_success: bool,
    notify_turn_complete: bool,
    notification_sound_enabled: bool,
    long_task_success_threshold_seconds: f64,
    muted_producer_ids: Vec<String>,
    muted_project_ids: Vec<String>,
    dnd_enabled: bool,
    dnd_start_minutes: i64,
    dnd_end_minutes: i64,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            notifications_paused: false,
            notifications_paused_until: None,
            notify_required: true,
            notify_urgent: true,
            notify_failure: true,
            notify_unresponsive: true,
            notify_long_success: true,
            notify_turn_complete: true,
            notification_sound_enabled: true,
            long_task_success_threshold_seconds: DEFAULT_LONG_SUCCESS_SECONDS,
            muted_producer_ids: Vec::new(),
            muted_project_ids: Vec::new(),
            dnd_enabled: false,
            dnd_start_minutes: DEFAULT_DND_START,
            dnd_end_minutes: DEFAULT_DND_END,
        }
    }
}

impl NotificationSettings {
    /// Read the blob's notification fields. No blob is the defaults; a blob
    /// that will not decode is logged and also the defaults.
    pub(crate) fn from_blob(blob: Option<&[u8]>) -> Self {
        let Some(blob) = blob else {
            return Self::default();
        };
        serde_json::from_slice(blob).unwrap_or_else(|error| {
            tracing::error!(%error, "cannot read notification settings; using the defaults");
            Self::default()
        })
    }

    fn any_kind_on(&self) -> bool {
        self.notify_required
            || self.notify_urgent
            || self.notify_failure
            || self.notify_unresponsive
            || self.notify_long_success
            || self.notify_turn_complete
    }

    /// Paused for good, or for a while that has not ended at `now` (Unix
    /// seconds).
    fn paused(&self, now: i64) -> bool {
        self.notifications_paused
            || self
                .notifications_paused_until
                .is_some_and(|until| now < until)
    }

    /// The `PUT /v1/clients/{id}` body for a surface whose OS permission is
    /// `authorized`, in a time zone `utc_offset_minutes` from UTC, at `now`
    /// (Unix seconds).
    pub(crate) fn preferences(
        &self,
        authorized: bool,
        utc_offset_minutes: i64,
        now: i64,
    ) -> NotificationPreferences {
        NotificationPreferences {
            enabled: authorized && !self.paused(now) && self.any_kind_on(),
            failure: self.notify_failure,
            unresponsive: self.notify_unresponsive,
            long_success: self.notify_long_success,
            long_success_seconds: self.long_task_success_threshold_seconds,
            turn_complete: self.notify_turn_complete,
            ask: self.notify_required,
            urgent: self.notify_urgent,
            sound: self.notification_sound_enabled,
            dnd_enabled: self.dnd_enabled,
            dnd_start: self.dnd_start_minutes,
            dnd_end: self.dnd_end_minutes,
            utc_offset_minutes,
            muted_producers: sorted(&self.muted_producer_ids),
            muted_projects: sorted(&self.muted_project_ids),
            ..NotificationPreferences::default()
        }
    }
}

fn sorted(values: &[String]) -> Vec<String> {
    let mut values = values.to_vec();
    values.sort();
    values
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(blob: &str) -> NotificationSettings {
        NotificationSettings::from_blob(Some(blob.as_bytes()))
    }

    #[test]
    fn no_blob_notifies_for_everything_once_authorized() {
        let settings = NotificationSettings::from_blob(None);
        let prefs = settings.preferences(true, 60, 0);
        assert!(prefs.enabled && prefs.ask && prefs.urgent && prefs.failure);
        assert!(prefs.unresponsive && prefs.long_success && prefs.turn_complete && prefs.sound);
        assert_eq!(prefs.long_success_seconds, DEFAULT_LONG_SUCCESS_SECONDS);
        assert_eq!(
            (prefs.dnd_start, prefs.dnd_end),
            (DEFAULT_DND_START, DEFAULT_DND_END)
        );
        assert_eq!(prefs.utc_offset_minutes, 60);
        assert!(
            !settings.preferences(false, 0, 0).enabled,
            "unauthorized must not be eligible"
        );
    }

    #[test]
    fn paused_or_every_kind_off_is_not_eligible() {
        assert!(
            !read(r#"{"notificationsPaused":true}"#)
                .preferences(true, 0, 0)
                .enabled
        );
        let all_off = read(
            r#"{"notifyRequired":false,"notifyUrgent":false,"notifyFailure":false,
                "notifyUnresponsive":false,"notifyLongSuccess":false,"notifyTurnComplete":false}"#,
        );
        assert!(!all_off.preferences(true, 0, 0).enabled);
        let one_on = read(
            r#"{"notifyRequired":false,"notifyUrgent":false,"notifyFailure":false,
                "notifyUnresponsive":false,"notifyLongSuccess":false}"#,
        );
        assert!(one_on.preferences(true, 0, 0).enabled);
    }

    #[test]
    fn a_timed_pause_ends_by_itself() {
        let paused = read(r#"{"notificationsPausedUntil":1000}"#);
        assert!(!paused.preferences(true, 0, 999).enabled);
        assert!(paused.preferences(true, 0, 1000).enabled);
    }

    #[test]
    fn every_field_maps_to_its_hub_name() {
        let prefs = read(
            r#"{"notifyRequired":false,"notificationSoundEnabled":false,
                "longTaskSuccessThresholdSeconds":90,"dndEnabled":true,
                "dndStartMinutes":1260,"dndEndMinutes":420,
                "mutedProducerIds":["codex","claude-code"],"mutedProjectIds":["/b","/a"],
                "ribbonThickness":9}"#,
        )
        .preferences(true, -300, 0);
        assert!(!prefs.ask && !prefs.sound && prefs.dnd_enabled);
        assert_eq!(prefs.long_success_seconds, 90.);
        assert_eq!((prefs.dnd_start, prefs.dnd_end), (1260, 420));
        assert_eq!(prefs.utc_offset_minutes, -300);
        assert_eq!(prefs.muted_producers, ["claude-code", "codex"]);
        assert_eq!(prefs.muted_projects, ["/a", "/b"]);
        assert_eq!(prefs.floor, NotificationPreferences::default().floor);
    }

    #[test]
    fn a_blob_that_will_not_decode_is_the_defaults() {
        assert_eq!(read("not json"), NotificationSettings::default());
        assert_eq!(
            read(r#"{"notifyFailure":"yes"}"#),
            NotificationSettings::default()
        );
    }
}

#[path = "../../nervi-macos-surface/src/notifications/eligibility.rs"]
mod eligibility;
use nervi_windows_surface::platform::aumid::AUMID;
use windows::{
    UI::Notifications::{NotificationSetting, ToastNotificationManager},
    core::HSTRING,
};
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Authorization {
    Allowed,
    Denied,
}
pub(crate) fn authorization(_: &gpui::App) -> Option<Authorization> {
    #[cfg(feature = "snapshot")]
    if crate::snapshot::drawing() {
        return None;
    }
    let setting = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))
        .ok()?
        .Setting()
        .ok()?;
    Some(if setting == NotificationSetting::Enabled {
        Authorization::Allowed
    } else {
        Authorization::Denied
    })
}
pub(crate) fn open_system_settings() {
    let _ = opener::open("ms-settings:notifications");
}
pub(crate) fn preferences(cx: &gpui::App) -> nervi_surface_core::notify::NotificationPreferences {
    let blob = crate::settings_blob::read();
    let settings = eligibility::NotificationSettings::from_blob(blob.as_deref());
    let now = time::OffsetDateTime::now_utc();
    let offset = time::UtcOffset::local_offset_at(now).unwrap_or(time::UtcOffset::UTC);
    let prefs = settings.preferences(
        authorization(cx) == Some(Authorization::Allowed),
        i64::from(offset.whole_minutes()),
        now.unix_timestamp(),
    );
    let floor = blob
        .as_deref()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok())
        .and_then(|v| serde_json::from_value(v.get("toastFloor")?.clone()).ok());
    match floor {
        Some(floor) => prefs.with_floor(floor),
        None => prefs,
    }
}

//! Opening Nerve at login, through `SMAppService.mainApp`.
//!
//! macOS keeps the answer: nothing is stored in the settings blob, and
//! System Settings → General → Login Items changes the same switch. A hub
//! outlives the app (CLAUDE.md invariant 4), but only a running surface
//! starts one, so after a restart nothing is tracked until Nerve opens.
#![allow(unsafe_code)]

use objc2_service_management::{SMAppService, SMAppServiceStatus};

/// Whether Nerve opens at login, as macOS reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoginItem {
    Off,
    On,
    /// Registered, but the user must allow it in Login Items.
    NeedsApproval,
    /// Not an installed app (an unbundled run): it cannot register.
    Unavailable,
}

impl LoginItem {
    fn of(status: SMAppServiceStatus) -> Self {
        match status {
            SMAppServiceStatus::Enabled => Self::On,
            SMAppServiceStatus::RequiresApproval => Self::NeedsApproval,
            SMAppServiceStatus::NotRegistered => Self::Off,
            _ => Self::Unavailable,
        }
    }

    /// What the switch shows: on once the user asked for it.
    pub(crate) fn wanted(self) -> bool {
        matches!(self, Self::On | Self::NeedsApproval)
    }
}

/// The current state.
pub(crate) fn status() -> LoginItem {
    if !bundled() {
        return LoginItem::Unavailable;
    }
    // SAFETY: `mainAppService` and `status` take no arguments and only read
    // this app's registration.
    let status = unsafe { SMAppService::mainAppService().status() };
    LoginItem::of(status)
}

/// Ask macOS to open Nerve at login, or to stop; the error is macOS's own.
pub(crate) fn set(on: bool) -> Result<(), String> {
    if !bundled() {
        return Err("Open at Login needs Nerve.app on macOS 13 or later.".into());
    }
    // SAFETY: as in `status`; registering changes only this app's login item.
    let service = unsafe { SMAppService::mainAppService() };
    // SAFETY: `register`/`unregister` act on the service just obtained.
    let result = unsafe {
        if on {
            service.registerAndReturnError()
        } else {
            service.unregisterAndReturnError()
        }
    };
    result.map_err(|error| error.localizedDescription().to_string())
}

/// Open System Settings → General → Login Items.
pub(crate) fn open_login_items() {
    // SAFETY: a class method with no arguments that opens a settings pane.
    unsafe { SMAppService::openSystemSettingsLoginItems() };
}

/// Only an app bundle can be a login item (`cargo run` has no bundle id),
/// and only on a macOS with `SMAppService` (13 or later): asking for a class
/// that is not there would abort.
fn bundled() -> bool {
    objc2::runtime::AnyClass::get(c"SMAppService").is_some()
        && objc2_foundation::NSBundle::mainBundle()
            .bundleIdentifier()
            .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_shows_what_the_user_asked_for() {
        assert_eq!(LoginItem::of(SMAppServiceStatus::Enabled), LoginItem::On);
        assert_eq!(
            LoginItem::of(SMAppServiceStatus::RequiresApproval),
            LoginItem::NeedsApproval
        );
        assert_eq!(
            LoginItem::of(SMAppServiceStatus::NotRegistered),
            LoginItem::Off
        );
        assert_eq!(
            LoginItem::of(SMAppServiceStatus::NotFound),
            LoginItem::Unavailable
        );
        assert!(LoginItem::NeedsApproval.wanted());
        assert!(!LoginItem::Off.wanted());
    }
}

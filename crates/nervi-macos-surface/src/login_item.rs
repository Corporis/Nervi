//! Opening Nervi at login, through `SMAppService.mainApp`, and the
//! LaunchDaemons it carries, through `SMAppService.daemon`.
//!
//! macOS keeps the answer: nothing is stored in the settings blob, and
//! System Settings → General → Login Items changes the same switch. A hub
//! outlives the app (CLAUDE.md invariant 4), but only a running surface
//! starts one, so after a restart nothing is tracked until Nervi opens.
#![allow(unsafe_code)]

use objc2::rc::Retained;
use objc2_foundation::NSString;
use objc2_service_management::{SMAppService, SMAppServiceStatus};

/// Whether Nervi opens at login, as macOS reports it.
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

/// What registers with `SMAppService`: Nervi itself at login, or a
/// LaunchDaemon it carries in `Contents/Library/LaunchDaemons`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Item {
    App,
    Daemon(&'static str),
}

impl Item {
    fn service(self) -> Retained<SMAppService> {
        match self {
            // SAFETY: a class method with no arguments for this app's own
            // registration.
            Self::App => unsafe { SMAppService::mainAppService() },
            // SAFETY: names a plist this bundle carries; a missing one reads
            // back as `NotFound`, never a crash.
            Self::Daemon(plist) => unsafe {
                SMAppService::daemonServiceWithPlistName(&NSString::from_str(plist))
            },
        }
    }
}

/// The current state.
pub(crate) fn status(item: Item) -> LoginItem {
    if !bundled(item) {
        return LoginItem::Unavailable;
    }
    // SAFETY: `status` only reads the service's registration.
    let status = unsafe { item.service().status() };
    LoginItem::of(status)
}

/// Ask macOS to register the item, or to stop; the error is macOS's own.
pub(crate) fn set(item: Item, on: bool) -> Result<(), String> {
    if !bundled(item) {
        return Err("This needs Nervi.app on macOS 13 or later.".into());
    }
    let service = item.service();
    // SAFETY: `register`/`unregister` act on the service just obtained and
    // change only this app's own registration.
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
fn bundled(item: Item) -> bool {
    let bundle = objc2_foundation::NSBundle::mainBundle();
    objc2::runtime::AnyClass::get(c"SMAppService").is_some()
        && bundle.bundleIdentifier().is_some()
        && match item {
            Item::App => true,
            Item::Daemon(plist) => std::path::Path::new(&bundle.bundlePath().to_string())
                .join("Contents/Library/LaunchDaemons")
                .join(plist)
                .is_file(),
        }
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

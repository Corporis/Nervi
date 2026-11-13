//! Picks up settings changed by Nerve.app or Nerve Settings while this runs.
//!
//! Why a poll of the blob's bytes: `NSUserDefaultsDidChangeNotification`
//! fires only for changes made in this process, and KVO cannot observe the
//! blob because its key, `nerve.settings.v5`, contains dots — KVO reads that
//! as a key path. A read through `NSUserDefaults` is answered from the
//! process cache that cfprefsd keeps current across processes, so comparing
//! bytes is cheap and sees the other writers. The plist file's modification
//! time is not used: cfprefsd writes it lazily.

use std::time::Duration;

use gpui::App;
use objc2_app_kit::NSRunningApplication;
use objc2_foundation::NSString;

use crate::settings_blob;

/// The Settings helper inside this bundle.
pub(crate) const SETTINGS_BUNDLE_ID: &str = "app.nerve.Nerve.Settings";
/// While the helper is open, a slider should move the ribbon live.
const HELPER_OPEN_POLL: Duration = Duration::from_millis(400);
/// Otherwise a change from Nerve.app only has to arrive soon.
const IDLE_POLL: Duration = Duration::from_secs(2);

/// Call `on_change` after every change to the shared blob, forever.
pub(crate) fn watch(cx: &mut App, on_change: fn(&mut App)) {
    cx.spawn(async move |cx| {
        let mut last = settings_blob::read();
        loop {
            cx.background_executor()
                .timer(poll_interval(helper_open()))
                .await;
            let blob = settings_blob::read();
            if blob != last {
                last = blob;
                cx.update(on_change);
            }
        }
    })
    .detach();
}

fn helper_open() -> bool {
    let id = NSString::from_str(SETTINGS_BUNDLE_ID);
    !NSRunningApplication::runningApplicationsWithBundleIdentifier(&id).is_empty()
}

fn poll_interval(helper_open: bool) -> Duration {
    if helper_open {
        HELPER_OPEN_POLL
    } else {
        IDLE_POLL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_poll_fast_only_while_the_helper_is_open() {
        assert!(poll_interval(true) < poll_interval(false));
        assert_eq!(poll_interval(true), HELPER_OPEN_POLL);
    }
}

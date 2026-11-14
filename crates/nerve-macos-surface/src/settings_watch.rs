//! Picks up settings another process changed while this runs — an older
//! Nerve still installed, or `defaults write`. Settings here applies its own
//! writes at once (`app::settings_changed`).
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

use crate::settings_blob;

/// A change from elsewhere only has to arrive soon.
const POLL: Duration = Duration::from_secs(2);

/// Call `on_change` after every change to the shared blob, forever.
pub(crate) fn watch(cx: &mut App, on_change: fn(&mut App)) {
    cx.spawn(async move |cx| {
        let mut last = settings_blob::read();
        loop {
            cx.background_executor().timer(POLL).await;
            let blob = settings_blob::read();
            if blob != last {
                last = blob;
                cx.update(on_change);
            }
        }
    })
    .detach();
}

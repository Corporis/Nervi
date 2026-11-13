//! The shared settings blob, as bytes. The preview reads it and never writes it.
//!
//! Nerve.app and Nerve Settings write it through `SettingsBlob.merged`; this
//! module is the one place here that knows its suite and keys, so the
//! preferences, the notification reader and the change watcher see the same
//! bytes. The preview's own `nerve.gpui.*` overrides live in the same
//! [`suite`] (`crate::preferences`).

use objc2::{AnyThread, rc::Retained};
use objc2_foundation::{NSString, NSUserDefaults};

/// The defaults domain Nerve.app writes as its standard defaults.
const SUITE: &str = "app.nerve.Nerve";
/// Newest first; the first key present is the blob.
const KEYS: [&str; 3] = [
    "nerve.settings.v5",
    "nerve.settings.v4",
    "nerve.settings.v3",
];

/// The shared defaults domain, logged when it cannot be opened.
pub(crate) fn suite() -> Option<Retained<NSUserDefaults>> {
    let suite = NSUserDefaults::initWithSuiteName(
        NSUserDefaults::alloc(),
        Some(&NSString::from_str(SUITE)),
    );
    if suite.is_none() {
        tracing::error!(suite = SUITE, "cannot open the shared settings domain");
    }
    suite
}

/// The blob's bytes, or `None` when no version of it has been written yet.
pub(crate) fn read() -> Option<Vec<u8>> {
    let suite = suite()?;
    KEYS.into_iter()
        .find_map(|key| suite.dataForKey(&NSString::from_str(key)))
        .map(|data| data.to_vec())
}

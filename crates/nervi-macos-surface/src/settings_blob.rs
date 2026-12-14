//! The settings blob: one JSON object in the `app.nervi.Nervi` defaults
//! domain, read by the panel, the ribbon and the notification reader, and
//! written only through [`merge`] — by Settings and by the panel's own size
//! and grouping. This module is the one place that knows its suite and keys.

use objc2::{AnyThread, rc::Retained};
use objc2_foundation::{NSBundle, NSData, NSString, NSUserDefaults};
use serde_json::Value;

/// The defaults domain the blob lives in: the app's own bundle identifier.
#[cfg(not(test))]
const SUITE: &str = "app.nervi.Nervi";
#[cfg(test)]
const SUITE: &str = "app.nervi.Nervi.tests";
/// The blob's key.
const KEY: &str = "nervi.settings.v5";

/// The blob's defaults domain, logged when it cannot be opened.
///
/// Inside `Nervi.app` that is the standard defaults: AppKit refuses a suite
/// named after the app's own bundle identifier. An unbundled `cargo run`
/// opens it by name.
pub(crate) fn suite() -> Option<Retained<NSUserDefaults>> {
    // A snapshot run neither reads nor writes this Mac's settings.
    #[cfg(feature = "snapshot")]
    if crate::snapshot::drawing() {
        return None;
    }
    let bundled = NSBundle::mainBundle()
        .bundleIdentifier()
        .is_some_and(|id| id.to_string() == SUITE);
    if bundled {
        return Some(NSUserDefaults::standardUserDefaults());
    }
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
    suite()?
        .dataForKey(&NSString::from_str(KEY))
        .map(|data| data.to_vec())
}

/// Set `fields` in the blob and keep every other field as it is — including
/// ones this build does not know.
pub(crate) fn merge(fields: impl IntoIterator<Item = (&'static str, Value)>) {
    let Some(suite) = suite() else { return };
    let bytes = match merged(read().as_deref(), fields) {
        Ok(bytes) => bytes,
        Err(error) => {
            tracing::error!(%error, "cannot write the settings blob");
            return;
        }
    };
    let data = NSData::with_bytes(&bytes);
    // SAFETY: `setObject:forKey:` requires a property-list object, and
    // `NSData` is one; the key is a valid `NSString`.
    unsafe { suite.setObject_forKey(Some(&data), &NSString::from_str(KEY)) };
}

/// `stored` with `fields` set: an object, whatever was stored before. A blob
/// that is not an object is replaced, since nothing could read it anyway.
fn merged(
    stored: Option<&[u8]>,
    fields: impl IntoIterator<Item = (&'static str, Value)>,
) -> serde_json::Result<Vec<u8>> {
    let mut object = stored
        .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())
        .and_then(|value| match value {
            Value::Object(object) => Some(object),
            _ => None,
        })
        .unwrap_or_default();
    for (key, value) in fields {
        object.insert(key.to_owned(), value);
    }
    serde_json::to_vec(&Value::Object(object))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_write_keeps_the_fields_it_does_not_set() {
        let stored = br#"{"hideWhenIdle":true,"fromTheFuture":[1,2]}"#;
        let bytes = merged(Some(stored), [("ribbonThickness", json!(9.0))]).unwrap();
        let value: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            value,
            json!({"hideWhenIdle": true, "fromTheFuture": [1, 2], "ribbonThickness": 9.0})
        );
    }

    #[test]
    fn no_blob_or_a_broken_one_starts_an_object() {
        for stored in [None, Some(&b"[1]"[..]), Some(&b"not json"[..])] {
            let bytes = merged(stored, [("dndEnabled", json!(true))]).unwrap();
            assert_eq!(
                serde_json::from_slice::<Value>(&bytes).unwrap(),
                json!({"dndEnabled": true})
            );
        }
    }
}

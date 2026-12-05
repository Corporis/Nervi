//! The blob as Settings reads it: any field by name, with the default the
//! rest of the app uses when it is absent.

use serde_json::{Map, Value};

use crate::settings_blob;

pub(super) struct Stored(Map<String, Value>);

impl Stored {
    pub(super) fn read() -> Self {
        Self::parse(settings_blob::read().as_deref())
    }

    fn parse(bytes: Option<&[u8]>) -> Self {
        let object = bytes
            .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())
            .and_then(|value| match value {
                Value::Object(object) => Some(object),
                _ => None,
            })
            .unwrap_or_default();
        Self(object)
    }

    pub(super) fn flag(&self, key: &str, default: bool) -> bool {
        self.0.get(key).and_then(Value::as_bool).unwrap_or(default)
    }

    /// A whole number, when the blob holds one.
    pub(super) fn number(&self, key: &str) -> Option<i64> {
        self.0.get(key).and_then(Value::as_i64)
    }

    pub(super) fn minutes(&self, key: &str, default: i64) -> i64 {
        self.0.get(key).and_then(Value::as_i64).unwrap_or(default)
    }

    pub(super) fn strings(&self, key: &str) -> Vec<String> {
        self.0
            .get(key)
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The saved status colours, as stored: `{status: {r, g, b}}`.
    pub(super) fn object(&self, key: &str) -> Map<String, Value> {
        self.0
            .get(key)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_and_mistyped_fields_read_as_their_defaults() {
        let stored = Stored::parse(Some(
            br#"{"dndEnabled":true,"notifyFailure":"yes","mutedProducerIds":["a",3]}"#,
        ));
        assert!(stored.flag("dndEnabled", false));
        assert!(stored.flag("notifyFailure", true));
        assert!(!stored.flag("notificationsPaused", false));
        assert_eq!(stored.strings("mutedProducerIds"), ["a"]);
        assert_eq!(stored.minutes("dndStartMinutes", 1320), 1320);
        assert!(Stored::parse(None).object("statusColors").is_empty());
    }
}

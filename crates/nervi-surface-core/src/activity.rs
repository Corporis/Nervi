//! What a desktop surface tells the hub about the person at this machine.

use crate::hub::{Hub, HubError};

/// Two OS facts, in the exact shape `PUT /v1/activity` reads
/// (`ActivityReport` in `crates/nervi-hub/src/lifecycle/activity.rs`). The
/// hub alone decides from them whether the person is away.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityReport {
    pub locked: bool,
    /// Seconds since the last keyboard or mouse input.
    pub idle_seconds: f64,
}

/// `PUT /v1/activity` on `hub`, kept by the caller across reports. Blocks
/// for at most the hub client's request timeout: call it off the UI thread.
pub fn report(hub: &Hub, activity: ActivityReport) -> Result<(), HubError> {
    hub.send_json("/v1/activity", reqwest::Method::PUT, &activity)
}

#[cfg(test)]
mod tests {
    use super::ActivityReport;

    #[test]
    fn the_report_is_the_shape_the_hub_reads() {
        let report = ActivityReport {
            locked: true,
            idle_seconds: 12.5,
        };
        assert_eq!(
            serde_json::to_value(report).unwrap(),
            serde_json::json!({"locked": true, "idleSeconds": 12.5})
        );
    }
}

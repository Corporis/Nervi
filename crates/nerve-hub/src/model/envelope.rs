//! The body producers POST to `/v1/snapshot` and `/v1/events`.
//!
//! Machine identity is the `alias` string and nothing else: any non-empty alias
//! is legal (open ingest, no allow-list). `machineKind` is stored and never
//! read — it exists so producers can report a platform without the hub
//! inventing meaning for it.

use serde::Deserialize;

use super::event::Event;
use super::job::Job;

/// The one body shape both ingest routes accept. Unknown keys are refused,
/// so a bare job or event posted without the envelope is a 400, not a no-op.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Envelope {
    pub alias: Option<String>,
    pub machine_kind: Option<String>,
    pub jobs: Option<Vec<Job>>,
    pub events: Option<Vec<Event>>,
}

impl Envelope {
    /// Read a `POST /v1/snapshot` or `POST /v1/events` body. An empty body is
    /// an empty envelope, which the alias guard then refuses.
    pub fn decode(body: &[u8]) -> Result<Self, serde_json::Error> {
        if body.is_empty() {
            return Ok(Self::default());
        }
        serde_json::from_slice(body)
    }
}

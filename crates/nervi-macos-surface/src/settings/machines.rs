//! The SSH hosts the hub connects to (CLAUDE.md invariant 5): Settings
//! only shows them and asks the hub to change them.

#[cfg(target_os = "macos")]
use std::process::Command;
use std::sync::OnceLock;

use nervi_surface_core::hub::{HttpMethod, Hub};
use serde::Deserialize;
use serde_json::json;

/// One `GET /v1/machines` row.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Machine {
    pub(super) id: String,
    pub(super) host: String,
    pub(super) host_name: Option<String>,
    pub(super) user: Option<String>,
    pub(super) enabled: bool,
    pub(super) auto_connect: bool,
    pub(super) state: Option<String>,
    pub(super) error: Option<String>,
}

/// Where a machine's connection is, as Settings words it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Link {
    Idle,
    Connecting,
    Connected,
    Failed,
}

impl Machine {
    pub(super) fn link(&self) -> Link {
        match self.state.as_deref() {
            Some("connected") => Link::Connected,
            Some("connecting") => Link::Connecting,
            Some("offline") => Link::Failed,
            _ => Link::Idle,
        }
    }

    /// `user@host`, or the host when no user is set.
    pub(super) fn address(&self) -> String {
        let host = self
            .host_name
            .as_deref()
            .filter(|name| !name.is_empty())
            .unwrap_or(&self.host);
        match self.user.as_deref().filter(|user| !user.is_empty()) {
            Some(user) => format!("{user}@{host}"),
            None => host.to_owned(),
        }
    }
}

impl Link {
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Idle => "Not Connected",
            Self::Connecting => "Connecting…",
            Self::Connected => "Connected",
            Self::Failed => "Failed",
        }
    }
}

/// The hub's machines, or why they could not be read.
pub(super) fn list() -> Result<Vec<Machine>, String> {
    let body = Hub::loopback()
        .get("/v1/machines")
        .map_err(|error| error.to_string())?;
    parse(&body)
}

fn parse(body: &str) -> Result<Vec<Machine>, String> {
    serde_json::from_str(body).map_err(|error| error.to_string())
}

/// What `GET /v1/health` says about the hub.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub(crate) struct Health {
    pub(super) version: String,
    #[serde(rename = "protocolVersion")]
    pub(super) protocol: u32,
    pub(super) watchers: usize,
}

/// The hub's health, or why it could not be read.
pub(super) fn health() -> Result<Health, String> {
    let body = Hub::loopback()
        .get("/v1/health")
        .map_err(|error| error.to_string())?;
    serde_json::from_str(&body).map_err(|error| error.to_string())
}

/// Read the hosts in `~/.ssh/config` again.
pub(super) fn discover() -> Result<(), String> {
    post("/v1/machines/discover")
}

/// Turn a host on or off; the hub connects or disconnects it to match.
pub(super) fn set_enabled(machine: &Machine, enabled: bool) -> Result<(), String> {
    Hub::loopback()
        .send_json(
            "/v1/machines",
            HttpMethod::PUT,
            &json!({
                "id": machine.id,
                "host": machine.host,
                "enabled": enabled,
                "autoConnect": machine.auto_connect,
            }),
        )
        .map_err(|error| error.to_string())?;
    if enabled {
        connect(&machine.id)
    } else {
        disconnect(&machine.id)
    }
}

pub(super) fn connect(id: &str) -> Result<(), String> {
    post(&format!("/v1/machines/{id}/connect"))
}

pub(super) fn disconnect(id: &str) -> Result<(), String> {
    post(&format!("/v1/machines/{id}/disconnect"))
}

fn post(path: &str) -> Result<(), String> {
    Hub::loopback()
        .send_json(path, HttpMethod::POST, &json!({}))
        .map_err(|error| error.to_string())
}

/// This Mac's name as Bonjour gives it, else its host name: what local
/// jobs usually report as their alias.
pub(super) fn local_name() -> &'static str {
    // A snapshot names a sample Mac, never this one.
    #[cfg(feature = "snapshot")]
    if crate::snapshot::drawing() {
        return crate::snapshot::THIS_MAC;
    }
    static NAME: OnceLock<String> = OnceLock::new();
    #[cfg(windows)]
    return NAME.get_or_init(|| std::env::var("COMPUTERNAME").unwrap_or_else(|_| "This PC".into()));
    #[cfg(target_os = "macos")]
    NAME.get_or_init(|| {
        let bonjour = Command::new("/usr/sbin/scutil")
            .args(["--get", "LocalHostName"])
            .output()
            .ok()
            .filter(|output| output.status.success())
            .and_then(|output| String::from_utf8(output.stdout).ok())
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty());
        bonjour.unwrap_or_else(|| "This Mac".to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_reads_version_protocol_and_watchers() {
        let health: Health = serde_json::from_str(
            r#"{"ok":true,"service":"nervi","protocolVersion":2,"version":"0.1.0","watchers":3,"notifying":["macos"]}"#,
        )
        .unwrap();
        assert_eq!(
            health,
            Health {
                version: "0.1.0".into(),
                protocol: 2,
                watchers: 3
            }
        );
    }

    #[test]
    fn a_row_reads_its_state_and_address() {
        let rows = parse(
            r#"[{"id":"a","host":"gpu","hostName":"gpu.lab","user":"ada","enabled":true,"state":"connected"},
                {"id":"b","host":"old","state":"offline","error":"Permission denied"}]"#,
        )
        .unwrap();
        assert_eq!(rows[0].link(), Link::Connected);
        assert_eq!(rows[0].address(), "ada@gpu.lab");
        assert_eq!(rows[1].link(), Link::Failed);
        assert_eq!(rows[1].address(), "old");
        assert_eq!(rows[1].error.as_deref(), Some("Permission denied"));
    }
}

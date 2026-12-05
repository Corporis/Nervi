//! Where "Open" goes — the whole decision table, on any OS.

use nerve_surface_core::frame::JobView;
use nerve_surface_core::open::{OpenPlan, Reach, copy_text, landing, log_plan, plan};
use serde_json::json;

const MAC: Reach = Reach {
    terminal_tabs: true,
    ssh_urls: true,
};

fn job(value: serde_json::Value) -> JobView {
    nerve_surface_core::testkit::job(value)
}

fn local(location: serde_json::Value) -> JobView {
    job(json!({ "id": "j", "name": "nerve", "alias": "thinkpad", "location": location }))
}

fn remote(location: serde_json::Value) -> JobView {
    job(json!({
        "id": "j", "name": "nerve", "alias": "buildbox",
        "extensions": { "sshHost": "buildbox" }, "location": location
    }))
}

// ── Local ───────────────────────────────────────────────────────────────────

#[test]
fn a_local_file_url_is_revealed() {
    assert_eq!(
        plan(&local(json!({ "openURL": "file:///C:/work/nerve" }))),
        OpenPlan::Reveal("C:/work/nerve".into())
    );
}

/// The producer's URL is the hook's contract. A surface that rewrites it is
/// guessing at what the editor wanted.
#[test]
fn an_ide_deep_link_is_handed_over_untouched() {
    for url in [
        "vscode://file/C:/work/nerve",
        "cursor://file/Users/me/nerve",
        "vscode-insiders://file/C:/work",
    ] {
        assert_eq!(
            plan(&local(json!({ "openURL": url }))),
            OpenPlan::Shell(url.into()),
            "{url}"
        );
    }
}

#[test]
fn the_breadcrumb_tail_stands_in_when_there_is_neither() {
    let row = local(json!({ "focusHint": "Claude · nerve · session · C:\\work\\nerve" }));
    assert_eq!(plan(&row), OpenPlan::Reveal("C:\\work\\nerve".into()));
}

// ── Another machine ─────────────────────────────────────────────────────────

/// The rule that matters most. `C:\work\nerve` on the build box is very likely
/// also a directory here, and opening the wrong one silently is worse than
/// opening nothing.
#[test]
fn a_remote_path_is_never_opened_locally() {
    for location in [
        json!({ "openURL": "file:///C:/work/nerve" }),
        json!({ "focusHint": "Claude · nerve · session · C:\\work\\nerve" }),
        json!({ "openURL": "file:///Users/me/nerve" }),
    ] {
        match plan(&remote(location.clone())) {
            OpenPlan::Copy { reason, .. } => {
                assert!(reason.contains("another machine"), "{reason}");
            }
            other => panic!("remote {location} planned {other:?}"),
        }
    }
}

/// An IDE deep link is the exception: it carries its own authority, so the
/// editor decides where it lands rather than this surface.
#[test]
fn a_remote_ide_deep_link_still_routes_itself() {
    assert_eq!(
        plan(&remote(json!({ "openURL": "vscode://file/C:/work/nerve" }))),
        OpenPlan::Shell("vscode://file/C:/work/nerve".into())
    );
}

/// Only the hub's `sshHost` makes a job remote. An alias that is not this
/// machine's — a raw hostname, another spelling, none at all — says nothing.
#[test]
fn a_job_the_hub_did_not_reach_over_ssh_is_mine_whatever_its_alias() {
    for alias in ["ThinkPad", "", "buildbox"] {
        let row = job(json!({
            "id": "j", "name": "nerve", "alias": alias,
            "location": { "openURL": "file:///C:/work/nerve" }
        }));
        assert_eq!(
            plan(&row),
            OpenPlan::Reveal("C:/work/nerve".into()),
            "{alias:?}"
        );
    }
}

// ── Invariant 6 ─────────────────────────────────────────────────────────────

/// Nerve never reverse-controls an agent. A job may advertise `approve`,
/// `cancel`, `submit_input` — this surface classifies them and performs none.
#[test]
fn a_job_offering_remote_actions_still_only_gets_opened() {
    let row = job(json!({
        "id": "j", "name": "nerve", "alias": "thinkpad",
        "location": { "openURL": "file:///C:/work/nerve" },
        "actions": [
            { "id": "approve", "title": "Approve", "kind": "approve", "state": "available" },
            { "id": "cancel", "title": "Cancel", "kind": "cancel", "state": "available" }
        ]
    }));
    assert_eq!(plan(&row), OpenPlan::Reveal("C:/work/nerve".into()));
}

// ── Terminal tab and ssh, where the desktop can reach them ──────────────────

fn in_terminal(extensions: serde_json::Value, location: serde_json::Value) -> JobView {
    job(json!({
        "id": "j", "name": "nerve", "extensions": extensions, "location": location
    }))
}

/// The tab the agent runs in comes first; the location stays the fallback.
#[test]
fn a_local_job_lands_on_its_terminal_tab_first() {
    let row = in_terminal(
        json!({ "terminal": { "host": "studio.local", "terminal": "/dev/ttys004" } }),
        json!({ "openURL": "file:///Users/me/nerve" }),
    );
    let landing = landing(&row, MAC);
    assert_eq!(
        landing.terminal.as_ref().map(|tab| tab.device.as_str()),
        Some("/dev/ttys004")
    );
    assert_eq!(landing.ssh, None);
    assert_eq!(landing.fallback, OpenPlan::Reveal("/Users/me/nerve".into()));
    assert_eq!(landing.title(), "Show terminal");
}

/// A terminal that knows its tabs by folder gets the job's workspace too.
#[test]
fn the_terminal_tab_carries_the_workspace_it_started_in() {
    let row = job(json!({
        "id": "j",
        "context": { "workspace": " /Users/me/nerve " },
        "extensions": { "terminal": { "host": "studio", "terminal": "/dev/ttys004" } }
    }));
    let tab = landing(&row, MAC).terminal.unwrap();
    assert_eq!(tab.workspace.as_deref(), Some("/Users/me/nerve"));
    let relative = job(json!({
        "id": "j",
        "context": { "workspace": "nerve" },
        "extensions": { "terminal": { "host": "studio", "terminal": "/dev/ttys004" } }
    }));
    assert_eq!(landing(&relative, MAC).terminal.unwrap().workspace, None);
}

/// The device is interpolated into a script, so only a bare tty path passes.
#[test]
fn anything_but_a_bare_tty_path_is_not_a_terminal() {
    for device in [
        "/dev/ttys",
        "/dev/ttys4\" & quit",
        "/dev/pts/x",
        "/tmp/ttys1",
        "",
    ] {
        let row = in_terminal(
            json!({ "terminal": { "host": "studio", "terminal": device } }),
            json!({}),
        );
        assert_eq!(landing(&row, MAC).terminal, None, "{device:?}");
    }
    let pts = in_terminal(
        json!({ "terminal": { "host": "box", "terminal": "/dev/pts/3" } }),
        json!({}),
    );
    assert_eq!(
        landing(&pts, MAC).terminal.map(|tab| tab.device).as_deref(),
        Some("/dev/pts/3")
    );
}

#[test]
fn a_desktop_that_cannot_focus_tabs_or_open_ssh_gets_the_plain_plan() {
    let row = in_terminal(
        json!({ "sshHost": "gpu", "terminal": { "host": "gpu", "terminal": "/dev/pts/1" } }),
        json!({ "focusHint": "Claude · nerve · /srv/nerve" }),
    );
    let landing = landing(&row, Reach::default());
    assert_eq!((landing.terminal, landing.ssh), (None, None));
    assert_eq!(landing.fallback, plan(&row));
}

/// Another machine's tty means nothing here; the ssh Host is the way there.
#[test]
fn a_remote_job_connects_over_ssh_and_never_focuses_a_local_tab() {
    let row = in_terminal(
        json!({ "sshHost": "Arrhenius", "terminal": { "host": "arrhenius", "terminal": "/dev/pts/3" } }),
        json!({ "focusHint": "Claude · nerve · /home/me/nerve" }),
    );
    let landing = landing(&row, MAC);
    assert_eq!(landing.terminal, None);
    assert_eq!(landing.ssh.as_deref(), Some("ssh://Arrhenius"));
    assert!(matches!(landing.fallback, OpenPlan::Copy { .. }));
    assert_eq!(landing.title(), "Connect to Arrhenius");
}

#[test]
fn a_remote_ide_deep_link_needs_no_ssh() {
    let row = in_terminal(
        json!({ "sshHost": "gpu" }),
        json!({ "openURL": "vscode://vscode-remote/ssh-remote+gpu/srv" }),
    );
    let landing = landing(&row, MAC);
    assert_eq!(landing.ssh, None);
    assert_eq!(landing.title(), "Open on gpu");
}

#[test]
fn a_host_that_is_not_a_plain_name_is_not_put_in_a_url() {
    let row = in_terminal(json!({ "sshHost": "evil host/x" }), json!({}));
    assert_eq!(landing(&row, MAC).ssh, None);
}

#[test]
fn the_button_says_what_the_fallback_does() {
    let cases = [
        (
            json!({ "openURL": "cursor://file/Users/me/nerve" }),
            "Open agent",
        ),
        (
            json!({ "openURL": "file:///Users/me/nerve" }),
            "Open workspace",
        ),
        (
            json!({ "focusHint": "Claude · session 4" }),
            "Copy location",
        ),
    ];
    for (location, title) in cases {
        let row = local(location.clone());
        assert_eq!(landing(&row, MAC).title(), title, "{location}");
    }
}

// ── Log and Copy ────────────────────────────────────────────────────────────

#[test]
fn a_local_log_is_revealed_and_a_remote_one_is_copied() {
    let log = json!({ "logPath": "/tmp/agent.log" });
    assert_eq!(
        log_plan(&local(log.clone())),
        OpenPlan::Reveal("/tmp/agent.log".into())
    );
    match log_plan(&remote(log)) {
        OpenPlan::Copy { text, reason } => {
            assert_eq!(text, "/tmp/agent.log");
            assert!(reason.contains("another machine"), "{reason}");
        }
        other => panic!("remote log planned {other:?}"),
    }
    assert!(matches!(log_plan(&local(json!({}))), OpenPlan::None(_)));
}

#[test]
fn copy_is_the_name_and_the_hubs_activity() {
    let row = job(json!({
        "id": "j", "name": " nerve ",
        "current": { "type": "tool", "summary": "Running tests" }
    }));
    assert_eq!(
        copy_text(&row),
        format!("nerve — {}", row.extensions.hub.activity)
    );
    assert!(!row.extensions.hub.activity.is_empty());
}

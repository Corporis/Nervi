//! Carrying out a row action, with the desktop replaced by a notebook.

use nervi_surface_core::action::{RecordingClipboard, RecordingOpener, RowAction, perform};
use nervi_surface_core::frame::JobView;
use nervi_surface_core::open::Reach;
use serde_json::json;

fn job(value: serde_json::Value) -> JobView {
    nervi_surface_core::testkit::job(value)
}

fn run(row: &JobView, action: RowAction, opener: &RecordingOpener) -> (bool, bool, Vec<String>) {
    let mut clipboard = RecordingClipboard::default();
    let outcome = perform(row, action, opener, &mut clipboard);
    assert!(!outcome.message.is_empty());
    (outcome.succeeded, outcome.opened, clipboard.copied)
}

#[test]
fn a_local_folder_is_opened() {
    let row = job(json!({
        "id": "j", "name": "nervi", "alias": "thinkpad",
        "location": { "openURL": "file:///C:/work/nervi" }
    }));
    let opener = RecordingOpener::default();
    let (succeeded, opened, copied) = run(&row, RowAction::Open, &opener);
    assert!(succeeded && opened);
    assert_eq!(opener.opened(), ["path:C:/work/nervi"]);
    assert!(copied.is_empty(), "it copied instead of opening");
}

/// A path on another machine is very likely also a directory here, and
/// opening the wrong one silently is worse than opening nothing.
#[test]
fn another_machines_path_is_copied_and_never_opened() {
    let row = job(json!({
        "id": "j", "name": "nervi", "alias": "buildbox", "extensions": { "sshHost": "buildbox" },
        "location": { "openURL": "file:///C:/work/nervi" }
    }));
    let opener = RecordingOpener::default();
    let mut clipboard = RecordingClipboard::default();
    let outcome = perform(&row, RowAction::Open, &opener, &mut clipboard);
    assert!(outcome.succeeded);
    assert!(!outcome.opened, "keep the copy explanation visible");
    assert!(opener.opened().is_empty(), "it opened a remote path");
    assert_eq!(clipboard.copied.len(), 1);
    assert!(
        outcome.message.contains("another machine"),
        "{}",
        outcome.message
    );
}

#[test]
fn the_terminal_tab_wins_when_the_desktop_can_focus_it() {
    let row = job(json!({
        "id": "j", "name": "nervi",
        "extensions": { "terminal": { "host": "studio", "terminal": "/dev/ttys004" } },
        "location": { "openURL": "file:///Users/me/nervi" }
    }));
    let opener = RecordingOpener::reaching(Reach {
        terminal_tabs: true,
        ssh_urls: true,
    });
    let (succeeded, opened, _) = run(&row, RowAction::Open, &opener);
    assert!(succeeded && opened);
    assert_eq!(opener.opened(), ["terminal:/dev/ttys004"]);
}

#[test]
fn an_agent_in_a_terminal_is_never_answered_with_its_folder() {
    let row = job(json!({
        "id": "j", "name": "nervi",
        "extensions": { "terminal": { "host": "studio", "terminal": "/dev/ttys004" } },
        "location": { "openURL": "file:///Users/me/nervi" }
    }));
    let opener = RecordingOpener::reaching(Reach {
        terminal_tabs: true,
        ssh_urls: true,
    })
    .without_terminals();
    // Open means "take me to the agent": a folder in Finder is not that.
    let (succeeded, opened, _) = run(&row, RowAction::Open, &opener);
    assert!(!succeeded && !opened);
    assert_eq!(opener.opened(), ["terminal:/dev/ttys004"]);
}

#[test]
fn an_agent_whose_terminal_is_gone_still_follows_a_link_that_routes_itself() {
    let row = job(json!({
        "id": "j", "name": "nervi",
        "extensions": { "terminal": { "host": "studio", "terminal": "/dev/ttys004" } },
        "location": { "openURL": "cursor://file/Users/me/nervi" },
        "context": { "workspace": "/Users/me/nervi" }
    }));
    let opener = RecordingOpener::reaching(Reach {
        terminal_tabs: true,
        ssh_urls: true,
    })
    .without_terminals();
    let (succeeded, opened, _) = run(&row, RowAction::Open, &opener);
    assert!(succeeded && opened);
    assert_eq!(
        opener.opened(),
        ["terminal:/dev/ttys004", "url:cursor://file/Users/me/nervi"]
    );
}

#[test]
fn an_app_link_with_no_app_to_take_it_reveals_the_folder() {
    let row = job(json!({
        "id": "j", "name": "nervi",
        "location": { "openURL": "codex://threads/0199a" },
        "context": { "workspace": "/Users/me/nervi" }
    }));
    let opener = RecordingOpener::default().without_apps();
    let (succeeded, opened, _) = run(&row, RowAction::Open, &opener);
    assert!(succeeded && opened);
    assert_eq!(
        opener.opened(),
        ["url:codex://threads/0199a", "path:/Users/me/nervi"]
    );
}

#[test]
fn a_remote_job_opens_its_ssh_host() {
    let row = job(json!({
        "id": "j", "name": "nervi", "extensions": { "sshHost": "gpu" },
        "location": { "focusHint": "Claude · /srv/nervi" }
    }));
    let opener = RecordingOpener::reaching(Reach {
        terminal_tabs: true,
        ssh_urls: true,
    });
    let (succeeded, opened, copied) = run(&row, RowAction::Open, &opener);
    assert!(succeeded && opened);
    assert_eq!(opener.opened(), ["url:ssh://gpu"]);
    assert!(copied.is_empty());
}

#[test]
fn copy_puts_the_row_on_the_clipboard_and_opens_nothing() {
    let row = job(json!({ "id": "j", "name": "nervi" }));
    let opener = RecordingOpener::default();
    let (succeeded, opened, copied) = run(&row, RowAction::Copy, &opener);
    assert!(succeeded && !opened);
    assert_eq!(copied, ["nervi"]);
    assert!(opener.opened().is_empty());
}

#[test]
fn log_reveals_the_log_file() {
    let row = job(json!({
        "id": "j", "name": "nervi", "location": { "logPath": "/tmp/agent.log" }
    }));
    let opener = RecordingOpener::default();
    let (succeeded, _, _) = run(&row, RowAction::Log, &opener);
    assert!(succeeded);
    assert_eq!(opener.opened(), ["path:/tmp/agent.log"]);
}

// ── Invariant 6 ─────────────────────────────────────────────────────────────

/// Only Open/Focus, Copy and Log are ever performed. Control kinds a job may
/// declare — approve, cancel, reject, submit, anything `custom.*` — map to
/// nothing, whatever their spelling.
#[test]
fn control_kinds_are_never_a_row_action() {
    for kind in [
        "cancel",
        "Cancel",
        " reject ",
        "approve",
        "submit_input",
        "retry",
        "custom.open",
        "custom.cancel",
        "",
        "Focus",
        "open_url",
        "copy",
        "openlogs",
    ] {
        assert_eq!(RowAction::from_kind(kind), None, "{kind:?}");
    }
    for (kind, action) in [
        ("open", RowAction::Open),
        ("focus", RowAction::Open),
        ("copy_summary", RowAction::Copy),
        ("open_logs", RowAction::Log),
    ] {
        assert_eq!(RowAction::from_kind(kind), Some(action), "{kind:?}");
    }
}

/// A job advertising control actions still only gets opened.
#[test]
fn a_job_offering_control_actions_still_only_gets_opened() {
    let row = job(json!({
        "id": "j", "name": "nervi",
        "location": { "openURL": "file:///Users/me/nervi" },
        "actions": [
            { "id": "a", "title": "Approve", "kind": "approve" },
            { "id": "c", "title": "Cancel", "kind": "cancel" },
            { "id": "r", "title": "Reject", "kind": "reject" },
            { "id": "x", "title": "Stop", "kind": "custom.stop" }
        ]
    }));
    let opener = RecordingOpener::default();
    let declared: Vec<_> = row
        .actions
        .iter()
        .filter_map(|action| RowAction::from_kind(&action.kind))
        .collect();
    assert!(declared.is_empty(), "{declared:?}");
    let (_, opened, copied) = run(&row, RowAction::Open, &opener);
    assert!(opened && copied.is_empty());
    assert_eq!(opener.opened(), ["path:/Users/me/nervi"]);
}

//! `nervi-tmux-surface install` — wire this tmux server (TPM / run-shell entry).
//!
//! Replaces `surfaces/tmux/nervi.conf` and the bash that used to grep `list-keys`
//! and `show-hooks`. Every tmux call is an arg array; the command always exits 0.

use crate::tmux::{
    self, PANE_ROLE, SIDEBAR_BOTTOM_HEIGHT, SIDEBAR_POSITION, SIDEBAR_ROLE, SIDEBAR_WIDTH,
};

const AUTO_CREATE: &str = "@nervi_sidebar_auto_create";
const TOGGLE_KEY: &str = "@nervi_sidebar_key";
const CLOSE_KEY: &str = "@nervi_sidebar_close_key";
const SIDEBAR_BIN: &str = "@nervi_sidebar_bin";

const DEFAULTS: [(&str, &str); 6] = [
    (SIDEBAR_WIDTH, "15%"),
    (SIDEBAR_POSITION, "left"),
    (SIDEBAR_BOTTOM_HEIGHT, "20"),
    (AUTO_CREATE, "on"),
    (TOGGLE_KEY, "e"),
    (CLOSE_KEY, "q"),
];

/// Fail-open: a missing helper or a tmux hiccup leaves the server as it was.
pub(crate) fn cmd_install(_args: &[String]) -> i32 {
    let Some(bin) = helper_bin() else {
        return 0;
    };
    let _ = tmux::run_tmux(&["set", "-g", SIDEBAR_BIN, &bin]);
    for (name, value) in DEFAULTS {
        set_default(name, value);
    }

    let key = option(TOGGLE_KEY).unwrap_or_else(|| "e".to_string());
    let close_key = option(CLOSE_KEY).unwrap_or_else(|| "q".to_string());
    bind_run(&key, &toggle_payload(&bin));
    let close = close_binding(&close_key, &bin);
    let _ = tmux::run_tmux(&close.iter().map(String::as_str).collect::<Vec<_>>());

    let new_window = hook_slot("after-new-window");
    if option(AUTO_CREATE).as_deref() == Some("off") {
        let _ = tmux::run_tmux(&["set-hook", "-gu", &new_window]);
    } else {
        let _ = tmux::run_tmux(&["set-hook", "-g", &new_window, AFTER_NEW_WINDOW]);
    }
    let _ = tmux::run_tmux(&["set-hook", "-g", &hook_slot("pane-exited"), PANE_EXITED]);
    0
}

/// Nervi's own place in a hook's array. A plain `set-hook -g name` would
/// replace the user's hook at index 0; a fixed index of its own leaves
/// theirs alone, and setting it again on a re-source replaces only Nervi's.
const HOOK_INDEX: u32 = 87;

fn hook_slot(hook: &str) -> String {
    format!("{hook}[{HOOK_INDEX}]")
}

/// The close key closes a focused sidebar; anywhere else it is tmux's own
/// `display-panes`, the default for `prefix + q`, so binding it takes
/// nothing away.
fn close_binding(key: &str, bin: &str) -> Vec<String> {
    let focused = format!("#{{==:#{{{PANE_ROLE}}},{SIDEBAR_ROLE}}}");
    [
        "bind",
        key,
        "if-shell",
        "-F",
        &focused,
        &format!("run-shell '{}'", close_payload(bin)),
        "display-panes",
    ]
    .map(str::to_owned)
    .to_vec()
}

/// Expand at hook time, not at install time: the helper may move.
const AFTER_NEW_WINDOW: &str = r##"run-shell '"#{@nervi_sidebar_bin}" toggle --create-only "#{window_id}" "#{pane_current_path}"'"##;
const PANE_EXITED: &str = r##"run-shell '"#{@nervi_sidebar_bin}" auto-close "#{window_id}"'"##;

fn helper_bin() -> Option<String> {
    let path = std::env::current_exe().ok()?;
    let path = path.canonicalize().unwrap_or(path);
    if !path.is_file() {
        return None;
    }
    let path = path.to_str()?.to_string();
    (!path.is_empty()).then_some(path)
}

fn option(name: &str) -> Option<String> {
    let value = tmux::run_tmux(&["show-options", "-gqv", name])?;
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_string())
}

fn set_default(name: &str, value: &str) {
    if option(name).is_none() {
        let _ = tmux::run_tmux(&["set", "-g", name, value]);
    }
}

fn bind_run(key: &str, payload: &str) {
    let _ = tmux::run_tmux(&["bind", key, "run-shell", payload]);
}

fn toggle_payload(bin: &str) -> String {
    format!(r##""{bin}" toggle "#{{window_id}}" "#{{pane_current_path}}""##)
}

fn close_payload(bin: &str) -> String {
    format!(r##""{bin}" close "#{{window_id}}""##)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hooks_take_a_slot_of_their_own() {
        assert_eq!(hook_slot("pane-exited"), "pane-exited[87]");
    }

    #[test]
    fn the_close_key_keeps_display_panes_outside_the_sidebar() {
        let binding = close_binding("q", "/bin/nervi-tmux-surface");
        assert_eq!(binding[..4], ["bind", "q", "if-shell", "-F"]);
        assert_eq!(binding[4], "#{==:#{@nervi_pane_role},nervi-sidebar}");
        assert!(binding[5].starts_with("run-shell '\"/bin/nervi-tmux-surface\" close"));
        assert_eq!(binding[6], "display-panes");
    }

    #[test]
    fn toggle_payload_expands_window_and_path_at_keypress() {
        let payload = toggle_payload("/opt/homebrew/bin/nervi-tmux-surface");
        assert!(payload.contains("nervi-tmux-surface"));
        assert!(payload.contains("toggle "));
        assert!(payload.contains("#{window_id}"));
        assert!(payload.contains("#{pane_current_path}"));
        assert!(!payload.contains("##{"));
    }
}

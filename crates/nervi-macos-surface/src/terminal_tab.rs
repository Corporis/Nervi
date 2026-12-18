//! Bringing an agent's terminal tab forward.
//!
//! The app that owns the tty is found first: the nearest running app among
//! the ancestors of the tty's processes. Only that app is asked for the tab —
//! Terminal.app or iTerm2 by the tty, Ghostty (1.3 or later) by its folder —
//! and when it cannot pick the tab (no Automation permission, or an app with
//! no script here, such as an editor's terminal) the app itself is brought
//! forward. Only when no owner is found are the running terminals asked in turn.
//!
//! The script runs in `osascript`, a child of this app, so it can run off
//! the main thread with a time limit, and the Automation prompt still names
//! this app (macOS attributes a child's Apple Events to the app that started
//! it). Row actions call this from a background task: a prompt waiting for
//! the user never stalls the panel. Values reach a script as its `argv`,
//! never spliced into its text.

use std::{
    io::{self, Read},
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

use nervi_surface_core::open::TerminalTab;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplicationActivationOptions, NSApplicationActivationPolicy, NSRunningApplication,
    NSWorkspace,
};

/// How long a script may run: long enough to answer the Automation prompt.
const SCRIPT_LIMIT: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(20);
const OSASCRIPT: &str = "/usr/bin/osascript";

/// What a terminal app finds its tab by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    /// The tty device, exact.
    Device,
    /// The folder it was started in: only when exactly one tab has it.
    Workspace,
}

/// A terminal app, and the script that selects a tab in it; the script
/// prints `true` when it found one.
struct Terminal {
    bundle_id: &'static str,
    key: Key,
    script: &'static str,
}

/// In the order they are asked: a tty names one tab, a folder may not.
const TERMINALS: [Terminal; 3] = [
    Terminal {
        bundle_id: "com.apple.Terminal",
        key: Key::Device,
        script: r#"on run argv
  set wanted to item 1 of argv
  tell application id "com.apple.Terminal"
    repeat with w in windows
      repeat with t in tabs of w
        if tty of t is wanted then
          set selected tab of w to t
          set index of w to 1
          activate
          return true
        end if
      end repeat
    end repeat
  end tell
  return false
end run"#,
    },
    Terminal {
        bundle_id: "com.googlecode.iterm2",
        key: Key::Device,
        script: r#"on run argv
  set wanted to item 1 of argv
  tell application id "com.googlecode.iterm2"
    repeat with w in windows
      repeat with t in tabs of w
        repeat with s in sessions of t
          if tty of s is wanted then
            tell w to select
            tell t to select
            tell s to select
            activate
            return true
          end if
        end repeat
      end repeat
    end repeat
  end tell
  return false
end run"#,
    },
    Terminal {
        bundle_id: "com.mitchellh.ghostty",
        key: Key::Workspace,
        script: r#"on run argv
  set wanted to item 1 of argv
  tell application id "com.mitchellh.ghostty"
    set found to every terminal whose working directory is wanted or working directory is (wanted & "/")
    if (count of found) is not 1 then return false
    focus (item 1 of found)
    activate
  end tell
  return true
end run"#,
    },
];

/// How far up a process's parents the owning app is looked for.
const MAX_ANCESTORS: usize = 64;
const PS: &str = "/bin/ps";

/// `true` when the agent's terminal — its tab, or at least its app — came
/// forward.
pub(crate) fn focus(tab: &TerminalTab) -> bool {
    if let Some(app) = owner(&tab.device) {
        let id = app
            .bundleIdentifier()
            .map(|id| id.to_string())
            .unwrap_or_default();
        if let Some(terminal) = TERMINALS.iter().find(|terminal| terminal.bundle_id == id)
            && select(terminal, tab)
        {
            return true;
        }
        let activated = app.activateWithOptions(NSApplicationActivationOptions::empty());
        tracing::info!(
            app = id,
            activated,
            device = tab.device,
            "brought the agent's app forward"
        );
        return activated;
    }
    let running = running_bundle_ids();
    TERMINALS
        .iter()
        // Only a running app: naming one that is not installed makes
        // AppleScript ask the user where it is.
        .filter(|terminal| running.iter().any(|id| id == terminal.bundle_id))
        .any(|terminal| select(terminal, tab))
}

fn select(terminal: &Terminal, tab: &TerminalTab) -> bool {
    match terminal.key {
        Key::Device => run(terminal, &tab.device),
        Key::Workspace => tab
            .workspace
            .as_deref()
            .is_some_and(|workspace| run(terminal, workspace)),
    }
}

/// The running app that owns `device`, a `/dev/ttys004`.
fn owner(device: &str) -> Option<Retained<NSRunningApplication>> {
    let output = Command::new(PS)
        .args(["-A", "-o", "pid=,ppid=,tty="])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let table = processes(&String::from_utf8_lossy(&output.stdout));
    // A Dock app, not one of its helpers (an editor's `Code Helper`, say):
    // only the app itself comes forward when activated.
    let app = |pid: i32| {
        NSRunningApplication::runningApplicationWithProcessIdentifier(pid).filter(|app| {
            app.bundleIdentifier().is_some()
                && app.activationPolicy() == NSApplicationActivationPolicy::Regular
        })
    };
    owning_pid(&table, device, |pid| app(pid).is_some()).and_then(app)
}

/// `ps -o pid=,ppid=,tty=` as `(pid, ppid, tty)`.
fn processes(listing: &str) -> Vec<(i32, i32, String)> {
    listing
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pid = fields.next()?.parse().ok()?;
            let ppid = fields.next()?.parse().ok()?;
            Some((pid, ppid, fields.next()?.to_owned()))
        })
        .collect()
}

/// The nearest ancestor of a process on `device` for which `is_app` holds.
fn owning_pid(
    table: &[(i32, i32, String)],
    device: &str,
    is_app: impl Fn(i32) -> bool,
) -> Option<i32> {
    let tty = device.strip_prefix("/dev/")?;
    let parent = |pid: i32| table.iter().find(|row| row.0 == pid).map(|row| row.1);
    table.iter().filter(|row| row.2 == tty).find_map(|row| {
        let mut pid = row.1;
        for _ in 0..MAX_ANCESTORS {
            if pid <= 1 {
                return None;
            }
            if is_app(pid) {
                return Some(pid);
            }
            pid = parent(pid)?;
        }
        None
    })
}

fn run(terminal: &Terminal, wanted: &str) -> bool {
    let child = Command::new(OSASCRIPT)
        .args(["-e", terminal.script, wanted])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            tracing::error!(%error, "cannot run osascript");
            return false;
        }
    };
    let status = match wait_within(&mut child, SCRIPT_LIMIT) {
        Ok(Some(status)) => status,
        Ok(None) => {
            tracing::warn!(
                app = terminal.bundle_id,
                "the terminal did not answer in time"
            );
            return false;
        }
        Err(error) => {
            tracing::error!(%error, "cannot wait for osascript");
            return false;
        }
    };
    let mut out = String::new();
    let mut err = String::new();
    // An unreadable pipe reads as nothing: the status decides.
    if let Some(mut stdout) = child.stdout.take() {
        let _ = stdout.read_to_string(&mut out);
    }
    if let Some(mut stderr) = child.stderr.take() {
        let _ = stderr.read_to_string(&mut err);
    }
    if !status.success() {
        tracing::warn!(
            app = terminal.bundle_id,
            error = err.trim(),
            "the terminal did not select the tab"
        );
        return false;
    }
    let found = out.trim() == "true";
    if !found {
        tracing::info!(app = terminal.bundle_id, "the terminal has no tab for it");
    }
    found
}

/// Wait for `child` at most `limit`. Past it the child is killed and reaped,
/// and the answer is `None`: an Automation prompt nobody answers does not
/// hold a thread for longer.
fn wait_within(child: &mut Child, limit: Duration) -> io::Result<Option<ExitStatus>> {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if Instant::now() >= deadline {
            // Already exited is as good as killed.
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
        thread::sleep(POLL);
    }
}

/// The bundle ids of every running app.
fn running_bundle_ids() -> Vec<String> {
    NSWorkspace::sharedWorkspace()
        .runningApplications()
        .iter()
        .filter_map(|app| app.bundleIdentifier().map(|id| id.to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_script_names_its_app_by_id_and_reads_its_argument() {
        for terminal in &TERMINALS {
            assert!(terminal.script.contains(terminal.bundle_id));
            assert!(terminal.script.starts_with("on run argv"));
            assert!(terminal.script.contains("item 1 of argv"));
        }
    }

    /// Acceptance 7 of goal.md: a terminal that never answers (its
    /// Automation prompt left open) is given up on at the limit, and its
    /// script does not live on.
    #[test]
    fn a_script_that_never_answers_is_stopped_at_the_limit() {
        let mut child = Command::new("/bin/sleep").arg("30").spawn().unwrap();
        let started = Instant::now();

        let status = wait_within(&mut child, Duration::from_millis(200)).unwrap();

        assert!(status.is_none());
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(child.try_wait().unwrap().is_some(), "the script lives on");
    }

    #[test]
    fn a_script_that_answers_in_time_is_waited_for() {
        let mut child = Command::new("/usr/bin/true").spawn().unwrap();
        let status = wait_within(&mut child, Duration::from_secs(5)).unwrap();
        assert!(status.is_some_and(|status| status.success()));
    }

    /// Terminal.app's tab: `login` on the tty, whose parent is the app.
    #[test]
    fn the_app_owning_a_tty_is_its_nearest_app_ancestor() {
        let table = processes(
            "    1     0 ??\n 7233     1 ??\n32866  7233 ttys003\n32867 32866 ttys003\n91425 32867 ttys003\n",
        );
        assert_eq!(
            owning_pid(&table, "/dev/ttys003", |pid| pid == 7233),
            Some(7233)
        );
        assert_eq!(owning_pid(&table, "/dev/ttys009", |pid| pid == 7233), None);
        // A tty whose processes descend from no app (a tmux server's pane).
        assert_eq!(owning_pid(&table, "/dev/ttys003", |_| false), None);
    }

    #[test]
    fn a_tty_is_asked_before_a_folder() {
        let first_folder = TERMINALS
            .iter()
            .position(|terminal| terminal.key == Key::Workspace)
            .unwrap();
        assert!(
            TERMINALS[..first_folder]
                .iter()
                .all(|terminal| terminal.key == Key::Device)
        );
    }

    /// The script of every terminal installed here compiles against its
    /// dictionary. `osacompile` sends nothing to the app; one that is not
    /// installed is skipped, since naming it would ask where it is.
    #[test]
    fn every_installed_terminal_s_script_compiles() {
        let workspace = NSWorkspace::sharedWorkspace();
        let dir = std::env::temp_dir().join(format!("nervi-terminal-tab-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for terminal in &TERMINALS {
            let id = objc2_foundation::NSString::from_str(terminal.bundle_id);
            if workspace
                .URLForApplicationWithBundleIdentifier(&id)
                .is_none()
            {
                continue;
            }
            let output = Command::new("/usr/bin/osacompile")
                .arg("-o")
                .arg(dir.join(format!("{}.scpt", terminal.bundle_id)))
                .args(["-e", terminal.script])
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}: {}",
                terminal.bundle_id,
                String::from_utf8_lossy(&output.stderr)
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

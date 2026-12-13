//! What a surface may do about a job, and doing it through a desktop port.
//!
//! Which is very little, on purpose. CLAUDE.md invariant 6: Nervi never
//! reverse-controls an agent. There is no approve, no cancel, no submit — a
//! job's `actions` list is something to *classify*, never to perform. The
//! whole verb list is [`RowAction`]: take me there, copy it, show its log.

use std::path::Path;

use crate::frame::JobView;
use crate::open::{OpenPlan, Reach, TerminalTab, copy_text, landing, log_plan};

/// The only things a row does. Every one is local.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowAction {
    /// Open / Focus: the agent's terminal tab, editor or workspace.
    Open,
    /// Put `"{name} — {activity}"` on the clipboard.
    Copy,
    /// Show the job's log file.
    Log,
}

impl RowAction {
    /// The row action a declared job action kind stands for, if any.
    ///
    /// Exact match: kinds are protocol constants (`open`, `focus`,
    /// `copy_summary`, `open_logs`). `cancel`, `reject`, `approve`,
    /// `submit_input`, every `custom.*` and anything unknown map to `None`: a
    /// surface never acts on them.
    pub fn from_kind(kind: &str) -> Option<Self> {
        match kind {
            "open" | "focus" => Some(Self::Open),
            "copy_summary" => Some(Self::Copy),
            "open_logs" => Some(Self::Log),
            _ => None,
        }
    }
}

/// What happened, in words the surface can show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub message: String,
    pub succeeded: bool,
    /// A successful navigation dismisses the panel; a copy keeps its
    /// explanation visible.
    pub opened: bool,
}

/// Somewhere a target can be opened. A trait so the whole decision table can
/// be driven in a test without opening anything.
pub trait ShellOpener {
    /// A URL whose app resolves it, such as `vscode://file/C:/work`.
    fn open_url(&self, url: &str) -> bool;
    /// Show a path in the file manager: open a directory, select a file.
    fn open_path(&self, path: &Path) -> bool;
    /// What else this desktop can reach. Nothing, unless it says so.
    fn reach(&self) -> Reach {
        Reach::default()
    }
    /// Bring `tab` forward; `false` when none is open.
    /// Only called when [`Self::reach`] offers terminal tabs.
    fn focus_terminal(&self, _tab: &TerminalTab) -> bool {
        false
    }
}

/// A clipboard. A trait so a copy can be asserted rather than performed.
pub trait Clipboard {
    fn set_text(&mut self, text: &str) -> bool;
}

const COPY_FAILED: &str = "Could not reach the clipboard";
const NO_TERMINAL: &str = "Could not find the agent's terminal";

/// Carry out `action` for `job`.
///
/// The plan is chosen without touching the OS and executed without deciding
/// anything, so the interesting half stays testable and this half stays dumb.
pub fn perform(
    job: &JobView,
    action: RowAction,
    opener: &dyn ShellOpener,
    clipboard: &mut dyn Clipboard,
) -> Outcome {
    match action {
        RowAction::Open => open(job, opener, clipboard),
        RowAction::Copy => {
            let copied = clipboard.set_text(&copy_text(job));
            outcome(copied, if copied { "Copied" } else { COPY_FAILED }, false)
        }
        RowAction::Log => execute(log_plan(job), "Could not show that log", opener, clipboard),
    }
}

fn open(job: &JobView, opener: &dyn ShellOpener, clipboard: &mut dyn Clipboard) -> Outcome {
    let landing = landing(job, opener.reach());
    // An agent in a terminal is reached there, or by a link that routes
    // itself to it — never by its folder in the file manager, which is not
    // the agent, and opening it reads as success.
    if let Some(tab) = &landing.terminal {
        if opener.focus_terminal(tab) {
            return outcome(true, "Opened terminal", true);
        }
        return match landing.fallback {
            OpenPlan::Shell(url) => navigation(opener.open_url(&url), NO_TERMINAL),
            _ => outcome(false, NO_TERMINAL, false),
        };
    }
    if let Some(url) = &landing.ssh
        && opener.open_url(url)
    {
        return outcome(true, "Opened ssh", true);
    }
    match (landing.fallback, landing.folder) {
        // No app took the link: the job's folder is still somewhere to go.
        (OpenPlan::Shell(url), Some(folder)) if !opener.open_url(&url) => {
            navigation(opener.open_path(Path::new(&folder)), "Nothing opened it")
        }
        (OpenPlan::Shell(_), Some(_)) => navigation(true, ""),
        (plan, _) => execute(plan, "Could not open that folder", opener, clipboard),
    }
}

fn execute(
    plan: OpenPlan,
    reveal_failed: &str,
    opener: &dyn ShellOpener,
    clipboard: &mut dyn Clipboard,
) -> Outcome {
    match plan {
        OpenPlan::Shell(url) => navigation(opener.open_url(&url), "Nothing opened it"),
        OpenPlan::Reveal(path) => navigation(opener.open_path(Path::new(&path)), reveal_failed),
        OpenPlan::Copy { text, reason } => {
            let copied = clipboard.set_text(&text);
            let message = if copied {
                format!("Copied — {reason}")
            } else {
                COPY_FAILED.to_string()
            };
            outcome(copied, &message, false)
        }
        OpenPlan::None(reason) => outcome(false, reason, false),
    }
}

fn navigation(ok: bool, failure: &str) -> Outcome {
    outcome(ok, if ok { "Opened" } else { failure }, ok)
}

fn outcome(succeeded: bool, message: &str, opened: bool) -> Outcome {
    Outcome {
        message: message.to_string(),
        succeeded,
        opened,
    }
}

/// Records instead of opening. `reaching` widens what it claims to reach.
#[cfg(feature = "testkit")]
#[derive(Debug, Default)]
pub struct RecordingOpener {
    opened: std::cell::RefCell<Vec<String>>,
    reach: Reach,
    no_terminals: bool,
    no_apps: bool,
}

#[cfg(feature = "testkit")]
impl RecordingOpener {
    pub fn reaching(reach: Reach) -> Self {
        Self {
            reach,
            ..Self::default()
        }
    }

    /// Every terminal tab it is asked for has been closed.
    pub fn without_terminals(self) -> Self {
        Self {
            no_terminals: true,
            ..self
        }
    }

    /// No app is installed for any URL it is handed.
    pub fn without_apps(self) -> Self {
        Self {
            no_apps: true,
            ..self
        }
    }

    /// What it was asked to open, in order: `url:`, `path:`, `terminal:`.
    pub fn opened(&self) -> Vec<String> {
        self.opened.borrow().clone()
    }

    fn record(&self, entry: String) {
        self.opened.borrow_mut().push(entry);
    }
}

#[cfg(feature = "testkit")]
impl ShellOpener for RecordingOpener {
    fn open_url(&self, url: &str) -> bool {
        self.record(format!("url:{url}"));
        !self.no_apps
    }

    fn open_path(&self, path: &Path) -> bool {
        self.record(format!("path:{}", path.display()));
        true
    }

    fn reach(&self) -> Reach {
        self.reach
    }

    fn focus_terminal(&self, tab: &TerminalTab) -> bool {
        self.record(format!("terminal:{}", tab.device));
        !self.no_terminals
    }
}

/// Remembers instead of copying.
#[cfg(feature = "testkit")]
#[derive(Debug, Default)]
pub struct RecordingClipboard {
    pub copied: Vec<String>,
}

#[cfg(feature = "testkit")]
impl Clipboard for RecordingClipboard {
    fn set_text(&mut self, text: &str) -> bool {
        self.copied.push(text.to_string());
        true
    }
}

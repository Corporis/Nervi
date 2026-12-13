//! Deciding where "Open" goes, before anything is opened.
//!
//! Pure functions, so the whole decision table is a test rather than a thing
//! discovered by clicking. The two rules worth stating out loud:
//!
//! - **A path belonging to another machine is never handed to the local
//!   shell.** `C:\work\nervi` on a colleague's laptop is very likely also a
//!   directory here, and opening the wrong one silently is worse than opening
//!   nothing. An IDE deep link is the exception because it routes itself.
//! - **The URL a producer emitted is never rewritten.** `vscode://file/C:/…`
//!   is the hook's contract; a surface that "fixes" it is guessing.
//!
//! What a desktop can reach beyond URLs and paths — a terminal tab by its tty,
//! an `ssh://` URL — is a [`Reach`]; a [`Landing`] lists what to try in order.

use nervi_platform::path;

use crate::display::activity_text;
use crate::frame::JobView;
use crate::jobpath::{is_ide_deep_link, path_from_focus_hint, workspace_path_from_url};
use crate::machine::ssh_host;

/// What the surface should do when the human asks to be taken to a job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenPlan {
    /// Hand this to the shell as-is — an IDE deep link, or a URL whose app
    /// resolves it. Never a `file://` URL for another machine.
    Shell(String),
    /// Show this path in the file manager: a directory opens, a file is
    /// selected in its folder.
    Reveal(String),
    /// Nothing local can get there; put it on the clipboard and say why.
    Copy { text: String, reason: &'static str },
    /// The job named no location at all.
    None(&'static str),
}

const REMOTE: &str = "that job is on another machine";
const REMOTE_LOG: &str = "that log is on another machine";

/// Decide, given the job. Which machine it is on is the hub's word
/// ([`ssh_host`]), so every row of the table is a unit test and not a
/// hostname.
pub fn plan(job: &JobView) -> OpenPlan {
    let open_url = location_field(job, |location| location.open_url.as_deref());
    let hint = location_field(job, |location| location.focus_hint.as_deref());
    if ssh_host(job).is_some() {
        return plan_remote(open_url, hint);
    }
    if let Some(plan) = open_url.and_then(plan_url) {
        return plan;
    }
    if let Some(workspace) = job
        .context
        .workspace
        .as_deref()
        .map(str::trim)
        .filter(|workspace| path::is_absolute(workspace))
    {
        return OpenPlan::Reveal(workspace.to_string());
    }
    match hint {
        Some(hint) => match path_from_focus_hint(Some(hint)) {
            Some(path) => OpenPlan::Reveal(path.to_string_lossy().into_owned()),
            None => OpenPlan::Copy {
                text: hint.to_string(),
                reason: "the job named no path to open",
            },
        },
        None => OpenPlan::None("no open target"),
    }
}

/// An IDE deep link carries its own remote authority, so the editor decides
/// where it lands. Anything else is a path here that means something there.
fn plan_remote(open_url: Option<&str>, hint: Option<&str>) -> OpenPlan {
    if let Some(url) = open_url.filter(|url| is_ide_deep_link(url)) {
        return OpenPlan::Shell(url.to_string());
    }
    match hint.or(open_url) {
        Some(text) => OpenPlan::Copy {
            text: text.to_string(),
            reason: REMOTE,
        },
        None => OpenPlan::None("no location, and the job is on another machine"),
    }
}

/// A local job's `openURL`, or `None` to keep looking.
fn plan_url(url: &str) -> Option<OpenPlan> {
    if is_ide_deep_link(url) {
        return Some(OpenPlan::Shell(url.to_string()));
    }
    if let Some(local) = workspace_path_from_url(url) {
        return Some(OpenPlan::Reveal(local.to_string_lossy().into_owned()));
    }
    // A scheme we do not model — let the shell try rather than refuse.
    (!url.starts_with("file://")).then(|| OpenPlan::Shell(url.to_string()))
}

/// Where the job's log is shown: revealed here, copied for another machine.
pub fn log_plan(job: &JobView) -> OpenPlan {
    match location_field(job, |location| location.log_path.as_deref()) {
        None => OpenPlan::None("the job named no log"),
        Some(path) if ssh_host(job).is_some() => OpenPlan::Copy {
            text: path.to_string(),
            reason: REMOTE_LOG,
        },
        Some(path) => OpenPlan::Reveal(path.to_string()),
    }
}

/// `"{name} — {summary}"`, the one thing Copy puts on the clipboard.
pub fn copy_text(job: &JobView) -> String {
    let summary = activity_text(job).trim();
    let name = job.name.trim();
    if summary.is_empty() {
        name.to_string()
    } else {
        format!("{name} — {summary}")
    }
}

/// What a desktop can reach besides URLs and paths.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reach {
    /// It can bring a terminal tab forward by its tty device.
    pub terminal_tabs: bool,
    /// An `ssh://host` URL opens a terminal there.
    pub ssh_urls: bool,
}

/// The terminal tab a local agent runs in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalTab {
    /// Its tty, a bare `/dev/ttys004` or `/dev/pts/3`.
    pub device: String,
    /// The folder it was started in, for a terminal app that knows its tabs
    /// by folder rather than by tty.
    pub workspace: Option<String>,
}

/// What Open tries. A local agent's terminal tab, when it has one, is the
/// only place it goes: its folder is not the agent. Otherwise the ssh Host,
/// then [`Self::fallback`], which always says what happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landing {
    /// The local terminal tab the agent runs in.
    pub terminal: Option<TerminalTab>,
    /// `ssh://{host}` for a job on another machine.
    pub ssh: Option<String>,
    pub fallback: OpenPlan,
    /// A local job's folder, revealed when a [`OpenPlan::Shell`] fallback
    /// finds no app for its URL — an app's own link with the app not here.
    pub folder: Option<String>,
    host: Option<String>,
}

/// Plan Open for a desktop with `reach`.
pub fn landing(job: &JobView, reach: Reach) -> Landing {
    let host = ssh_host(job);
    let fallback = plan(job);
    let terminal = (reach.terminal_tabs && host.is_none())
        .then(|| terminal_device(job))
        .flatten();
    let ssh = host
        .filter(|_| reach.ssh_urls && !matches!(fallback, OpenPlan::Shell(_)))
        .filter(|host| is_plain_host(host))
        .map(|host| format!("ssh://{host}"));
    let workspace = job
        .context
        .workspace
        .as_deref()
        .map(str::trim)
        .filter(|workspace| path::is_absolute(workspace))
        .map(str::to_string);
    Landing {
        folder: workspace.clone().filter(|_| host.is_none()),
        terminal: terminal.map(|device| TerminalTab {
            device: device.to_string(),
            workspace,
        }),
        ssh,
        fallback,
        host: host.map(str::to_string),
    }
}

impl Landing {
    /// The Open button's words: a job on another machine says so, because
    /// opening a terminal there is a bigger thing than revealing a folder.
    pub fn title(&self) -> String {
        if let Some(host) = &self.host {
            return match (&self.fallback, &self.ssh) {
                (OpenPlan::Shell(_), _) => format!("Open on {host}"),
                (_, Some(_)) => format!("Connect to {host}"),
                _ => "Copy location".to_string(),
            };
        }
        if self.terminal.is_some() {
            return "Show terminal".to_string();
        }
        match self.fallback {
            OpenPlan::Shell(_) => "Open agent",
            OpenPlan::Reveal(_) => "Open workspace",
            OpenPlan::Copy { .. } | OpenPlan::None(_) => "Copy location",
        }
        .to_string()
    }
}

/// `extensions.terminal.terminal`, only when it is a bare tty path: a
/// surface interpolates it into a script.
fn terminal_device(job: &JobView) -> Option<&str> {
    let target = job.extensions.terminal.as_ref()?;
    let device = target.terminal.trim();
    let digits = |rest: &str| !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit());
    let is_tty = device.strip_prefix("/dev/ttys").is_some_and(digits)
        || device.strip_prefix("/dev/pts/").is_some_and(digits);
    (is_tty && !target.host.trim().is_empty()).then_some(device)
}

/// An ssh config Host that can stand in a URL's authority unescaped.
fn is_plain_host(host: &str) -> bool {
    host.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

fn location_field<'a>(
    job: &'a JobView,
    field: impl Fn(&'a crate::frame::LocationInfo) -> Option<&'a str>,
) -> Option<&'a str> {
    job.location
        .as_ref()
        .and_then(field)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

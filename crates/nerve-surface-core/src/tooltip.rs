//! The hover text behind the menu bar icon: how many jobs are active, as
//! Swift's `MenuBarRibbonLabel` said, or that the hub is offline and what was
//! last seen; then the one job most worth returning to.
//!
//! The budget is 127 UTF-16 code units, the most a tray tooltip may carry
//! anywhere (`Shell_NotifyIcon`'s `szTip`), so a long job name never makes a
//! long tooltip. It is counted in code units, not characters and not bytes: a
//! job named `项目` or an emoji costs 2 units per character. The second line is
//! dropped before the first is ever shortened.

use crate::display::activity_text;
use crate::frame::JobView;

/// Usable code units, after reserving one for the NUL.
pub const MAX_UTF16_UNITS: usize = 127;

/// Why the surface has nothing live to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offline {
    /// The hub is running and answering; this is the truth.
    No,
    /// Nothing answered on the port, but a hub binary exists to start.
    HubDown,
    /// No hub binary anywhere — the user has not finished installing.
    NotInstalled,
}

/// `3 active jobs`: the hub summary's total.
fn active_text(total: usize) -> String {
    if total == 1 {
        "1 active job".to_string()
    } else {
        format!("{total} active jobs")
    }
}

/// Build the tooltip, guaranteed to fit.
pub fn render(active: usize, top: Option<&JobView>, offline: Offline) -> String {
    let headline = match offline {
        Offline::NotInstalled => "Nerve — nerve-hub not installed".to_string(),
        Offline::HubDown => "Nerve — offline (hub not running)".to_string(),
        Offline::No => format!("Nerve — {}", active_text(active)),
    };

    let detail = match offline {
        Offline::NotInstalled => None,
        // Say what was last true rather than nothing: an offline surface that
        // forgets is worse than one that admits it is looking at a stale list.
        Offline::HubDown if active > 0 => Some(format!("last seen {}", active_text(active))),
        Offline::HubDown => None,
        Offline::No => top.map(job_line),
    };

    assemble(headline, detail)
}

fn job_line(job: &JobView) -> String {
    let activity = activity_text(job).trim();
    if activity.is_empty() {
        format!("▸ {}", job.name.trim())
    } else {
        format!("▸ {} · {activity}", job.name.trim())
    }
}

/// Fit both lines into the budget, dropping and then trimming the second.
fn assemble(headline: String, detail: Option<String>) -> String {
    let headline = truncate_utf16(&headline, MAX_UTF16_UNITS);
    let Some(detail) = detail else {
        return headline;
    };
    // One unit for the newline.
    let remaining = MAX_UTF16_UNITS.saturating_sub(utf16_len(&headline) + 1);
    // Below this there is no room for anything worth reading.
    if remaining < 8 {
        return headline;
    }
    format!("{headline}\n{}", truncate_utf16(&detail, remaining))
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Cut to `limit` UTF-16 units, never through a character.
///
/// An ellipsis costs one unit and is only added when something was actually
/// removed.
fn truncate_utf16(text: &str, limit: usize) -> String {
    if utf16_len(text) <= limit {
        return text.to_string();
    }
    if limit == 0 {
        return String::new();
    }
    let budget = limit - 1;
    let mut out = String::new();
    let mut used = 0;
    for ch in text.chars() {
        let cost = ch.len_utf16();
        if used + cost > budget {
            break;
        }
        out.push(ch);
        used += cost;
    }
    out.push('…');
    out
}

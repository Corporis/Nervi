//! Row actions on this Mac: Open/Focus, Copy and Log, all local.
//!
//! What to do is decided in [`nerve_surface_core::action`], which also holds
//! the invariant-6 rule: a declared `cancel`, `reject` or `custom.*` kind is
//! never a [`RowAction`]. This module is only the desktop it runs on.

use std::path::Path;

use gpui::App;
use nerve_surface_core::{
    action::{self, Clipboard, Outcome, RowAction, ShellOpener},
    frame::JobView,
    open::Reach,
};
use objc2_app_kit::{NSPasteboard, NSWorkspace};
use objc2_foundation::{NSArray, NSString, NSURL};

use crate::{panel::RowActions, terminal_tab};

/// The UTI `NSPasteboardTypeString` names.
const PLAIN_TEXT: &str = "public.utf8-plain-text";
/// A Mac reaches Terminal tabs by tty, and `ssh://` opens Terminal.
const REACH: Reach = Reach {
    terminal_tabs: true,
    ssh_urls: true,
};

/// Carry out `action` for `job` on this Mac. A navigation that succeeded has
/// taken the user elsewhere (`opened`); a copy says what it copied.
pub(crate) fn perform(job: &JobView, action: RowAction) -> Outcome {
    action::perform(job, action, &Desktop, &mut Pasteboard)
}

/// The panel's row buttons, installed once by the composition root.
pub(crate) struct MacRowActions;

impl RowActions for MacRowActions {
    fn reach(&self) -> Reach {
        REACH
    }

    fn perform(&self, job: &JobView, action: RowAction, _cx: &mut App) -> Outcome {
        perform(job, action)
    }
}

struct Desktop;

impl ShellOpener for Desktop {
    fn open_url(&self, url: &str) -> bool {
        NSURL::URLWithString(&NSString::from_str(url))
            .is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url))
    }

    /// A directory opens in Finder; a file is selected in its folder.
    fn open_path(&self, path: &Path) -> bool {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        let workspace = NSWorkspace::sharedWorkspace();
        if path.is_dir() {
            return workspace.openURL(&url);
        }
        if !path.exists() {
            return false;
        }
        workspace.activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[url]));
        true
    }

    fn reach(&self) -> Reach {
        REACH
    }

    fn focus_terminal(&self, device: &str) -> bool {
        terminal_tab::focus(device)
    }
}

struct Pasteboard;

impl Clipboard for Pasteboard {
    fn set_text(&mut self, text: &str) -> bool {
        let pasteboard = NSPasteboard::generalPasteboard();
        pasteboard.clearContents();
        pasteboard.setString_forType(&NSString::from_str(text), &NSString::from_str(PLAIN_TEXT))
    }
}

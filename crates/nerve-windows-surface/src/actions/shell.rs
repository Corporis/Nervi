//! Handing a target to the OS.
//!
//! `opener` calls `ShellExecuteW` internally rather than shelling out through
//! `cmd /C start`, which matters: `start` splits on `&` and would mangle — or
//! in the wrong hands, extend — a path that contains one.

use std::path::Path;

use nerve_surface_core::action::ShellOpener;

/// The real OS. It reaches no terminal tab and no `ssh://` handler, so Open
/// is the location plan alone.
#[derive(Debug, Default)]
pub struct SystemOpener;

impl ShellOpener for SystemOpener {
    fn open_url(&self, url: &str) -> bool {
        opener::open(url).is_ok()
    }

    /// Opened rather than revealed: a job's location is the directory the
    /// work is happening in, not a file to point at.
    fn open_path(&self, path: &Path) -> bool {
        opener::open(path).is_ok()
    }
}

//! nervi-tmux-surface: the tmux peer of the macOS menu-bar surface.
//!
//! UI and interaction are aligned with tmux-agent-sidebar: a split-pane sidebar
//! with a status filter bar, scrollable job list, and a foldable Prompt/Git panel.
//! Data comes from nervi-hub over SSE, not from agent hooks.

pub mod app;
pub mod cli;
pub mod colors;
pub mod columns;
pub mod git;
pub mod icons;
pub mod panes;
pub mod preview;
mod procs;
pub mod remote;
#[cfg(feature = "snapshot")]
pub mod snapshot;
pub mod ssh;
pub mod state;
pub mod tmux;
pub mod ui;

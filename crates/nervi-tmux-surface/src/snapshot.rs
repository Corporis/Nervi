//! The sidebar over sample jobs, for a picture of it in a real tmux window:
//! a `--features snapshot` build run with [`VAR`] set, in a pane of an
//! isolated tmux server (`./scripts/nervi.sh --snapshot-tmux`).
//!
//! The jobs are `nervi_surface_core::testkit::sample_jobs`, which the hub's
//! own projection turns into a frame: the sample jobs and machines the macOS
//! snapshot draws, naming nobody's machine. This process never asks the hub
//! anything and moves no pane (its preview is detached); the cursor starts on
//! the job that needs you, so the Prompt panel has its prompt to show.

use std::io;

use nervi_surface_core::{store::JobsStore, testkit};
use serde_json::json;
use time::OffsetDateTime;

use crate::{app, preview::PanePreview, state::AppState};

/// The variable that turns a snapshot build's sidebar onto the sample jobs.
pub const VAR: &str = "NERVI_SNAPSHOT_SAMPLE";

/// Whether this sidebar should draw the sample jobs instead of the hub's.
pub fn requested() -> bool {
    std::env::var_os(VAR).is_some()
}

/// Run the sidebar over the sample jobs until the pane is closed.
pub fn run(bottom_height: u16) -> io::Result<()> {
    app::drive(sample_state(bottom_height))
}

/// The sidebar's state over the sample jobs, the cursor on the one that
/// needs you.
fn sample_state(bottom_height: u16) -> AppState {
    let jobs = testkit::sample_jobs(OffsetDateTime::now_utc());
    let store = JobsStore::new();
    store.apply_frame(testkit::frame(&json!({ "jobs": jobs }).to_string()));
    let mut state = AppState::with_preview(store, bottom_height, PanePreview::detached());
    state.refresh_from_hub();
    select(&mut state, testkit::SAMPLE_ASK);
    state
}

/// Put the cursor on the job `id`, if the list shows it.
fn select(state: &mut AppState, id: &str) {
    let row = state
        .sections()
        .iter()
        .flat_map(|section| section.jobs.iter())
        .position(|&index| state.job_at(index).is_some_and(|job| job.id == id));
    if let Some(row) = row {
        state.select_global_index(row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_starts_on_the_job_that_needs_you() {
        let state = sample_state(6);
        let selected = state.selected_job().map(|job| job.id.as_str());
        assert_eq!(selected, Some(testkit::SAMPLE_ASK));
        // The Prompt panel has what that agent was asked to show.
        assert!(
            state
                .prompt_text()
                .is_some_and(|prompt| prompt.starts_with("Tighten"))
        );
        // Every sample job is listed, under the sample machines.
        let titles: Vec<&str> = state.sections().iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["build", "lab", testkit::SAMPLE_MACHINE]);
        assert_eq!(state.visible_len(), 6);
    }
}

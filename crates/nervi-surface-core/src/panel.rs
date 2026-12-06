//! How a tray panel behaves, the same on every surface that has one.
//!
//! Clicking the menu bar item or tray icon while its panel is open makes the
//! panel lose focus and close *before* the click's release arrives, and the
//! release is what toggles. Without a guard, that release reopens the panel
//! the user just closed.

use std::time::{Duration, Instant};

/// How long after a dismissal the toggling click is still the closing one.
pub const REOPEN_GUARD: Duration = Duration::from_millis(200);

/// Whether a toggle may open the panel, given when it was last dismissed.
pub fn can_reopen(dismissed: Option<Instant>, now: Instant) -> bool {
    !dismissed.is_some_and(|at| now.duration_since(at) < REOPEN_GUARD)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_release_of_the_click_that_closed_the_panel_does_not_reopen_it() {
        let closed = Instant::now();
        assert!(can_reopen(None, closed));
        assert!(!can_reopen(
            Some(closed),
            closed + Duration::from_millis(120)
        ));
        assert!(can_reopen(Some(closed), closed + REOPEN_GUARD));
    }
}

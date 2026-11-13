//! Focus changes arrive after viewport commands, not in the frame issuing them.

use std::time::Instant;

use nerve_surface_core::panel::can_reopen;

#[derive(Debug, Default)]
pub struct Visibility {
    pub visible: bool,
    focused_once: bool,
    hidden_at: Option<Instant>,
}

impl Visibility {
    pub fn show(&mut self) {
        if !self.visible {
            self.focused_once = false;
        }
        self.visible = true;
    }

    pub fn hide(&mut self, now: Instant) {
        self.visible = false;
        self.focused_once = false;
        self.hidden_at = Some(now);
    }

    pub fn can_reopen(&self, now: Instant) -> bool {
        can_reopen(self.hidden_at, now)
    }

    /// Ignore the old hidden window's focus state until Windows acknowledges focus.
    pub fn lost_focus(&mut self, focused: Option<bool>) -> bool {
        if !self.visible {
            return false;
        }
        match focused {
            Some(true) => {
                self.focused_once = true;
                false
            }
            Some(false) => self.focused_once,
            None => false,
        }
    }
}

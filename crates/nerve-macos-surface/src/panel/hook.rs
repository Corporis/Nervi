//! Where a row's buttons go: the one hook the app installs for row actions.
//!
//! The panel draws Open, Copy and Log buttons and decides nothing about where
//! they lead — `nerve_surface_core::action` plans that and the app carries it
//! out on this desktop (`crate::actions::MacRowActions`), installed with one
//! line in the composition root:
//!
//! ```ignore
//! panel::install_row_actions(cx, actions::MacRowActions);
//! ```

use std::rc::Rc;

use gpui::{App, Global, SharedString};
use nerve_surface_core::{
    action::{Outcome, RowAction},
    frame::JobView,
    open::{Reach, landing},
};

/// What the panel needs from the desktop to act on a row.
pub(crate) trait RowActions: 'static {
    /// What this desktop can reach besides URLs and paths. It titles the
    /// Open button ("Show terminal", "Connect to buildbox", …).
    fn reach(&self) -> Reach;
    /// Carry out `action` for `job`. A navigation that `opened` something
    /// closes the panel; any other outcome's message stays on screen.
    fn perform(&self, job: &JobView, action: RowAction, cx: &mut App) -> Outcome;
}

struct Installed(Rc<dyn RowActions>);

impl Global for Installed {}

/// Hand the panel its row actions. Call once, before the panel opens.
pub(crate) fn install_row_actions(cx: &mut App, actions: impl RowActions) {
    cx.set_global(Installed(Rc::new(actions)));
}

const NOT_INSTALLED: &str = "Row actions are not available";

fn installed(cx: &App) -> Option<Rc<dyn RowActions>> {
    cx.try_global::<Installed>()
        .map(|installed| installed.0.clone())
}

/// The Open button's words for `job`, from the core landing plan for this
/// desktop's reach (only URLs and paths until a hook is installed).
pub(super) fn open_title(job: &JobView, cx: &App) -> SharedString {
    let reach = installed(cx).map_or_else(Reach::default, |actions| actions.reach());
    landing(job, reach).title().into()
}

/// Run `action` through the installed hook.
pub(super) fn perform(job: &JobView, action: RowAction, cx: &mut App) -> Outcome {
    let Some(actions) = installed(cx) else {
        tracing::error!(
            job = job.id,
            ?action,
            "row action before the app installed any"
        );
        return Outcome {
            message: NOT_INSTALLED.into(),
            succeeded: false,
            opened: false,
        };
    };
    let outcome = actions.perform(job, action, cx);
    if !outcome.succeeded {
        tracing::warn!(
            job = job.id,
            ?action,
            message = outcome.message,
            "row action failed"
        );
    }
    outcome
}

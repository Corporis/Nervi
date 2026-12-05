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

use std::sync::Arc;

use gpui::{App, AppContext, Global, SharedString, Task};
use nerve_surface_core::{
    action::{Outcome, RowAction},
    frame::JobView,
    open::{Reach, landing},
};

/// What the panel needs from the desktop to act on a row.
///
/// `perform` runs on a background thread: reaching a terminal can wait on
/// an Automation prompt, and the panel must not wait with it.
pub(crate) trait RowActions: Send + Sync + 'static {
    /// What this desktop can reach besides URLs and paths. It titles the
    /// Open button ("Show terminal", "Connect to buildbox", …).
    fn reach(&self) -> Reach;
    /// Carry out `action` for `job`. A navigation that `opened` something
    /// closes the panel; any other outcome's message stays on screen.
    fn perform(&self, job: &JobView, action: RowAction) -> Outcome;
}

struct Installed(Arc<dyn RowActions>);

impl Global for Installed {}

/// Hand the panel its row actions. Call once, before the panel opens.
pub(crate) fn install_row_actions(cx: &mut App, actions: impl RowActions) {
    cx.set_global(Installed(Arc::new(actions)));
}

const NOT_INSTALLED: &str = "Row actions are not available";

fn installed(cx: &App) -> Option<Arc<dyn RowActions>> {
    cx.try_global::<Installed>()
        .map(|installed| installed.0.clone())
}

/// The Open button's words for `job`, from the core landing plan for this
/// desktop's reach (only URLs and paths until a hook is installed).
pub(super) fn open_title(job: &JobView, cx: &App) -> SharedString {
    let reach = installed(cx).map_or_else(Reach::default, |actions| actions.reach());
    landing(job, reach).title().into()
}

/// Run `action` through the installed hook, on a background thread.
pub(crate) fn perform(job: &JobView, action: RowAction, cx: &App) -> Task<Outcome> {
    let Some(actions) = installed(cx) else {
        tracing::error!(
            job = job.id,
            ?action,
            "row action before the app installed any"
        );
        return Task::ready(Outcome {
            message: NOT_INSTALLED.into(),
            succeeded: false,
            opened: false,
        });
    };
    let job = job.clone();
    cx.background_spawn(async move {
        let outcome = actions.perform(&job, action);
        if !outcome.succeeded {
            tracing::warn!(
                job = job.id,
                ?action,
                message = outcome.message,
                "row action failed"
            );
        }
        outcome
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use gpui::TestAppContext;
    use nerve_surface_core::testkit;
    use serde_json::json;

    use super::*;

    /// Counts the times the desktop was asked.
    struct Counting(Arc<AtomicUsize>);

    impl RowActions for Counting {
        fn reach(&self) -> Reach {
            Reach::default()
        }

        fn perform(&self, _: &JobView, _: RowAction) -> Outcome {
            self.0.fetch_add(1, Ordering::SeqCst);
            Outcome {
                message: "done".into(),
                succeeded: true,
                opened: true,
            }
        }
    }

    /// Acceptance 7 of goal.md: reaching a terminal may wait on an
    /// Automation prompt for a minute. The thread that asks (the main
    /// thread, in the app) only gets a task back; the terminal is asked
    /// later, elsewhere.
    #[gpui::test]
    async fn a_row_action_never_runs_on_the_thread_that_asked(cx: &mut TestAppContext) {
        let calls = Arc::new(AtomicUsize::new(0));
        cx.update(|cx| install_row_actions(cx, Counting(calls.clone())));
        let job = testkit::job(json!({"id": "a"}));

        let task = cx.update(|cx| perform(&job, RowAction::Open, cx));
        assert_eq!(
            calls.load(Ordering::SeqCst),
            0,
            "asked on the calling thread"
        );

        let outcome = task.await;
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(outcome.opened);
    }
}

//! OS notifications: executing what the hub routes to this surface.
//!
//! The hub elects, deduplicates and routes (CLAUDE.md invariant 7). This
//! module tells it what the user notifies for ([`eligibility`]), raises every
//! notification it drains exactly once and reports each result
//! ([`delivery`]), and turns a banner click into Open.

mod center;
mod delivery;
mod eligibility;
mod permission;

use std::{sync::Arc, time::Duration};

use gpui::App;
use nerve_surface_core::store::{JobsStore, Notifications};
use objc2_foundation::NSTimeZone;

use self::{
    center::UserCenter,
    delivery::{Report, deliver},
    eligibility::NotificationSettings,
};
use crate::{preferences::Preferences, settings_blob};

/// How often permission is re-read, so a change made in System Settings
/// reaches the hub without a relaunch.
const AUTHORIZATION_POLL: Duration = Duration::from_secs(30);
const SECONDS_PER_MINUTE: isize = 60;

/// What the user has allowed this app to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Authorization {
    NotDetermined,
    Denied,
    Allowed,
}

/// What the OS tells the app, from whichever queue it calls back on.
pub(crate) enum Event {
    Authorization(Authorization),
    /// The permission dialog closed, answered or not.
    PromptFinished,
    /// A banner was clicked; the job it is about, if it named one.
    Clicked(Option<String>),
}

struct Notifier {
    store: JobsStore,
    center: UserCenter,
    report: Report,
    authorized: bool,
    /// The center's last answer, for Settings to show.
    authorization: Option<Authorization>,
    /// Where the launch-time permission step is.
    step: PermissionStep,
    /// The step showed a prompt over the panel; show the panel again once
    /// the prompt is gone.
    reopen_panel: bool,
}

/// The launch-time permission step: it waits for the first answer from the
/// center, and while the welcome coach shows it waits for the coach too —
/// a prompt over the coach would close the panel mid-sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PermissionStep {
    /// No answer from the center yet.
    Waiting,
    /// Answered while the coach showed; this is the latest answer.
    Deferred(Authorization),
    /// Ran, or never will this launch.
    Done,
}

impl PermissionStep {
    /// The step after the center answers; `Some` is the permission to
    /// explain now.
    fn answered(
        self,
        authorization: Authorization,
        coaching: bool,
    ) -> (Self, Option<Authorization>) {
        match self {
            Self::Waiting | Self::Deferred(_) if coaching => (Self::Deferred(authorization), None),
            Self::Waiting => (Self::Done, Some(authorization)),
            Self::Deferred(_) | Self::Done => (self, None),
        }
    }

    /// The step once the coach may have finished.
    fn coach_changed(self, coaching: bool) -> (Self, Option<Authorization>) {
        match self {
            Self::Deferred(authorization) if !coaching => (Self::Done, Some(authorization)),
            _ => (self, None),
        }
    }
}

impl gpui::Global for Notifier {}

/// Start delivering, and say how the hub reader must register: it asks for
/// notifications only when this app can actually raise them.
pub(crate) fn install(cx: &mut App, store: &JobsStore) -> Notifications {
    let (events, receiver) = async_channel::unbounded();
    let Some(center) = UserCenter::install(events) else {
        return reader_mode(false);
    };
    let results = store.clone();
    cx.set_global(Notifier {
        store: store.clone(),
        center,
        report: Arc::new(move |id, delivered| results.notification_result(id, delivered)),
        authorized: false,
        authorization: None,
        step: PermissionStep::Waiting,
        reopen_panel: false,
    });
    follow_events(cx, receiver);
    cx.observe_global::<Preferences>(|cx| {
        let coaching = coaching(cx);
        let notifier = cx.global_mut::<Notifier>();
        let (step, explain) = notifier.step.coach_changed(coaching);
        notifier.step = step;
        if let Some(authorization) = explain {
            run_step(cx, authorization);
        }
    })
    .detach();
    poll_authorization(cx);
    reader_mode(true)
}

fn reader_mode(delivering: bool) -> Notifications {
    if delivering {
        Notifications::Deliver
    } else {
        Notifications::DrawOnly
    }
}

/// Send the hub this surface's eligibility; the store sends only changes.
pub(crate) fn configure(cx: &App) {
    let Some(notifier) = cx.try_global::<Notifier>() else {
        return;
    };
    let settings = NotificationSettings::from_blob(settings_blob::read().as_deref());
    let offset = NSTimeZone::localTimeZone().secondsFromGMT() / SECONDS_PER_MINUTE;
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    // A timed pause that ends is picked up by the next authorization poll.
    let preferences = settings.preferences(notifier.authorized, offset as i64, now);
    notifier.store.configure_notifications(preferences);
}

/// Raise everything the hub routed here since the last call.
pub(crate) fn deliver_pending(cx: &App) {
    if let Some(notifier) = cx.try_global::<Notifier>() {
        deliver(
            notifier.store.drain_notifications(),
            &notifier.center,
            &notifier.report,
        );
    }
}

fn follow_events(cx: &mut App, receiver: async_channel::Receiver<Event>) {
    cx.spawn(async move |cx| {
        while let Ok(event) = receiver.recv().await {
            cx.update(|cx| handle(cx, event));
        }
    })
    .detach();
}

fn handle(cx: &mut App, event: Event) {
    match event {
        Event::Authorization(authorization) => {
            let coaching = coaching(cx);
            let notifier = cx.global_mut::<Notifier>();
            notifier.authorized = authorization == Authorization::Allowed;
            let changed = notifier.authorization.replace(authorization) != Some(authorization);
            let (step, explain) = notifier.step.answered(authorization, coaching);
            notifier.step = step;
            configure(cx);
            if changed {
                crate::settings::refresh(cx);
            }
            if let Some(authorization) = explain {
                run_step(cx, authorization);
            }
        }
        Event::PromptFinished => {
            finish_prompt(cx);
            cx.global::<Notifier>().center.query_authorization();
        }
        Event::Clicked(job_id) => crate::app::open_from_notification(cx, job_id),
    }
}

/// What macOS last said about notifications for Nerve; `None` before it
/// answered, or outside the app bundle where there is no notification center.
pub(crate) fn authorization(cx: &App) -> Option<Authorization> {
    cx.try_global::<Notifier>()?.authorization
}

/// Open this app's pane in System Settings → Notifications.
pub(crate) fn open_system_settings() {
    permission::open_settings();
}

/// Whether the welcome coach still shows.
fn coaching(cx: &App) -> bool {
    !cx.global::<Preferences>().has_completed_first_run
}

/// Explain `authorization`. A step that follows the coach prompts over the
/// panel the user is reading, so the panel comes back after the prompt.
///
/// The closed-lid question follows it, once the notification prompt, if
/// any, is gone (`keep_awake::lid::ask_once`).
fn run_step(cx: &mut App, authorization: Authorization) {
    let prompted = permission::explain(cx, authorization);
    let panel_open = crate::app::panel_open(cx);
    cx.global_mut::<Notifier>().reopen_panel = prompted && panel_open;
    if !prompted {
        crate::keep_awake::lid::ask_once(cx);
    }
}

/// A permission prompt closed: back to a menu bar app, and back to the
/// panel the prompt interrupted.
pub(super) fn finish_prompt(cx: &mut App) {
    permission::finish_prompt(cx);
    let reopen = std::mem::take(&mut cx.global_mut::<Notifier>().reopen_panel);
    // A question over the panel would close it again: it comes back later.
    if !crate::keep_awake::lid::ask_once(cx) && reopen {
        crate::app::show_panel(cx);
    }
}

/// Read permission now and then every [`AUTHORIZATION_POLL`].
fn poll_authorization(cx: &mut App) {
    cx.spawn(async move |cx| {
        loop {
            cx.update(|cx| cx.global::<Notifier>().center.query_authorization());
            cx.background_executor().timer(AUTHORIZATION_POLL).await;
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use nerve_surface_core::store::reader_path;

    use super::*;

    #[test]
    fn the_permission_step_waits_for_the_coach_and_runs_once() {
        let asked = Authorization::NotDetermined;
        assert_eq!(
            PermissionStep::Waiting.answered(asked, false),
            (PermissionStep::Done, Some(asked))
        );

        let (step, now) = PermissionStep::Waiting.answered(asked, true);
        assert_eq!((step, now), (PermissionStep::Deferred(asked), None));
        assert_eq!(step.coach_changed(true), (step, None), "still coaching");
        let (step, now) = step.answered(Authorization::Denied, true);
        assert_eq!(
            step,
            PermissionStep::Deferred(Authorization::Denied),
            "the latest answer wins"
        );
        assert_eq!(now, None);
        assert_eq!(
            step.coach_changed(false),
            (PermissionStep::Done, Some(Authorization::Denied))
        );

        assert_eq!(
            PermissionStep::Done.answered(asked, false),
            (PermissionStep::Done, None),
            "the 30 s poll never asks again"
        );
        assert_eq!(
            PermissionStep::Done.coach_changed(false),
            (PermissionStep::Done, None)
        );
    }

    /// The hub elects only executors. A build that registered as one
    /// without a notification center would swallow what is routed to it.
    #[test]
    fn the_reader_asks_for_notifications_only_when_it_can_raise_them() {
        let path = |delivering| {
            reader_path(
                "/v1/stream?surface=macos",
                "client-1",
                reader_mode(delivering),
            )
        };
        assert!(
            path(true).ends_with("&notifications=true"),
            "{}",
            path(true)
        );
        assert!(!path(false).contains("notifications="), "{}", path(false));
    }
}

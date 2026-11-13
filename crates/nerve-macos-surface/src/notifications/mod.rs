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
use crate::settings_blob;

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
    /// Whether the launch-time permission step has run.
    explained: bool,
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
        explained: false,
    });
    follow_events(cx, receiver);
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
    let preferences = settings.preferences(notifier.authorized, offset as i64);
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
            let notifier = cx.global_mut::<Notifier>();
            notifier.authorized = authorization == Authorization::Allowed;
            let first = !std::mem::replace(&mut notifier.explained, true);
            configure(cx);
            if first {
                permission::explain(cx, authorization);
            }
        }
        Event::PromptFinished => {
            permission::finish_prompt(cx);
            cx.global::<Notifier>().center.query_authorization();
        }
        Event::Clicked(job_id) => crate::app::open_from_notification(cx, job_id),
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

    /// The hub elects only executors. A preview that registered as one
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

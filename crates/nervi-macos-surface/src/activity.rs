//! The person at this Mac, as the hub needs it: whether the screen is locked
//! and how long since the last keyboard or mouse input. Sent to the hub every
//! [`TICK`] and at once on lock and unlock. The hub alone decides "away" from
//! these facts (CLAUDE.md invariant 7) and routes a phone relay's
//! notifications by it.
#![allow(unsafe_code)]

use std::{
    ptr::NonNull,
    time::{Duration, Instant},
};

use block2::RcBlock;
use gpui::App;
use nervi_platform::presence;
use nervi_surface_core::{
    activity::{self, ActivityReport},
    hub::Hub,
};
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_foundation::{
    NSDistributedNotificationCenter, NSNotification, NSObjectProtocol, NSString,
};

/// The hub treats a report older than 90 s as stale; this keeps it fresh.
const TICK: Duration = Duration::from_secs(15);
/// Posted system-wide as the screen locks and unlocks.
const SCREEN_LOCKED: &str = "com.apple.screenIsLocked";
const SCREEN_UNLOCKED: &str = "com.apple.screenIsUnlocked";

/// What wakes the reporter.
enum Wake {
    Tick,
    /// The screen locked (`true`) or unlocked.
    Lock(bool),
}

/// The lock observers; they live as long as the app.
struct Observing {
    _tokens: [Retained<ProtocolObject<dyn NSObjectProtocol>>; 2],
}

impl gpui::Global for Observing {}

/// Report now, every [`TICK`], and on every lock or unlock — all from one
/// task, so reports reach the hub in the order they were read.
pub(crate) fn install(cx: &mut App) {
    let (wakes, woken) = async_channel::bounded::<Wake>(4);
    let observe = |name: &str, locked: bool| {
        let wakes = wakes.clone();
        let block = RcBlock::new(move |_: NonNull<NSNotification>| {
            // A full queue already carries a report; a closed one, a quitting app.
            let _ = wakes.try_send(Wake::Lock(locked));
        });
        let center = NSDistributedNotificationCenter::defaultCenter();
        crate::observers::add(&center, &NSString::from_str(name), &block)
    };
    cx.set_global(Observing {
        _tokens: [
            observe(SCREEN_LOCKED, true),
            observe(SCREEN_UNLOCKED, false),
        ],
    });

    let executor = cx.background_executor().clone();
    let ticker = executor.clone();
    executor
        .spawn(async move {
            while wakes.send(Wake::Tick).await.is_ok() {
                ticker.timer(TICK).await;
            }
        })
        .detach();
    executor
        .spawn(async move {
            let hub = Hub::loopback();
            let mut heard: Option<(bool, Instant)> = None;
            while let Ok(wake) = woken.recv().await {
                let now = Instant::now();
                if let Wake::Lock(locked) = wake {
                    heard = Some((locked, now));
                }
                let Some(seen) = presence::read() else {
                    continue;
                };
                let report = ActivityReport {
                    locked: locked(heard, seen.locked, now),
                    idle_seconds: seen.idle_seconds,
                };
                send(&hub, report);
            }
        })
        .detach();
}

/// The session's lock flag can lag the notification: for a [`TICK`] after
/// one, the notification's own answer stands.
fn locked(heard: Option<(bool, Instant)>, session: bool, now: Instant) -> bool {
    match heard {
        Some((locked, at)) if now.saturating_duration_since(at) < TICK => locked,
        _ => session,
    }
}

fn send(hub: &Hub, report: ActivityReport) {
    if let Err(error) = activity::report(hub, report) {
        // The hub may be starting or gone; the next tick sends again.
        tracing::debug!(%error, "activity not reported");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_notification_outranks_the_lagging_session_flag_for_a_tick() {
        let now = Instant::now();
        assert!(locked(Some((true, now)), false, now));
        assert!(
            !locked(Some((true, now)), false, now + TICK),
            "then the flag"
        );
        assert!(locked(None, true, now));
    }
}

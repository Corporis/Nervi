//! Keeping this Mac awake while its agents work.
//!
//! The hub counts what is at work on this machine (`JobsSnapshot::awake`);
//! this module only applies the user's settings, the battery and the
//! temperature to it ([`decide`]) and acts on the answer: one idle-sleep
//! assertion held by GPUI, and a lease for the root helper that holds a
//! closed lid awake when the user allowed it ([`lid`]). The display still
//! sleeps. Without a hub to say otherwise, the Mac sleeps as usual.

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod clamshell;
#[cfg(target_os = "macos")]
pub(crate) mod lid;
#[cfg(windows)]
#[path = "../../../nervi-windows-surface/src/power.rs"]
mod power;
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod power;

use std::time::Duration;

use gpui::{App, Task};
use nervi_surface_core::frame::HubAwake;
#[cfg(target_os = "macos")]
use objc2_foundation::NSTimeZone;
use serde_json::json;
use time::{OffsetDateTime, UtcOffset};

use crate::preferences::Preferences;
use crate::settings_blob;
pub(crate) use power::{LOW_BATTERY_PERCENT, Power};

/// How long an Ask keeps the Mac awake for its answer, as Settings offers it.
pub(crate) const ASK_MINUTES: [i64; 5] = [0, 1, 5, 15, 30];
pub(crate) use crate::preferences::DEFAULT_ASK_MINUTES;
/// How often battery, temperature and the helper's lease are looked at
/// between frames.
const TICK: Duration = Duration::from_secs(20);

/// What Nervi does about sleep now, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Off,
    Paused(OffsetDateTime),
    /// No hub to say what is at work.
    Offline,
    Idle,
    LowBattery,
    Hot,
    /// This many agents are at work: until a frame says they are not.
    Working(usize),
    /// An agent waits on an answer: until this instant.
    Asked(OffsetDateTime),
}

impl Decision {
    pub(crate) fn holds(self) -> bool {
        matches!(self, Self::Working(_) | Self::Asked(_))
    }

    /// When this decision runs out by itself, without a new frame.
    fn ends(self) -> Option<OffsetDateTime> {
        match self {
            Self::Paused(until) | Self::Asked(until) => Some(until),
            _ => None,
        }
    }
}

/// What to do for what the hub last said, under the user's settings and
/// what the battery and temperature allow.
pub(crate) fn decide(
    awake: HubAwake,
    offline: bool,
    prefs: &Preferences,
    power: Power,
    now: OffsetDateTime,
) -> Decision {
    if !prefs.keep_awake {
        return Decision::Off;
    }
    let paused = OffsetDateTime::from_unix_timestamp(prefs.keep_awake_paused_until)
        .ok()
        .filter(|until| *until > now);
    if let Some(until) = paused {
        return Decision::Paused(until);
    }
    if offline {
        return Decision::Offline;
    }
    let grace = time::Duration::minutes(prefs.keep_awake_ask_minutes.max(0));
    let wanted = if awake.working > 0 {
        Decision::Working(awake.working)
    } else {
        match awake.asked_at.map(|asked| asked.instant() + grace) {
            Some(until) if until > now => Decision::Asked(until),
            _ => return Decision::Idle,
        }
    };
    if power.low_battery() {
        Decision::LowBattery
    } else if power.hot {
        Decision::Hot
    } else {
        wanted
    }
}

/// A pause the user picks: in Settings, or in the menu bar item's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pause {
    HalfHour,
    Hour,
    Tomorrow,
    Resume,
}

impl Pause {
    pub(crate) const ALL: [Self; 4] = [Self::HalfHour, Self::Hour, Self::Tomorrow, Self::Resume];

    /// Its menu item's and its Settings button's id.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::HalfHour => "keep-awake-pause-half-hour",
            Self::Hour => "keep-awake-pause-hour",
            Self::Tomorrow => "keep-awake-pause-tomorrow",
            Self::Resume => "keep-awake-resume",
        }
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::HalfHour => "Pause for 30 Minutes",
            Self::Hour => "Pause for 1 Hour",
            Self::Tomorrow => "Pause Until Tomorrow",
            Self::Resume => "Resume",
        }
    }

    /// Unix seconds the pause runs to; 0 resumes. Tomorrow begins at the
    /// next local midnight.
    pub(crate) fn until(self, now: OffsetDateTime, offset: UtcOffset) -> i64 {
        match self {
            Self::HalfHour => (now + time::Duration::minutes(30)).unix_timestamp(),
            Self::Hour => (now + time::Duration::hours(1)).unix_timestamp(),
            Self::Tomorrow => {
                let local = now.to_offset(offset);
                local
                    .date()
                    .next_day()
                    .map_or(local, |day| day.midnight().assume_offset(offset))
                    .unix_timestamp()
            }
            Self::Resume => 0,
        }
    }
}

/// Pause or resume, and apply it at once.
pub(crate) fn pause(cx: &mut App, pause: Pause) {
    #[cfg(windows)]
    let offset = UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC);
    #[cfg(target_os = "macos")]
    let offset = UtcOffset::from_whole_seconds(NSTimeZone::localTimeZone().secondsFromGMT() as i32)
        .unwrap_or(UtcOffset::UTC);
    let until = pause.until(OffsetDateTime::now_utc(), offset);
    settings_blob::merge([("keepAwakePausedUntil", json!(until))]);
    crate::app::settings_changed(cx);
}

#[derive(Default)]
struct KeepAwake {
    assertion: Option<gpui::ActivityGuard>,
    acquiring: Option<Task<()>>,
    #[cfg(target_os = "macos")]
    lid: lid::Lid,
    /// Sounds the lid's closing while the helper holds it.
    #[cfg(target_os = "macos")]
    lid_watch: Option<Task<()>>,
    /// The last decision, for Settings.
    decision: Option<Decision>,
    /// Ends a pause's or an Ask's decision when its time is up; replacing it
    /// cancels it.
    expiry: Option<Task<()>>,
}

impl gpui::Global for KeepAwake {}

/// Look again every [`TICK`]: the battery and temperature change between
/// frames, and the helper's lease must be renewed. The lease is withdrawn
/// as Nervi quits.
pub(crate) fn install(cx: &mut App) {
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(TICK).await;
            cx.update(update);
        }
    })
    .detach();
    #[cfg(target_os = "macos")]
    cx.on_app_quit(|cx| {
        cx.default_global::<KeepAwake>().lid.set(false);
        async {}
    })
    .detach();
}

/// What Nervi last decided about sleep.
pub(crate) fn decision(cx: &App) -> Option<Decision> {
    cx.try_global::<KeepAwake>()
        .and_then(|state| state.decision)
}

/// Decide again and act on it. Called on every new snapshot and settings
/// change, on every tick, and when a pause or an Ask runs out.
pub(crate) fn update(cx: &mut App) {
    let snapshot = crate::app::snapshot(cx);
    let prefs = *cx.global::<Preferences>();
    let now = OffsetDateTime::now_utc();
    let decision = decide(snapshot.awake, snapshot.offline, &prefs, Power::now(), now);
    let expiry = decision.ends().map(|until| {
        let wait = Duration::try_from(until - now).unwrap_or_default();
        cx.spawn(async move |cx| {
            cx.background_executor().timer(wait).await;
            cx.update(update);
        })
    });
    #[cfg(target_os = "macos")]
    {
        let lid = decision.holds() && lid::ready(&prefs);
        let watch = lid && cx.default_global::<KeepAwake>().lid_watch.is_none();
        let watch = watch.then(|| lid::watch(cx));
        let state = cx.default_global::<KeepAwake>();
        state.lid.set(lid);
        if !lid {
            state.lid_watch = None;
        } else if watch.is_some() {
            state.lid_watch = watch;
        }
    }
    let state = cx.default_global::<KeepAwake>();
    state.expiry = expiry;
    let changed = state.decision.replace(decision) != Some(decision);
    if !decision.holds() {
        state.acquiring = None;
        state.assertion = None;
    } else if state.assertion.is_none() && state.acquiring.is_none() {
        let request = cx.prevent_idle_sleep("Local agents are working");
        let acquiring = cx.spawn(async move |cx| {
            let guard = request
                .await
                .inspect_err(|error| tracing::error!(%error, "cannot prevent idle sleep"))
                .ok();
            cx.update(|cx| {
                let state = cx.default_global::<KeepAwake>();
                state.assertion = guard;
                state.acquiring = None;
            });
        });
        cx.default_global::<KeepAwake>().acquiring = Some(acquiring);
    }
    if changed {
        crate::settings::refresh(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::format_description::well_known::Rfc3339;

    const NOW: &str = "2026-01-01T10:03:00Z";

    fn at(text: &str) -> OffsetDateTime {
        OffsetDateTime::parse(text, &Rfc3339).expect("instant")
    }

    fn awake(working: usize, asked_at: Option<&str>) -> HubAwake {
        serde_json::from_value(json!({"working": working, "askedAt": asked_at})).expect("awake")
    }

    fn prefs(on: bool, minutes: i64) -> Preferences {
        Preferences {
            keep_awake: on,
            keep_awake_ask_minutes: minutes,
            ..Preferences::default()
        }
    }

    fn cool() -> Power {
        Power::default()
    }

    fn decided(awake: HubAwake, prefs: &Preferences, power: Power) -> Decision {
        decide(awake, false, prefs, power, at(NOW))
    }

    #[test]
    fn working_agents_hold_until_the_hub_says_otherwise() {
        assert_eq!(
            decided(awake(2, None), &prefs(true, 5), cool()),
            Decision::Working(2)
        );
    }

    #[test]
    fn an_ask_holds_for_its_grace_and_no_longer() {
        let asked = awake(0, Some("2026-01-01T10:00:00Z"));
        assert_eq!(
            decided(asked, &prefs(true, 5), cool()),
            Decision::Asked(at("2026-01-01T10:05:00Z"))
        );
        assert_eq!(decided(asked, &prefs(true, 1), cool()), Decision::Idle);
        assert_eq!(decided(asked, &prefs(true, 0), cool()), Decision::Idle);
    }

    #[test]
    fn off_paused_offline_or_idle_lets_the_mac_sleep() {
        let work = awake(3, None);
        assert_eq!(decided(work, &prefs(false, 5), cool()), Decision::Off);
        let paused = Preferences {
            keep_awake_paused_until: at("2026-01-01T11:00:00Z").unix_timestamp(),
            ..prefs(true, 5)
        };
        assert_eq!(
            decided(work, &paused, cool()),
            Decision::Paused(at("2026-01-01T11:00:00Z"))
        );
        let ended = Preferences {
            keep_awake_paused_until: at("2026-01-01T10:00:00Z").unix_timestamp(),
            ..prefs(true, 5)
        };
        assert_eq!(decided(work, &ended, cool()), Decision::Working(3));
        assert_eq!(
            decide(work, true, &prefs(true, 5), cool(), at(NOW)),
            Decision::Offline
        );
        assert_eq!(
            decided(awake(0, None), &prefs(true, 5), cool()),
            Decision::Idle
        );
    }

    #[test]
    fn a_low_battery_or_a_hot_mac_sleeps_even_with_work() {
        let work = awake(1, None);
        let low = Power {
            battery: Some(LOW_BATTERY_PERCENT),
            hot: false,
        };
        assert_eq!(decided(work, &prefs(true, 5), low), Decision::LowBattery);
        let hot = Power {
            battery: None,
            hot: true,
        };
        assert_eq!(decided(work, &prefs(true, 5), hot), Decision::Hot);
        let charged = Power {
            battery: Some(80),
            hot: false,
        };
        assert_eq!(
            decided(work, &prefs(true, 5), charged),
            Decision::Working(1)
        );
        assert_eq!(
            decided(awake(0, None), &prefs(true, 5), low),
            Decision::Idle
        );
    }

    #[test]
    fn pauses_end_when_the_user_expects() {
        let now = at("2026-01-01T22:30:00Z");
        let utc = UtcOffset::UTC;
        assert_eq!(
            Pause::HalfHour.until(now, utc),
            at("2026-01-01T23:00:00Z").unix_timestamp()
        );
        assert_eq!(
            Pause::Hour.until(now, utc),
            at("2026-01-01T23:30:00Z").unix_timestamp()
        );
        assert_eq!(
            Pause::Tomorrow.until(now, utc),
            at("2026-01-02T00:00:00Z").unix_timestamp()
        );
        let tokyo = UtcOffset::from_hms(9, 0, 0).expect("offset");
        // 07:30 on the 2nd in Tokyo: tomorrow is the 3rd.
        assert_eq!(
            Pause::Tomorrow.until(now, tokyo),
            at("2026-01-02T15:00:00Z").unix_timestamp()
        );
        assert_eq!(Pause::Resume.until(now, utc), 0);
    }
}

//! Notifications: what this Mac banners for, when it keeps quiet, and which
//! surface the hub lets banner when several are open. The hub decides each
//! banner (CLAUDE.md invariant 7); these are only the preferences it reads.

use std::collections::BTreeSet;

use gpui::{AnyElement, Context};
use nervi_surface_core::store::JobsSnapshot;
use serde_json::{Value, json};

use super::{
    SettingsWindow,
    controls::{Group, Tone, button, stepper, toggle, value},
    stored::Stored,
    theme::Theme,
};
use crate::notifications::{Authorization, authorization, open_system_settings};

/// How long "Pause for 1 Hour" pauses, in seconds.
const PAUSE_HOUR: i64 = 60 * 60;

/// The default quiet hours, in minutes after midnight.
const DND_START: i64 = 22 * 60;
const DND_END: i64 = 8 * 60;
const DND_STEP: i64 = 30;
const DAY: i64 = 24 * 60;

/// How long without input is away, for the iPhone relay, in minutes. The
/// hub never takes less than a minute.
const AWAY_MINUTES: i64 = 3;
const AWAY_RANGE: std::ops::RangeInclusive<i64> = 1..=30;

/// Each kind of banner: its blob key, and what Settings calls it.
const EVENTS: [(&str, &str); 6] = [
    ("notifyTurnComplete", "Turn Complete"),
    ("notifyRequired", "Your Turn"),
    ("notifyUrgent", "Urgent Ask"),
    ("notifyFailure", "Failures"),
    ("notifyUnresponsive", "Unresponsive"),
    ("notifyLongSuccess", "Long Task Done"),
];

pub(super) fn notifications(
    stored: &Stored,
    snapshot: &JobsSnapshot,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Vec<Group> {
    let mut groups = vec![
        delivery(stored, theme, cx),
        events(stored, theme, cx),
        phone(stored, theme, cx),
        quiet_hours(stored, theme, cx),
    ];
    let (producers, projects) = known(snapshot);
    let producers = with_muted(producers, stored.strings("mutedProducerIds"));
    let projects = with_muted(projects, stored.strings("mutedProjectIds"));
    if !producers.is_empty() {
        groups.push(
            muted(
                "Muted Producers",
                "mutedProducerIds",
                producers,
                stored,
                theme,
                cx,
            )
            .note("Producers with jobs now, and every producer you muted."),
        );
    }
    if !projects.is_empty() {
        groups.push(muted(
            "Muted Projects",
            "mutedProjectIds",
            projects,
            stored,
            theme,
            cx,
        ));
    }
    groups
}

/// What macOS allows, in words, and whether the user must change it there.
fn permission_words(authorization: Option<Authorization>) -> (&'static str, bool) {
    match authorization {
        Some(Authorization::Allowed) => ("Allowed", false),
        Some(Authorization::Denied) => ("Off in System Settings", true),
        #[cfg(target_os = "macos")]
        Some(Authorization::NotDetermined) => ("Not Asked Yet", false),
        None => ("Unavailable Outside Nervi.app", false),
    }
}

fn delivery(stored: &Stored, theme: Theme, cx: &mut Context<SettingsWindow>) -> Group {
    let (permission, denied) = permission_words(authorization(cx));
    let mut group = Group::new("Delivery").row(value("System Permission", permission, theme));
    if denied {
        group = group
            .tone_note(
                "The system is not showing Nervi's banners. Turn on notifications for Nervi in System Settings.",
                Tone::Danger,
            )
            .button(button(
                "notification-settings",
                "Open System Settings",
                true,
                theme,
                cx,
                |_, _| open_system_settings(),
            ));
    }
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let until = stored
        .number("notificationsPausedUntil")
        .filter(|until| *until > now);
    let paused = stored.flag("notificationsPaused", false);
    group = group.row(toggle(
        "pause",
        "Pause Notifications",
        paused || until.is_some(),
        true,
        theme,
        cx,
        |_, on, cx| {
            SettingsWindow::write(
                cx,
                [
                    ("notificationsPaused", json!(on)),
                    ("notificationsPausedUntil", Value::Null),
                ],
            )
        },
    ));
    if let Some(until) = until.filter(|_| !paused) {
        group = group.note(format!("Paused until {}.", local_time(until)));
    }
    if !paused {
        group = group.button(button(
            "pause-hour",
            "Pause for 1 Hour",
            true,
            theme,
            cx,
            move |_, cx| {
                let until = time::OffsetDateTime::now_utc().unix_timestamp() + PAUSE_HOUR;
                SettingsWindow::write(cx, [("notificationsPausedUntil", json!(until))]);
            },
        ));
    }
    group.row(toggle(
        "sound",
        "Play Sounds",
        stored.flag("notificationSoundEnabled", true),
        true,
        theme,
        cx,
        |_, on, cx| SettingsWindow::write(cx, [("notificationSoundEnabled", json!(on))]),
    ))
}

fn events(stored: &Stored, theme: Theme, cx: &mut Context<SettingsWindow>) -> Group {
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let paused = stored.flag("notificationsPaused", false)
        || stored
            .number("notificationsPausedUntil")
            .is_some_and(|until| until > now);
    let rows: Vec<AnyElement> = EVENTS
        .iter()
        .map(|(key, title)| {
            let key = *key;
            toggle(
                key,
                *title,
                stored.flag(key, true),
                !paused,
                theme,
                cx,
                move |_, on, cx| {
                    SettingsWindow::write(cx, [(key, json!(on))]);
                },
            )
        })
        .collect();
    Group::new("Notify Me About")
        .rows(rows)
        .note("Turn Complete: an agent finished and waits at its prompt. Your Turn: it needs input, review or a decision. Waits on the system only color the ribbon.")
}

/// The iPhone relay: Cordis on this Mac sends these banners to an iPhone
/// signed in to the same iCloud while nobody is at this Mac. The hub decides
/// "away" from this Mac's lock and idle time.
fn phone(stored: &Stored, theme: Theme, cx: &mut Context<SettingsWindow>) -> Group {
    let on = stored.flag("notifyPhoneWhenAway", true);
    let mut group = Group::new("iPhone").row(toggle(
        "phone",
        "Notify iPhone When Away",
        on,
        true,
        theme,
        cx,
        |_, on, cx| SettingsWindow::write(cx, [("notifyPhoneWhenAway", json!(on))]),
    ));
    if on {
        let minutes = stored
            .minutes("awayAfterMinutes", AWAY_MINUTES)
            .clamp(*AWAY_RANGE.start(), *AWAY_RANGE.end());
        group = group.row(stepper(
            "away-after",
            "Away After",
            format!("{minutes} min"),
            (minutes > *AWAY_RANGE.start(), minutes < *AWAY_RANGE.end()),
            theme,
            cx,
            move |_, up, cx| {
                let next = (minutes + if up { 1 } else { -1 })
                    .clamp(*AWAY_RANGE.start(), *AWAY_RANGE.end());
                SettingsWindow::write(cx, [("awayAfterMinutes", json!(next))]);
            },
        ));
    }
    group.note("Through Cordis and your iCloud, while this Mac is locked or idle.")
}

/// A Unix time as the user's clock shows it, e.g. "3:04 PM".
#[cfg(windows)]
pub(super) fn local_time(unix: i64) -> String {
    let Ok(at) = time::OffsetDateTime::from_unix_timestamp(unix) else {
        return "—".into();
    };
    crate::clock::localized(at, crate::clock::Format::Time)
}

#[cfg(target_os = "macos")]
pub(super) fn local_time(unix: i64) -> String {
    use objc2_foundation::{NSDate, NSDateFormatter, NSDateFormatterStyle};
    let date = NSDate::dateWithTimeIntervalSince1970(unix as f64);
    NSDateFormatter::localizedStringFromDate_dateStyle_timeStyle(
        &date,
        NSDateFormatterStyle::NoStyle,
        NSDateFormatterStyle::ShortStyle,
    )
    .to_string()
}

/// `22:00`.
fn clock(minutes: i64) -> String {
    let minutes = minutes.rem_euclid(DAY);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// `minutes` moved one step, around the clock.
fn step_clock(minutes: i64, up: bool) -> i64 {
    let snapped = (minutes / DND_STEP) * DND_STEP;
    let next = if up {
        snapped + DND_STEP
    } else if snapped == minutes {
        snapped - DND_STEP
    } else {
        snapped
    };
    next.rem_euclid(DAY)
}

/// One step of From or Until, skipping the other's time: quiet hours that
/// start when they end would be none at all.
fn step_quiet(minutes: i64, other: i64, up: bool) -> i64 {
    let next = step_clock(minutes, up);
    if next == other.rem_euclid(DAY) {
        step_clock(next, up)
    } else {
        next
    }
}

fn quiet_hours(stored: &Stored, theme: Theme, cx: &mut Context<SettingsWindow>) -> Group {
    let on = stored.flag("dndEnabled", false);
    let mut group = Group::new("Quiet Hours").row(toggle(
        "dnd",
        "Quiet Hours",
        on,
        true,
        theme,
        cx,
        |_, on, cx| SettingsWindow::write(cx, [("dndEnabled", json!(on))]),
    ));
    if on {
        for (id, key, name, default) in [
            ("dnd-start", "dndStartMinutes", "From", DND_START),
            ("dnd-end", "dndEndMinutes", "Until", DND_END),
        ] {
            let minutes = stored.minutes(key, default);
            let other = if key == "dndStartMinutes" {
                stored.minutes("dndEndMinutes", DND_END)
            } else {
                stored.minutes("dndStartMinutes", DND_START)
            };
            group = group.row(stepper(
                id,
                name,
                clock(minutes),
                (true, true),
                theme,
                cx,
                move |_, up, cx| {
                    SettingsWindow::write(cx, [(key, json!(step_quiet(minutes, other, up)))]);
                },
            ));
        }
        group = group.note("Banners wait until quiet hours end, every day.");
    }
    group
}

/// A name to show, and the id it is muted by.
type Named = (String, String);

/// Every producer and project the hub has jobs from, sorted.
fn known(snapshot: &JobsSnapshot) -> (Vec<Named>, Vec<Named>) {
    let mut producers = BTreeSet::new();
    let mut projects = BTreeSet::new();
    for job in &snapshot.jobs {
        let producer = &job.producer;
        if !producer.id.is_empty() {
            let name = producer
                .name
                .clone()
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| producer.id.clone());
            producers.insert((name, producer.id.clone()));
        }
        for project in [&job.context.project, &job.context.workspace]
            .into_iter()
            .flatten()
        {
            if !project.is_empty() {
                projects.insert((project.clone(), project.clone()));
            }
        }
    }
    (
        producers.into_iter().collect(),
        projects.into_iter().collect(),
    )
}

/// `names`, plus every muted id they lack: a muted producer with no jobs
/// right now is still muted, so it stays where it can be unmuted.
fn with_muted(names: Vec<Named>, muted: Vec<String>) -> Vec<Named> {
    let mut all: BTreeSet<Named> = names.into_iter().collect();
    for id in muted {
        if !all.iter().any(|(_, known)| *known == id) {
            all.insert((id.clone(), id));
        }
    }
    all.into_iter().collect()
}

/// A switch per name; on mutes it.
fn muted(
    header: &'static str,
    key: &'static str,
    names: Vec<Named>,
    stored: &Stored,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Group {
    let current: BTreeSet<String> = stored.strings(key).into_iter().collect();
    let rows: Vec<AnyElement> = names
        .into_iter()
        .map(|(title, id)| {
            let on = current.contains(&id);
            let current = current.clone();
            toggle(
                format!("{key}-{id}"),
                title,
                on,
                true,
                theme,
                cx,
                move |_, on, cx| {
                    let mut next = current.clone();
                    if on {
                        next.insert(id.clone());
                    } else {
                        next.remove(&id);
                    }
                    SettingsWindow::write(cx, [(key, json!(next.into_iter().collect::<Vec<_>>()))]);
                },
            )
        })
        .collect();
    Group::new(header).rows(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_muted_producer_without_jobs_stays_listed() {
        let known = vec![("Claude Code".to_owned(), "claude-code".to_owned())];
        let listed = with_muted(known, vec!["claude-code".into(), "codex".into()]);
        assert_eq!(
            listed,
            [
                ("Claude Code".to_owned(), "claude-code".to_owned()),
                ("codex".to_owned(), "codex".to_owned())
            ]
        );
    }

    #[test]
    fn only_a_denial_sends_the_user_to_system_settings() {
        assert!(permission_words(Some(Authorization::Denied)).1);
        assert_eq!(
            permission_words(Some(Authorization::Allowed)),
            ("Allowed", false)
        );
        assert!(!permission_words(None).1);
    }

    #[test]
    fn quiet_hours_step_by_half_hours_around_the_clock() {
        assert_eq!(clock(22 * 60), "22:00");
        assert_eq!(clock(-30), "23:30");
        assert_eq!(step_clock(23 * 60 + 30, true), 0);
        assert_eq!(step_clock(0, false), 23 * 60 + 30);
        assert_eq!(step_clock(8 * 60 + 10, false), 8 * 60);
        assert_eq!(step_clock(8 * 60 + 10, true), 8 * 60 + 30);
    }

    #[test]
    fn from_and_until_never_meet() {
        assert_eq!(step_quiet(7 * 60 + 30, 8 * 60, true), 8 * 60 + 30);
        assert_eq!(step_quiet(8 * 60 + 30, 8 * 60, false), 7 * 60 + 30);
        assert_eq!(step_quiet(22 * 60, 8 * 60, true), 22 * 60 + 30);
    }
}

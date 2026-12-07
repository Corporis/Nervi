//! General → Sleep: keeping this computer awake while its agents work
//! (`crate::keep_awake`).

use gpui::Context;
use serde_json::json;

#[cfg(target_os = "macos")]
use super::controls::Tone;
use super::{
    SettingsWindow,
    controls::{Group, button, picker, toggle},
    notifications::local_time,
    theme::Theme,
};
#[cfg(target_os = "macos")]
use crate::keep_awake::lid;
use crate::keep_awake::{ASK_MINUTES, DEFAULT_ASK_MINUTES, Decision, LOW_BATTERY_PERCENT, Pause};
#[cfg(target_os = "macos")]
use crate::login_item::{self, LoginItem};
#[cfg(target_os = "macos")]
use crate::preferences::LidSound;
use crate::preferences::Preferences;

pub(super) fn sleep(
    view: &SettingsWindow,
    prefs: Preferences,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Group {
    let group = Group::new("Sleep").row(toggle(
        "keep-awake",
        "Keep Awake While Agents Work",
        prefs.keep_awake,
        true,
        theme,
        cx,
        |_, on, cx| SettingsWindow::write(cx, [("keepAwake", json!(on))]),
    ));
    if !prefs.keep_awake {
        return group.note("This computer sleeps as usual, whatever its agents are doing.");
    }
    let group = ask_minutes(group, view, prefs, theme, cx);
    let group = lid_closed(group, view, prefs, theme, cx);
    let group = pause(group, prefs, theme, cx);
    group
        .note(state(crate::keep_awake::decision(cx)))
        .note(format!(
            "Only agents on this computer count. The display still sleeps, and on battery the computer sleeps at {LOW_BATTERY_PERCENT}%."
        ))
}

fn ask_minutes(
    group: Group,
    view: &SettingsWindow,
    prefs: Preferences,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Group {
    let index = |minutes: i64| ASK_MINUTES.iter().position(|m| *m == minutes);
    let selected = index(prefs.keep_awake_ask_minutes)
        .or_else(|| index(DEFAULT_ASK_MINUTES))
        .unwrap_or_default();
    group.row(picker(
        view,
        "ask-minutes",
        "Stay Awake for an Answer",
        ASK_MINUTES.iter().map(|m| ask_title(*m).into()).collect(),
        selected,
        theme,
        cx,
        |_, index, cx| {
            SettingsWindow::write(cx, [("keepAwakeAskMinutes", json!(ASK_MINUTES[index]))]);
        },
    ))
}

/// The closed-lid switch, the helper's state and the lid sound.
#[cfg(windows)]
fn lid_closed(
    group: Group,
    _: &SettingsWindow,
    _: Preferences,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Group {
    group.button(button(
        "lid-settings",
        "Lid and Power Settings",
        true,
        theme,
        cx,
        |_, _| {
            let _ = opener::open("ms-settings:powersleep");
        },
    ))
}

#[cfg(target_os = "macos")]
fn lid_closed(
    group: Group,
    view: &SettingsWindow,
    prefs: Preferences,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Group {
    let helper = login_item::status(lid::HELPER);
    let mut group = group.row(toggle(
        "lid-closed",
        "Keep Awake with the Lid Closed",
        prefs.keep_awake_lid_closed,
        helper != LoginItem::Unavailable,
        theme,
        cx,
        |this, on, cx| {
            this.helper_error = lid::enable(on).err();
            if let Some(error) = &this.helper_error {
                tracing::error!(%error, on, "cannot change the closed-lid helper");
            }
            SettingsWindow::write(cx, [("keepAwakeLidClosed", json!(on))]);
        },
    ));
    if helper == LoginItem::Unavailable {
        return group.note("Only Nervi.app, installed, can keep a closed lid awake.");
    }
    if !prefs.keep_awake_lid_closed {
        return group.note("Closing the lid sleeps the computer.");
    }
    let selected = LidSound::ALL
        .iter()
        .position(|sound| *sound == prefs.keep_awake_lid_sound)
        .unwrap_or_default();
    group = group.row(picker(
        view,
        "lid-sound",
        "Sound When the Lid Closes",
        LidSound::ALL
            .iter()
            .map(|sound| sound.key().into())
            .collect(),
        selected,
        theme,
        cx,
        |_, index, cx| {
            SettingsWindow::write(
                cx,
                [("keepAwakeLidSound", json!(LidSound::ALL[index].key()))],
            );
        },
    ));
    if helper == LoginItem::NeedsApproval {
        group = group
            .tone_note(
                "Allow Nervi in System Settings → General → Login Items so its helper can keep a closed lid awake.",
                Tone::Danger,
            )
            .button(button(
                "helper-login-items",
                "Open Login Items",
                true,
                theme,
                cx,
                |_, _| login_item::open_login_items(),
            ));
    } else {
        group = group.note("A closed lid stays awake while agents work. Without a sound, the computer is going to sleep.");
    }
    match &view.helper_error {
        Some(error) => group.tone_note(
            format!("Could not change the helper: {error}"),
            Tone::Danger,
        ),
        None => group,
    }
}

fn pause(
    group: Group,
    prefs: Preferences,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Group {
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let choices: &[Pause] = if prefs.keep_awake_paused_until > now {
        &[Pause::Resume]
    } else {
        &[Pause::HalfHour, Pause::Hour, Pause::Tomorrow]
    };
    choices.iter().fold(group, |group, choice| {
        let choice = *choice;
        group.button(button(
            choice.id(),
            choice.title(),
            true,
            theme,
            cx,
            move |_, cx| crate::keep_awake::pause(cx, choice),
        ))
    })
}

/// What Nervi is doing about sleep right now, in a sentence.
fn state(decision: Option<Decision>) -> String {
    match decision {
        Some(Decision::Working(1)) => "Keeping this computer awake: 1 agent is working.".into(),
        Some(Decision::Working(n)) => {
            format!("Keeping this computer awake: {n} agents are working.")
        }
        Some(Decision::Asked(until)) => format!(
            "Keeping this computer awake until {} for an agent’s question.",
            local_time(until.unix_timestamp())
        ),
        Some(Decision::Paused(until)) => {
            format!("Paused until {}.", local_time(until.unix_timestamp()))
        }
        Some(Decision::LowBattery) => {
            format!(
                "The battery is at {LOW_BATTERY_PERCENT}% or less: the computer sleeps as usual."
            )
        }
        Some(Decision::Hot) => "The computer is running hot: it sleeps as usual.".into(),
        Some(Decision::Offline) => {
            "Nervi cannot reach its hub: the computer sleeps as usual.".into()
        }
        Some(Decision::Idle | Decision::Off) | None => {
            "No agent on this computer is working: it sleeps as usual.".into()
        }
    }
}

fn ask_title(minutes: i64) -> String {
    match minutes {
        0 => "Don’t Wait".into(),
        1 => "1 Minute".into(),
        _ => format!("{minutes} Minutes"),
    }
}

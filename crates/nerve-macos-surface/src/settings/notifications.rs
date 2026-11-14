//! Notifications: what this Mac banners for, when it keeps quiet, and which
//! surface the hub lets banner when several are open. The hub decides each
//! banner (CLAUDE.md invariant 7); these are only the preferences it reads.

use std::collections::BTreeSet;

use gpui::{AnyElement, Context};
use nerve_surface_core::{notify::NotifyPolicy, store::JobsSnapshot};
use serde_json::json;

use super::{
    SettingsWindow,
    controls::{Group, picker, stepper, toggle},
    stored::Stored,
    theme::Theme,
};

/// `SettingsStore`'s quiet-hours defaults, in minutes after midnight.
const DND_START: i64 = 22 * 60;
const DND_END: i64 = 8 * 60;
const DND_STEP: i64 = 30;
const DAY: i64 = 24 * 60;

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
    view: &SettingsWindow,
    stored: &Stored,
    snapshot: &JobsSnapshot,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Vec<Group> {
    let mut groups = vec![
        delivery(stored, theme, cx),
        events(stored, theme, cx),
        quiet_hours(stored, theme, cx),
        broadcast(view, snapshot, theme, cx),
    ];
    let (producers, projects) = known(snapshot);
    if !producers.is_empty() {
        groups.push(
            muted(
                "Muted Producers",
                "mutedSourceIds",
                producers,
                stored,
                theme,
                cx,
            )
            .note("Producers that have reported since the hub started."),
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

fn delivery(stored: &Stored, theme: Theme, cx: &mut Context<SettingsWindow>) -> Group {
    Group::new("Delivery")
        .row(toggle(
            "pause",
            "Pause Notifications",
            stored.flag("notificationsPaused", false),
            true,
            theme,
            cx,
            |_, on, cx| SettingsWindow::write(cx, [("notificationsPaused", json!(on))]),
        ))
        .row(toggle(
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
    let paused = stored.flag("notificationsPaused", false);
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
            group = group.row(stepper(
                id,
                name,
                clock(minutes),
                (true, true),
                theme,
                cx,
                move |_, up, cx| {
                    SettingsWindow::write(cx, [(key, json!(step_clock(minutes, up)))]);
                },
            ));
        }
        group = group.note("Banners wait until quiet hours end, every day.");
    }
    group
}

fn broadcast(
    view: &SettingsWindow,
    snapshot: &JobsSnapshot,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Group {
    let single = snapshot.notify.policy != NotifyPolicy::All;
    let mut group = Group::new("Several Surfaces").row(picker(
        view,
        "policy",
        "Banners Come From",
        vec!["One Surface".into(), "Every Surface".into()],
        usize::from(!single),
        theme,
        cx,
        |this, index, cx| this.set_notify_policy(index == 0, cx),
    ));
    if single && let Some(owner) = snapshot.notify.owner.as_deref() {
        group = group.note(format!("Showing banners now: {}.", surface_name(owner)));
    }
    group.note("With one surface, the hub picks a single open app to banner, so the same ask is not shown twice.")
}

/// A surface's label as a person knows the app.
fn surface_name(label: &str) -> &str {
    match label {
        "macos" => "Nerve on this Mac",
        "tether" => "Tether",
        "vscode" => "VS Code",
        "tmux" => "tmux",
        other => other,
    }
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
    fn a_surface_is_named_as_its_app() {
        assert_eq!(surface_name("macos"), "Nerve on this Mac");
        assert_eq!(surface_name("vscode"), "VS Code");
        assert_eq!(surface_name("newcomer"), "newcomer");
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
}

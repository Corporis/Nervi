//! Machines and About.

use gpui::{AnyElement, ClipboardItem, Context, FontWeight, div, img, prelude::*, px};
use nervi_surface_core::{hub::BASE_URL, store::JobsSnapshot};

use super::{
    SettingsWindow,
    controls::{FOOTNOTE, Group, Tone, button, detail, switch, value},
    machines::{Health, Link, Machine, local_name},
    theme::Theme,
};
use crate::panel::SETUP_GUIDE_URL;

const VERSION: &str = env!("CARGO_PKG_VERSION");

pub(super) fn machines(
    view: &SettingsWindow,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Vec<Group> {
    let this_mac = Group::new("This Computer")
        .row(value(local_name(), "Always Available", theme))
        .note("Jobs on this computer report under its own name. Any other name a job reports is shown as it is.");
    let mut hosts = Group::new("SSH Hosts");
    if let Some(error) = &view.hub_error {
        hosts = hosts.tone_note(error.clone(), Tone::Danger);
    }
    match &view.machines {
        None => hosts = hosts.row(value("Loading…", "", theme)),
        Some(Err(error)) => {
            hosts = hosts.tone_note(format!("Could not reach the hub: {error}"), Tone::Danger);
        }
        Some(Ok(list)) if list.is_empty() => {
            hosts = hosts.row(value("No SSH hosts found.", "", theme));
        }
        Some(Ok(list)) => {
            let rows: Vec<AnyElement> = list
                .iter()
                .map(|machine| {
                    let switching = view.switching.contains(&machine.id);
                    host_row(machine, switching, theme, cx)
                })
                .collect();
            hosts = hosts.rows(rows);
            for machine in list {
                if machine.link() == Link::Failed
                    && let Some(error) = machine.error.as_deref()
                {
                    hosts = hosts.tone_note(format!("{}: {error}", machine.host), Tone::Danger);
                }
            }
        }
    }
    let reloading = view.discovering;
    hosts = hosts
        .button(button(
            "discover",
            if reloading { "Reading…" } else { "Read ~/.ssh/config Again" },
            !reloading,
            theme,
            cx,
            |this, cx| this.discover(cx),
        ))
        .note("Hosts come from ~/.ssh/config. Turn one on and the hub keeps a tunnel to it. If it asks for a one-time code, run ssh with its name in Terminal first.");
    vec![this_mac, hosts]
}

/// `switching`: the switch was flipped and the hub has not answered yet; it
/// shows where it is going, and a second click waits.
fn host_row(
    machine: &Machine,
    switching: bool,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> AnyElement {
    let link = machine.link();
    let color = match link {
        Link::Connected => theme.success,
        Link::Connecting => theme.warning,
        Link::Failed => theme.danger,
        Link::Idle => theme.secondary,
    };
    let on = machine.enabled != switching;
    let (words, color) = match (switching, on) {
        (true, true) => (Link::Connecting.title(), theme.warning),
        (true, false) => ("Turning Off…", theme.secondary),
        (false, true) => (link.title(), color),
        (false, false) => ("Off", color),
    };
    let state = div()
        .flex_none()
        .text_size(px(FOOTNOTE))
        .text_color(color)
        .child(words);
    let target = machine.clone();
    let key = format!("machine-{}", machine.id);
    detail(
        machine.host.clone(),
        machine.address(),
        [state.into_any_element()],
        theme,
    )
    .child(switch(on, theme))
    .id(gpui::ElementId::Name(key.clone().into()))
    .debug_selector(move || key.clone())
    .role(gpui::Role::Switch)
    .aria_label(gpui::SharedString::from(machine.host.clone()))
    .aria_toggled(if on {
        gpui::Toggled::True
    } else {
        gpui::Toggled::False
    })
    .tab_index(0)
    .cursor_pointer()
    .focus_visible(move |style| style.border_color(theme.accent))
    .when(switching, |row| row.opacity(0.7))
    .on_click(cx.listener(move |this, _, _, cx| this.set_enabled(target.clone(), !on, cx)))
    .into_any_element()
}

/// What About says about the hub.
fn hub_words(health: Option<&Result<Health, String>>) -> String {
    match health {
        None => "Checking…".into(),
        Some(Ok(health)) => format!(
            "Running · version {} · protocol {} · {} connected",
            health.version, health.protocol, health.watchers
        ),
        Some(Err(_)) => "Not running".into(),
    }
}

/// Everything a bug report needs, and no job's words: no names, prompts or
/// paths.
fn diagnostics(
    health: Option<&Result<Health, String>>,
    snapshot: &JobsSnapshot,
    os: &str,
) -> String {
    let hub = match health {
        Some(Ok(health)) => format!(
            "version {}, protocol {}, {} connected",
            health.version, health.protocol, health.watchers
        ),
        Some(Err(error)) => format!("unreachable ({error})"),
        None => "not checked".into(),
    };
    let machines: Vec<String> = snapshot
        .machines
        .iter()
        .map(|machine| machine["state"].as_str().unwrap_or("unknown").to_owned())
        .collect();
    [
        format!("Nervi {VERSION}"),
        format!("{OS_NAME} {os}"),
        format!("Hub: {hub} at {BASE_URL}"),
        format!(
            "Stream: {}{}",
            if snapshot.offline { "offline" } else { "live" },
            snapshot
                .problem
                .as_ref()
                .map(|problem| format!(" ({problem:?})"))
                .unwrap_or_default()
        ),
        format!(
            "Jobs: {} ({} active), revision {}",
            snapshot.jobs.len(),
            snapshot.summary.total,
            snapshot.revision
        ),
        format!(
            "Remote machines: {}",
            if machines.is_empty() {
                "none".into()
            } else {
                machines.join(", ")
            }
        ),
        format!("Logs: {}", nervi_surface_core::log::dir().display()),
    ]
    .join("\n")
}

/// `sw_vers -productVersion`, or "unknown".
#[cfg(windows)]
const OS_NAME: &str = "Windows";
#[cfg(target_os = "macos")]
const OS_NAME: &str = "macOS";

#[cfg(windows)]
fn os_version() -> String {
    windows_registry::LOCAL_MACHINE
        .open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .and_then(|key| key.get_string("CurrentBuildNumber"))
        .map(|build| format!("build {build}"))
        .unwrap_or_else(|_| "unknown".into())
}
#[cfg(target_os = "macos")]
fn os_version() -> String {
    std::process::Command::new("/usr/bin/sw_vers")
        .arg("-productVersion")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|version| version.trim().to_owned())
        .unwrap_or_else(|| "unknown".into())
}

pub(super) fn about(
    view: &SettingsWindow,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Vec<AnyElement> {
    let heading = div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(6.))
        .pt(px(8.))
        .child(img("logo.png").size(px(88.)))
        .child(
            div()
                .text_size(px(20.))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Nervi"),
        )
        .child(
            div()
                .text_size(px(FOOTNOTE))
                .text_color(theme.secondary)
                .child(format!("Version {VERSION}")),
        )
        .child(
            div()
                .pt(px(4.))
                .max_w(px(380.))
                .text_center()
                .text_color(theme.secondary)
                .child("A quiet menu-bar pulse for agents, builds and long-running work."),
        )
        .into_any_element();
    let health = view.health.as_ref();
    let hub_color = match health {
        Some(Ok(_)) => theme.success,
        Some(Err(_)) => theme.danger,
        None => theme.secondary,
    };
    let facts = Group::default()
        .row(
            detail(
                "Private by Design",
                "Jobs and their timelines stay in memory. Only settings are saved on this computer.",
                [],
                theme,
            )
            .into_any_element(),
        )
        .row(
            detail("Nervi Hub", hub_words(health), [], theme)
                .child(
                    div()
                        .flex_none()
                        .text_size(px(FOOTNOTE))
                        .text_color(hub_color)
                        .child(if matches!(health, Some(Ok(_))) { "●" } else { "○" }),
                )
                .into_any_element(),
        )
        .button(button("welcome", "Show Welcome Tips", true, theme, cx, |_, cx| {
            SettingsWindow::write(cx, [("hasCompletedFirstRun", serde_json::json!(false))]);
            cx.defer(crate::app::show_panel);
        }))
        .button(button("handbook", "Handbook", true, theme, cx, |_, cx| {
            cx.open_url(SETUP_GUIDE_URL);
        }))
        .button(button("logs", "Open Logs Folder", true, theme, cx, |_, cx| {
            let dir = nervi_surface_core::log::dir();
            cx.open_url(&format!("file://{}", dir.display()));
        }))
        .button(button(
            "diagnostics",
            if view.diagnostics_copied {
                "Copied"
            } else {
                "Copy Diagnostics"
            },
            true,
            theme,
            cx,
            |this, cx| {
                let snapshot = crate::app::snapshot(cx);
                let text = diagnostics(this.health.as_ref(), &snapshot, &os_version());
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                this.diagnostics_copied = true;
                cx.notify();
            },
        ))
        .note("Diagnostics name versions, connection states and counts — never a job's name, prompt or path.")
        .render(theme);
    vec![heading, facts]
}

#[cfg(test)]
mod tests {
    use super::*;
    use nervi_surface_core::testkit;
    use serde_json::json;

    #[test]
    fn diagnostics_carry_versions_and_counts_but_no_job_s_words() {
        let snapshot = JobsSnapshot {
            jobs: testkit::jobs(json!([
                {"id": "a", "name": "secret-project", "extensions": {"lastPrompt": "my password"}}
            ])),
            ..JobsSnapshot::default()
        };
        let health = Ok(Health {
            version: "0.1.0".into(),
            protocol: 2,
            watchers: 2,
        });
        let text = diagnostics(Some(&health), &snapshot, "26.1");
        assert!(text.contains(VERSION) && text.contains(&format!("{OS_NAME} 26.1")));
        assert!(text.contains("version 0.1.0, protocol 2"));
        assert!(text.contains("Jobs: 1"));
        assert!(!text.contains("secret-project") && !text.contains("password"));
    }

    #[test]
    fn about_says_whether_the_hub_runs() {
        assert_eq!(hub_words(None), "Checking…");
        assert_eq!(hub_words(Some(&Err("down".into()))), "Not running");
    }
}

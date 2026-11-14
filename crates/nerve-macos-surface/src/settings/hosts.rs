//! Machines and About.

use gpui::{AnyElement, Context, FontWeight, div, img, prelude::*, px};
use nerve_surface_core::hub::BASE_URL;

use super::{
    SettingsWindow,
    controls::{FOOTNOTE, Group, Tone, button, detail, switch, value},
    machines::{Link, Machine, local_name},
    theme::Theme,
};

pub(super) fn machines(
    view: &SettingsWindow,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Vec<Group> {
    let this_mac = Group::new("This Mac")
        .row(value(local_name(), "Always Available", theme))
        .note("Jobs on this Mac report under its own name. Any other name a job reports is shown as it is.");
    let mut hosts = Group::new("SSH Hosts");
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
                .map(|machine| host_row(machine, theme, cx))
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

fn host_row(machine: &Machine, theme: Theme, cx: &mut Context<SettingsWindow>) -> AnyElement {
    let link = machine.link();
    let color = match link {
        Link::Connected => theme.success,
        Link::Connecting => theme.warning,
        Link::Failed => theme.danger,
        Link::Idle => theme.secondary,
    };
    let on = machine.enabled;
    let state = div()
        .flex_none()
        .text_size(px(FOOTNOTE))
        .text_color(color)
        .child(if on { link.title() } else { "Off" });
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
    .on_click(cx.listener(move |this, _, _, cx| this.set_enabled(target.clone(), !on, cx)))
    .into_any_element()
}

pub(super) fn about(theme: Theme, cx: &mut Context<SettingsWindow>) -> Vec<AnyElement> {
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
                .child("Nerve"),
        )
        .child(
            div()
                .text_size(px(FOOTNOTE))
                .text_color(theme.secondary)
                .child(format!("Version {}", env!("CARGO_PKG_VERSION"))),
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
    let facts = Group::default()
        .row(
            detail(
                "Private by Design",
                "Jobs, timelines and pending actions stay in memory. Only settings are saved on this Mac.",
                [],
                theme,
            )
            .into_any_element(),
        )
        .row(detail("Local Endpoint", format!("{BASE_URL}/v1/snapshot"), [], theme).into_any_element())
        .button(button("welcome", "Show Welcome Tips", true, theme, cx, |_, cx| {
            SettingsWindow::write(cx, [("hasCompletedFirstRun", serde_json::json!(false))]);
            cx.defer(crate::app::show_panel);
        }))
        .render(theme);
    vec![heading, facts]
}

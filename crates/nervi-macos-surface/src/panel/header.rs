//! The toolbar and the footer showing the current grouping and counts.
//!
//! Every control has hover text and a spoken label, and is a Tab stop.

use gpui::{Context, Div, FontWeight, Role, SharedString, Stateful, div, prelude::*, px, svg};
use nervi_surface_core::status::StatusClass;

use super::{
    Panel,
    connection::Connection,
    row::{ICON_SIZE, SLOT_SIZE, status_color},
    theme::Theme,
    tooltip::tip,
};
use crate::{
    app::{show_settings, update_preferences},
    preferences::GroupMode,
};

const REFRESH_PATH: &str = "/v1/refresh";
pub(super) const CLEAR_PATH: &str = "/v1/clear";
/// What a count shows while there is no live hub to count.
const NO_COUNT: &str = "–";
pub(crate) const BAR_HEIGHT: f32 = 54.;

/// One header button: its id, icon, spoken label and hover text.
struct Tool {
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    help: &'static str,
}

const REFRESH: Tool = Tool {
    id: "refresh",
    icon: "refresh.svg",
    label: "Refresh",
    help: "Ask the hub to reap dead jobs and republish",
};
const CLEAR: Tool = Tool {
    id: "clear",
    icon: "clear.svg",
    label: "Clear",
    help: "Clear this machine's jobs (remote machines keep theirs)",
};
const SETTINGS: Tool = Tool {
    id: "settings",
    icon: "settings.svg",
    label: "Settings",
    help: if cfg!(windows) {
        "Settings (Ctrl+,)"
    } else {
        "Settings (⌘,)"
    },
};

/// A header count: its words, and whether it is the live figure.
#[derive(Debug, PartialEq, Eq)]
struct Metric {
    count: String,
    help: String,
    live: bool,
}

/// Running is unknown without a live hub. A retained attention count is
/// still worth seeing, but it says it is the last received one.
fn metrics(running: usize, attention: usize, connection: Connection) -> (Metric, Option<Metric>) {
    let live = connection.is_live();
    let running = if live {
        Metric {
            count: running.to_string(),
            help: format!("{running} running"),
            live,
        }
    } else {
        Metric {
            count: NO_COUNT.into(),
            help: "Running count unavailable until the hub reconnects".into(),
            live,
        }
    };
    let attention = (attention > 0).then(|| Metric {
        count: attention.to_string(),
        help: if live {
            format!("{attention} need attention")
        } else {
            format!("{attention} needed attention in the last received status")
        },
        live,
    });
    (running, attention)
}

impl Panel {
    pub(super) fn header(&self, connection: Connection, theme: Theme, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .border_b_1()
            .border_color(theme.rule)
            .child(self.toolbar(connection, theme, cx))
            .when(self.group_picker, |header| {
                header.child(self.group_picker(theme, cx))
            })
    }

    fn toolbar(&self, connection: Connection, theme: Theme, cx: &Context<Self>) -> Div {
        let total = self.snapshot.summary.tally().total();
        let can_request = !self.request_pending;
        let can_clear = can_request && connection.is_live() && total > 0;
        div()
            .flex()
            .items_center()
            .h(px(BAR_HEIGHT))
            .pl(px(12.))
            .pr(px(10.))
            .gap(px(4.))
            .child(gpui::img("logo.png").size(px(26.)))
            .child(
                div()
                    .pl(px(4.))
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Nervi"),
            )
            .when(connection.is_live(), |bar| {
                bar.child(
                    div()
                        .pl(px(5.))
                        .truncate()
                        .text_size(px(12.))
                        .text_color(theme.secondary)
                        .child(format!(
                            "{} {}",
                            total,
                            if total == 1 { "job" } else { "jobs" }
                        )),
                )
            })
            .child(div().flex_1())
            .child(self.group_tool(theme, cx))
            .child(
                request_tool(REFRESH, can_request, self.request_pending, theme).when(
                    can_request,
                    |button| {
                        button.on_click(cx.listener(|panel, _, _, cx| {
                            panel.request(REFRESH_PATH, Some(super::REFRESHED), cx)
                        }))
                    },
                ),
            )
            .child(
                request_tool(CLEAR, can_clear, false, theme).when(can_clear, |button| {
                    button.on_click(cx.listener(|panel, _, _, cx| panel.clear(cx)))
                }),
            )
            .child(
                tool(SETTINGS, theme, true)
                    .tooltip(tip(SETTINGS.help))
                    .on_click(cx.listener(|_, _, _, cx| cx.defer(show_settings))),
            )
    }

    fn group_tool(&self, theme: Theme, cx: &Context<Self>) -> Stateful<Div> {
        let mode = self.grouping.title();
        let group = Tool {
            id: "group",
            icon: "group.svg",
            label: "Group by",
            help: "",
        };
        tool(group, theme, true)
            .aria_value(mode)
            .aria_expanded(self.group_picker)
            .tooltip(tip(format!("Group by {mode}")))
            .on_click(cx.listener(|panel, _, _, cx| {
                panel.group_picker = !panel.group_picker;
                cx.notify();
            }))
    }

    fn group_picker(&self, theme: Theme, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .justify_end()
            .gap_1()
            .px_3()
            .pb_2()
            .children(GroupMode::ALL.into_iter().map(|mode| {
                let selected = self.grouping == mode;
                div()
                    .id(mode.title())
                    .role(Role::RadioButton)
                    .aria_label(mode.title())
                    .aria_selected(selected)
                    .tab_index(0)
                    .cursor_pointer()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_size(px(11.))
                    .child(mode.title())
                    .when(selected, |item| item.bg(theme.selected))
                    .when(!selected, |item| {
                        item.hover(move |item| item.bg(theme.hover))
                    })
                    .focus_visible(move |item| item.bg(theme.focus))
                    .on_click(cx.listener(move |panel, _, _, cx| {
                        update_preferences(cx, |prefs| prefs.panel_group_mode = mode);
                        panel.group_picker = false;
                        cx.notify();
                    }))
            }))
    }

    pub(super) fn footer(&self, connection: Connection, theme: Theme) -> Div {
        let tally = self.snapshot.summary.tally();
        let (running, attention) = metrics(tally.running, tally.attention, connection);
        div()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .h(px(super::RESIZE_FOOTER_HEIGHT))
            .flex()
            .items_center()
            .pl(px(18.))
            .pr(px(28.))
            .gap(px(6.))
            .text_size(px(12.))
            .text_color(theme.secondary)
            .child(
                svg()
                    .path("group.svg")
                    .size(px(14.))
                    .text_color(theme.secondary),
            )
            .child(self.grouping.title())
            .child(div().flex_1())
            .child(self.metric(
                "running",
                "running.svg",
                running,
                StatusClass::Running,
                theme,
            ))
            .children(attention.map(|attention| {
                self.metric(
                    "attention",
                    "attention.svg",
                    attention,
                    StatusClass::Attention,
                    theme,
                )
            }))
    }

    fn metric(
        &self,
        id: &'static str,
        icon: &'static str,
        metric: Metric,
        status: StatusClass,
        theme: Theme,
    ) -> Stateful<Div> {
        let color = if metric.live {
            theme.status_ink(status_color(self.palette, status, theme.dark))
        } else {
            theme.secondary
        };
        let help = SharedString::from(metric.help);
        div()
            .id(id)
            .aria_label(help.clone())
            .tooltip(tip(help))
            .flex()
            .items_center()
            .gap(px(2.))
            .text_color(color)
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(12.))
            .child(
                div()
                    .size(px(SLOT_SIZE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(svg().path(icon).size(px(ICON_SIZE)).text_color(color)),
            )
            .child(metric.count)
    }
}

/// A tool that asks the hub for something; inert while `enabled` is false,
/// and saying so while its own request runs.
fn request_tool(spec: Tool, enabled: bool, pending: bool, theme: Theme) -> Stateful<Div> {
    let help = if pending { WORKING } else { spec.help };
    tool(spec, theme, enabled).tooltip(tip(help))
}

/// A request tool's hover text while the hub works on it.
const WORKING: &str = "Working…";

/// An icon tool. The caller adds its hover text: GPUI takes one per element.
fn tool(spec: Tool, theme: Theme, enabled: bool) -> Stateful<Div> {
    div()
        .id(spec.id)
        .role(Role::Button)
        .aria_label(spec.label)
        .size(px(SLOT_SIZE))
        .rounded_md()
        .flex()
        .items_center()
        .justify_center()
        .when(enabled, |button| {
            button
                .tab_index(0)
                .cursor_pointer()
                .hover(move |button| button.bg(theme.hover))
                .focus_visible(move |button| button.bg(theme.focus))
        })
        .child(
            svg()
                .path(spec.icon)
                .size(px(ICON_SIZE))
                .text_color(if enabled {
                    theme.secondary
                } else {
                    theme.tertiary
                }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_say_what_they_count_and_never_pass_stale_as_live() {
        let (running, attention) = metrics(3, 2, Connection::Live);
        assert_eq!(running.help, "3 running");
        assert_eq!(
            attention.map(|metric| metric.help).as_deref(),
            Some("2 need attention")
        );

        let (running, attention) = metrics(3, 2, Connection::Lost);
        assert_eq!(running.count, NO_COUNT);
        let attention = attention.unwrap();
        assert!(!attention.live);
        assert!(attention.help.contains("last received"));

        assert!(metrics(3, 0, Connection::Live).1.is_none());
    }
}

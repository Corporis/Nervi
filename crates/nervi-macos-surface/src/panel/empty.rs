//! The panel with no rows: the empty state and its agent setup guide.
//!
//! A popup panel has no room for a second floating window, so the guide
//! opens inline under the button.

use gpui::{
    ClipboardItem, Context, Div, FontWeight, Rgba, Role, SharedString, Stateful, StyleRefinement,
    div, prelude::*, px, svg,
};
use nervi_surface_core::store::HubProblem;

use super::{Panel, connection::Connection, theme::Theme, tooltip::tip};
use crate::preferences::Preferences;

/// Where the handbook's setup steps live (the plugin's `homepage`).
pub(crate) const SETUP_GUIDE_URL: &str = "https://github.com/Corporis/Nervi#documentation";
const STATE_ICON_SIZE: f32 = 28.;
const GUIDE_WIDTH: f32 = 380.;
const MONOSPACE: &str = "Menlo";

/// The agents the guide has install commands for.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Agent {
    #[default]
    ClaudeCode,
    Codex,
}

impl Agent {
    const ALL: [Self; 2] = [Self::ClaudeCode, Self::Codex];

    fn title(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
        }
    }

    fn instruction(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Run these commands in Claude Code:",
            Self::Codex => "Run these commands in your terminal:",
        }
    }

    fn commands(self) -> &'static str {
        match self {
            Self::ClaudeCode => {
                "/plugin marketplace add Corporis/Nervi\n/plugin install nervi@nervi"
            }
            Self::Codex => {
                "codex plugin marketplace add Corporis/Nervi\ncodex plugin add nervi@nervi"
            }
        }
    }
}

/// The setup guide's state while the panel is open.
#[derive(Default)]
pub(super) struct SetupGuide {
    pub(super) open: bool,
    agent: Agent,
    copied: bool,
}

/// What the empty panel says: a title, a detail, and the hub's own words
/// when it explained why it could not start.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct EmptyCopy<'a> {
    pub(super) title: &'static str,
    pub(super) detail: &'static str,
    pub(super) alert: Option<&'a str>,
}

const RETRYING: &str = "Retrying automatically. Your agents can keep working.";

/// The empty panel's words. `ever_connected` is whether any hub answered in
/// this run; `problem` is why none can, when the reader knows.
pub(super) fn empty_copy(
    connection: Connection,
    seen_jobs: bool,
    ever_connected: bool,
    problem: Option<&HubProblem>,
) -> EmptyCopy<'_> {
    let copy = |title, detail| EmptyCopy {
        title,
        detail,
        alert: None,
    };
    match (connection, problem) {
        (Connection::Live, _) if seen_jobs => copy(
            "No active conversations",
            "New conversations will appear here automatically.",
        ),
        (Connection::Live, _) => copy(
            "Connect your first agent",
            "Connect your agent, then start a conversation to see its status here.",
        ),
        (Connection::Connecting, _) => copy(
            "Connecting to Nervi…",
            "Starting the Nervi hub. Your agents can keep working.",
        ),
        (Connection::Lost, Some(HubProblem::Missing)) => copy(
            "Nervi hub not found",
            "Nervi could not find nervi-hub on this Mac. Reinstall Nervi, or install nervi-hub, then choose Retry.",
        ),
        (Connection::Lost, Some(HubProblem::Failed(reason))) => EmptyCopy {
            alert: (!reason.is_empty()).then_some(reason.as_str()),
            ..copy("Nervi hub could not start", RETRYING)
        },
        (Connection::Lost, Some(HubProblem::Incompatible)) => copy(
            "Nervi hub needs an update",
            "The running hub is from another version of Nervi. Quit it, or restart this Mac, so this version can start its own.",
        ),
        (Connection::Lost, None) if ever_connected => copy(
            "Connection interrupted",
            "Reconnecting automatically. Your agents can keep working.",
        ),
        (Connection::Lost, None) => copy("Can't reach the Nervi hub", RETRYING),
    }
}

/// A bordered text button that Tab reaches.
pub(super) fn text_button(
    id: &'static str,
    label: impl Into<SharedString>,
    theme: Theme,
) -> Stateful<Div> {
    filled_button(id, label, theme, theme.surface, move |button| {
        button.bg(theme.hover)
    })
}

/// A text button on `fill`, styled by `hover` under the pointer. GPUI takes
/// one hover style per element, so a button with another fill is built here,
/// not by restyling a `text_button`.
pub(super) fn filled_button(
    id: &'static str,
    label: impl Into<SharedString>,
    theme: Theme,
    fill: Rgba,
    hover: impl Fn(StyleRefinement) -> StyleRefinement + 'static,
) -> Stateful<Div> {
    let label = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .tab_index(0)
        .px_3()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(theme.rule)
        .bg(fill)
        .cursor_pointer()
        .hover(hover)
        .focus_visible(move |button| button.border_color(theme.accent))
        .child(label)
}

impl Panel {
    pub(super) fn empty_state(
        &self,
        connection: Connection,
        theme: Theme,
        cx: &Context<Self>,
    ) -> Div {
        let seen = cx.global::<Preferences>().has_seen_jobs;
        let snapshot = &self.snapshot;
        let EmptyCopy {
            title,
            detail,
            alert,
        } = empty_copy(
            connection,
            seen,
            !snapshot.hub_instance_id.is_empty(),
            snapshot.problem.as_ref(),
        );
        let error = alert.map(str::to_owned);
        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .text_center()
            .children(error.map(|error| {
                div()
                    .text_size(px(11.))
                    .text_color(theme.danger)
                    .child(error)
            }))
            .child(
                svg()
                    .path(if connection.is_live() {
                        "pulse.svg"
                    } else {
                        "offline.svg"
                    })
                    .size(px(STATE_ICON_SIZE))
                    .text_color(theme.secondary),
            )
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.secondary)
                    .child(detail),
            )
            .child(self.empty_action(connection, theme, cx))
            .when(self.setup.open && connection.is_live(), |state| {
                state.child(self.setup_guide(theme, cx))
            })
    }

    fn empty_action(
        &self,
        connection: Connection,
        theme: Theme,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        if connection.is_live() {
            text_button("connect-agent", "Connect an agent", theme)
                .aria_expanded(self.setup.open)
                .on_click(cx.listener(|panel, _, _, cx| {
                    panel.setup.open = !panel.setup.open;
                    cx.notify();
                }))
        } else {
            text_button("retry", "Retry now", theme)
                .tooltip(tip("Reconnect to the hub now, starting it if needed"))
                .on_click(cx.listener(|panel, _, _, cx| panel.retry(cx)))
        }
    }

    /// The agent picker and install commands, also the coach's last page.
    pub(super) fn setup_guide(&self, theme: Theme, cx: &Context<Self>) -> Div {
        let agent = self.setup.agent;
        div()
            .w(px(GUIDE_WIDTH))
            .max_w_full()
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .text_left()
            .text_size(px(11.))
            .child(self.agent_picker(theme, cx))
            .child(agent.instruction())
            .child(div().font_family(MONOSPACE).child(agent.commands()))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        text_button("copy-commands", if self.setup.copied { "Copied" } else { "Copy commands" }, theme)
                            .on_click(cx.listener(move |panel, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(agent.commands().into()));
                                panel.setup.copied = true;
                                cx.notify();
                            })),
                    )
                    .child(
                        text_button("setup-guide", "Setup guide", theme)
                            .tooltip(tip(SETUP_GUIDE_URL))
                            .on_click(|_, _, cx| cx.open_url(SETUP_GUIDE_URL)),
                    ),
            )
            .child(div().text_color(theme.secondary).child(
                "Restart your agent after installation, then send a prompt. The first conversation appears automatically.",
            ))
    }

    fn agent_picker(&self, theme: Theme, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .gap_1()
            .children(Agent::ALL.into_iter().map(|agent| {
                div()
                    .id(agent.title())
                    .role(Role::RadioButton)
                    .aria_selected(self.setup.agent == agent)
                    .tab_index(0)
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(move |item| item.bg(theme.hover))
                    .when(self.setup.agent == agent, |item| {
                        item.bg(theme.selected)
                            .hover(move |item| item.bg(theme.selected))
                    })
                    .focus_visible(move |item| item.bg(theme.focus))
                    .child(agent.title())
                    .on_click(cx.listener(move |panel, _, _, cx| {
                        panel.setup.agent = agent;
                        panel.setup.copied = false;
                        cx.notify();
                    }))
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_empty_state_words_follow_connection_and_history() {
        let title = |connection, seen, ever| empty_copy(connection, seen, ever, None).title;
        assert_eq!(
            title(Connection::Live, false, true),
            "Connect your first agent"
        );
        assert_eq!(
            title(Connection::Live, true, true),
            "No active conversations"
        );
        assert_eq!(
            title(Connection::Connecting, true, false),
            "Connecting to Nervi…"
        );
        assert_eq!(
            title(Connection::Lost, false, true),
            "Connection interrupted"
        );
        assert_eq!(
            title(Connection::Lost, false, false),
            "Can't reach the Nervi hub",
            "a hub that never answered was not interrupted"
        );
    }

    #[test]
    fn a_known_problem_names_its_cause_and_only_the_hub_s_own_words_are_an_alert() {
        let missing = empty_copy(Connection::Lost, true, false, Some(&HubProblem::Missing));
        assert_eq!(missing.title, "Nervi hub not found");
        assert_eq!(missing.alert, None);

        let failed = HubProblem::Failed("port 17890 is occupied by another service".into());
        let failed = empty_copy(Connection::Lost, true, false, Some(&failed));
        assert_eq!(failed.title, "Nervi hub could not start");
        assert_eq!(
            failed.alert,
            Some("port 17890 is occupied by another service")
        );

        let old = empty_copy(
            Connection::Lost,
            true,
            true,
            Some(&HubProblem::Incompatible),
        );
        assert_eq!(old.title, "Nervi hub needs an update");

        let starting = empty_copy(
            Connection::Connecting,
            true,
            false,
            Some(&HubProblem::Missing),
        );
        assert_eq!(
            starting.title, "Connecting to Nervi…",
            "a problem waits out the grace like any drop"
        );
    }

    #[test]
    fn each_agent_has_its_own_install_commands() {
        assert!(Agent::ClaudeCode.commands().starts_with("/plugin"));
        assert!(Agent::Codex.commands().starts_with("codex"));
    }
}

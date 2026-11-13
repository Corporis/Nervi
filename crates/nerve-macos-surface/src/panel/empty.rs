//! The panel with no rows: Swift's empty state and its agent setup guide.
//!
//! Swift opens the guide in a popover; a popup panel has no room for a
//! second floating window, so it opens inline under the button instead.

use gpui::{
    ClipboardItem, Context, Div, FontWeight, Role, SharedString, Stateful, div, prelude::*, px, svg,
};

use super::{
    Panel,
    connection::{Connection, SeenJobs},
    header::REFRESH_PATH,
    theme::Theme,
    tooltip::tip,
};

/// Where the handbook's setup steps live (the plugin's `homepage`).
const SETUP_GUIDE_URL: &str = "https://github.com/Roy-Kid/nerve#documentation-website";
const STATE_ICON_SIZE: f32 = 28.;
const GUIDE_WIDTH: f32 = 380.;
const MONOSPACE: &str = "Menlo";

/// The agents the guide has install commands for, as `AgentSetupGuide`.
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
                "/plugin marketplace add Roy-Kid/nerve\n/plugin install nerve@nerve"
            }
            Self::Codex => {
                "codex plugin marketplace add Roy-Kid/nerve\ncodex plugin add nerve@nerve"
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

/// Title and detail, as `StatusPanelView.emptyState` words them.
fn empty_copy(connection: Connection, seen_jobs: bool) -> (&'static str, &'static str) {
    match (connection, seen_jobs) {
        (Connection::Live, true) => (
            "No active conversations",
            "New conversations will appear here automatically.",
        ),
        (Connection::Live, false) => (
            "Connect your first agent",
            "Connect your agent, then start a conversation to see its status here.",
        ),
        (Connection::Connecting, _) => (
            "Connecting to Nerve…",
            "Reconnecting automatically. Your agents can keep working.",
        ),
        (Connection::Lost, _) => (
            "Connection interrupted",
            "Reconnecting automatically. Your agents can keep working.",
        ),
    }
}

/// A bordered text button that Tab reaches.
pub(super) fn text_button(
    id: &'static str,
    label: impl Into<SharedString>,
    theme: Theme,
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
        .bg(theme.surface)
        .cursor_pointer()
        .hover(move |button| button.bg(theme.hover))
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
        let seen = cx.try_global::<SeenJobs>().is_some_and(|seen| seen.0);
        let (title, detail) = empty_copy(connection, seen);
        let error = (connection != Connection::Live)
            .then(|| self.snapshot.error.clone())
            .flatten();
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
                .tooltip(tip("Ask the hub to republish now"))
                .on_click(cx.listener(|panel, _, _, cx| panel.request(REFRESH_PATH, cx)))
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
                    .when(self.setup.agent == agent, |item| item.bg(theme.hover))
                    .hover(move |item| item.bg(theme.hover))
                    .focus_visible(move |item| item.border_1().border_color(theme.accent))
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
        assert_eq!(
            empty_copy(Connection::Live, false).0,
            "Connect your first agent"
        );
        assert_eq!(
            empty_copy(Connection::Live, true).0,
            "No active conversations"
        );
        assert_eq!(
            empty_copy(Connection::Connecting, true).0,
            "Connecting to Nerve…"
        );
        assert_eq!(
            empty_copy(Connection::Lost, false).0,
            "Connection interrupted"
        );
    }

    #[test]
    fn each_agent_has_its_own_install_commands() {
        assert!(Agent::ClaudeCode.commands().starts_with("/plugin"));
        assert!(Agent::Codex.commands().starts_with("codex"));
    }
}

//! The first-run coach, drawn in the panel: Swift's `FirstRunCoachView`, its
//! five pages and its optional demo, sized to the panel instead of a
//! 480×590 window.
//!
//! "Done" is `Preferences::has_completed_first_run`: the blob's flag OR the
//! preview's own `nerve.gpui.hasCompletedFirstRun`, which Nerve Settings
//! absorbs. Try Demo asks the hub to load its demo jobs (`POST /v1/demo`), the
//! same request Nerve.app makes; that is display data, not agent control.

use gpui::{Context, Div, FontWeight, Role, Stateful, div, prelude::*, px, rgb, svg};

use super::{Panel, empty::text_button, theme::Theme};
use crate::{app::update_preferences, preferences::Preferences};

const DEMO_PATH: &str = "/v1/demo";
const ICON_CIRCLE: f32 = 64.;
const ICON_SIZE: f32 = 28.;
const BODY_WIDTH: f32 = 340.;
const DOT: f32 = 6.;
const CURRENT_DOT: f32 = 16.;
const ON_ACCENT: u32 = 0xffffff;

struct Page {
    title: &'static str,
    body: &'static str,
    icon: &'static str,
}

/// Swift's pages, word for word.
const PAGES: [Page; 5] = [
    Page {
        title: "All running signals, one place",
        body: "Nerve does not run your agents. It gathers status from tools that send events to it.",
        icon: "pulse.svg",
    },
    Page {
        title: "The ribbon is the pulse",
        body: "Its length follows active work, while color reveals attention, failures, and healthy progress at a glance.",
        icon: "ribbon.svg",
    },
    Page {
        title: "Status is one click away",
        body: "Open Attention, Active, and Recent work from the menu bar. Select any row for details, activity, and actions.",
        icon: "group.svg",
    },
    Page {
        title: "Settings stay close by",
        body: "Right-click the ribbon to adjust status colors, notifications, and quiet hours, or to quit Nerve.",
        icon: "settings.svg",
    },
    Page {
        title: "Connect a local source",
        body: "Connect your agent, then start a conversation. Live status will appear automatically.",
        icon: "connect.svg",
    },
];
const LAST_PAGE: usize = PAGES.len() - 1;

/// A coach button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CoachAction {
    Skip,
    Back,
    Continue,
    Done,
    TryDemo,
}

impl CoachAction {
    fn label(self) -> &'static str {
        match self {
            Self::Skip => "Skip",
            Self::Back => "Back",
            Self::Continue => "Continue",
            Self::Done => "Done",
            Self::TryDemo => "Try Demo",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Skip => "coach-skip",
            Self::Back => "coach-back",
            Self::Continue => "coach-continue",
            Self::Done => "coach-done",
            Self::TryDemo => "coach-demo",
        }
    }
}

/// The leading button, and the trailing ones with the default action last.
fn actions(page: usize) -> (CoachAction, &'static [CoachAction]) {
    let leading = if page == 0 {
        CoachAction::Skip
    } else {
        CoachAction::Back
    };
    let trailing: &'static [CoachAction] = if page >= LAST_PAGE {
        &[CoachAction::Done, CoachAction::TryDemo]
    } else {
        &[CoachAction::Continue]
    };
    (leading, trailing)
}

/// What a key does in the coach: Return is the default action, and Escape
/// skips from the first page (Swift's `cancelAction`).
fn key_action(page: usize, key: &str) -> Option<CoachAction> {
    match key {
        "enter" => actions(page).1.last().copied(),
        "escape" if page == 0 => Some(CoachAction::Skip),
        _ => None,
    }
}

impl Panel {
    /// Whether the coach replaces the list.
    pub(super) fn coaching(cx: &Context<Self>) -> bool {
        !cx.global::<Preferences>().has_completed_first_run
    }

    /// Handle a coach key; `false` when the coach does not use it.
    pub(super) fn coach_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(action) = key_action(self.coach_page, key) else {
            return false;
        };
        self.coach_act(action, cx);
        true
    }

    fn coach_act(&mut self, action: CoachAction, cx: &mut Context<Self>) {
        match action {
            CoachAction::Back => self.coach_page = self.coach_page.saturating_sub(1),
            CoachAction::Continue => self.coach_page = (self.coach_page + 1).min(LAST_PAGE),
            CoachAction::Skip | CoachAction::Done => finish(cx),
            CoachAction::TryDemo => {
                finish(cx);
                self.request(DEMO_PATH, cx);
            }
        }
        cx.notify();
    }

    /// The coach, as the body's one scrolling item so fitting can measure it.
    pub(super) fn coach(&self, theme: Theme, cx: &Context<Self>) -> Stateful<Div> {
        let page = &PAGES[self.coach_page];
        let content = div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .px_4()
            .pt_3()
            .text_center()
            .child(coach_header(theme))
            .child(page_icon(page.icon, theme))
            .child(page_text(page, theme))
            .when(self.coach_page == LAST_PAGE, |content| {
                content.child(self.setup_guide(theme, cx))
            })
            .child(page_indicator(self.coach_page, theme))
            .child(self.coach_controls(theme, cx));
        div()
            .id("coach")
            .role(Role::Group)
            .aria_label("Welcome to Nerve")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(content)
    }

    fn coach_controls(&self, theme: Theme, cx: &Context<Self>) -> Div {
        let (leading, trailing) = actions(self.coach_page);
        let button = |action: CoachAction| {
            let primary = Some(&action) == trailing.last();
            coach_button(action, primary, theme)
                .on_click(cx.listener(move |panel, _, _, cx| panel.coach_act(action, cx)))
        };
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .py_3()
            .border_t_1()
            .border_color(theme.rule)
            .child(button(leading))
            .child(div().flex_1())
            .children(trailing.iter().copied().map(button))
    }
}

/// Mark the first run done: the preview's own key, never the blob.
fn finish(cx: &mut Context<Panel>) {
    update_preferences(cx, |prefs| prefs.has_completed_first_run = true);
}

fn coach_header(theme: Theme) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .child(div().font_weight(FontWeight::SEMIBOLD).child("Nerve"))
        .child(div().flex_1())
        .child(
            div()
                .text_size(px(11.))
                .text_color(theme.tertiary)
                .child("Welcome"),
        )
}

fn page_icon(icon: &'static str, theme: Theme) -> Div {
    div()
        .size(px(ICON_CIRCLE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(theme.focus)
        .child(
            svg()
                .path(icon)
                .size(px(ICON_SIZE))
                .text_color(theme.accent),
        )
}

fn page_text(page: &Page, theme: Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .child(
            div()
                .id("coach-title")
                .role(Role::Heading)
                .text_size(px(17.))
                .line_height(px(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(page.title),
        )
        .child(
            div()
                .max_w(px(BODY_WIDTH))
                .text_color(theme.secondary)
                .child(page.body),
        )
}

fn page_indicator(page: usize, theme: Theme) -> Stateful<Div> {
    div()
        .id("coach-steps")
        .flex()
        .gap(px(DOT))
        .aria_label(format!("Step {} of {}", page + 1, PAGES.len()))
        .children((0..PAGES.len()).map(|index| {
            let current = index == page;
            div()
                .h(px(DOT))
                .w(px(if current { CURRENT_DOT } else { DOT }))
                .rounded_full()
                .bg(if current { theme.accent } else { theme.rule })
        }))
}

/// A coach button; the default action is filled with the accent.
fn coach_button(action: CoachAction, primary: bool, theme: Theme) -> Stateful<Div> {
    let button = text_button(action.id(), action.label(), theme);
    if primary {
        button
            .bg(theme.accent)
            .border_color(theme.accent)
            .text_color(rgb(ON_ACCENT))
            .hover(move |button| button.bg(theme.accent).opacity(0.9))
    } else {
        button
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_page_skips_the_middle_continues_and_the_last_offers_the_demo() {
        assert_eq!(
            actions(0),
            (CoachAction::Skip, &[CoachAction::Continue][..])
        );
        assert_eq!(
            actions(2),
            (CoachAction::Back, &[CoachAction::Continue][..])
        );
        assert_eq!(
            actions(LAST_PAGE),
            (
                CoachAction::Back,
                &[CoachAction::Done, CoachAction::TryDemo][..]
            )
        );
    }

    #[test]
    fn return_takes_the_default_action_and_escape_skips_only_from_the_start() {
        assert_eq!(key_action(0, "enter"), Some(CoachAction::Continue));
        assert_eq!(key_action(LAST_PAGE, "enter"), Some(CoachAction::TryDemo));
        assert_eq!(key_action(0, "escape"), Some(CoachAction::Skip));
        assert_eq!(key_action(1, "escape"), None);
        assert_eq!(key_action(0, "space"), None);
    }

    #[test]
    fn every_page_has_words_and_an_icon() {
        for page in &PAGES {
            assert!(!page.title.is_empty() && !page.body.is_empty());
            assert!(page.icon.ends_with(".svg"));
        }
    }
}

//! The panel under the menu bar item: state, requests, and the frame it draws.
//!
//! What it lists is [`list`]; the bar above the rows is [`header`]; one row
//! is [`row`] and what it expands into is [`details`]; no rows is [`empty`];
//! the first run is [`coach`]; whether the rows are live is [`connection`];
//! how big the window is is [`sizing`]; its colours are [`theme`].

mod clock;
mod coach;
pub(crate) mod connection;
mod details;
mod empty;
mod header;
mod hook;
pub(crate) mod list;
pub(crate) mod row;
mod sizing;
pub(crate) mod theme;
mod tooltip;

pub(crate) use hook::{RowActions, install_row_actions};

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use gpui::{
    AnyElement, Context, Div, FocusHandle, FontWeight, KeyDownEvent, Role, ScrollHandle,
    SharedString, Window, div, prelude::*, px, svg,
};
use nerve_surface_core::{
    action::RowAction,
    frame::JobView,
    hub::{HttpMethod, Hub},
    store::JobsSnapshot,
};
use time::OffsetDateTime;

use self::{
    connection::{Connection, OfflineSince, SeenJobs},
    empty::SetupGuide,
    list::{PanelItem, Step},
    sizing::{NativePanel, ResizeDrag},
    theme::{Display, Theme},
};
use crate::{
    app::{panel_dismissed, show_settings},
    preferences::{GroupMode, MemberVisibility, Palette, Preferences},
};

pub(crate) const PANEL_TITLE: &str = "Nerve GPUI";
pub(crate) const COMPACT_START_HEIGHT: f32 = 92.;
const RESIZE_FOOTER_HEIGHT: f32 = 13.;
const AGE_REFRESH: Duration = Duration::from_secs(1);
/// How long an action's result ("Copied", "Nothing opened it") stays up.
const MESSAGE_TTL: Duration = Duration::from_secs(4);
const OFFLINE_NOTICE: &str = "Connection interrupted · showing last received status";
const NOTICE_ICON_SIZE: f32 = 12.;

pub(crate) struct Panel {
    snapshot: Arc<JobsSnapshot>,
    palette: Palette,
    grouping: GroupMode,
    group_picker: bool,
    request_pending: bool,
    /// Why the last Refresh or Clear failed, until a live frame arrives.
    request_error: Option<String>,
    /// The last row action's result, and when it happened.
    message: Option<(String, Instant)>,
    setup: SetupGuide,
    /// The first-run coach's page, while it shows.
    coach_page: usize,
    focused: Option<SharedString>,
    expanded: Option<SharedString>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    drag: Option<ResizeDrag>,
    native: NativePanel,
}

impl Panel {
    pub(crate) fn new(
        snapshot: Arc<JobsSnapshot>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        window.set_background_appearance(Display::current().window_background());
        Self::observe(window, cx);
        note_seen_jobs(&snapshot, cx);
        let prefs = *cx.global::<Preferences>();
        Self {
            snapshot,
            palette: prefs.status_colors,
            grouping: prefs.panel_group_mode,
            group_picker: false,
            request_pending: false,
            request_error: None,
            message: None,
            setup: SetupGuide::default(),
            coach_page: 0,
            focus,
            focused: None,
            expanded: None,
            scroll: ScrollHandle::new(),
            drag: None,
            native: NativePanel::default(),
        }
    }

    fn observe(window: &mut Window, cx: &mut Context<Self>) {
        cx.observe_window_activation(window, |_, window, cx| {
            if !window.is_window_active() {
                window.remove_window();
                panel_dismissed(cx);
            }
        })
        .detach();
        // Ages, the offline grace and messages are computed at render; without
        // a tick they freeze between frames.
        cx.spawn(async move |panel, cx| {
            loop {
                cx.background_executor().timer(AGE_REFRESH).await;
                if panel.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.observe_window_appearance(window, |_, _, cx| cx.notify())
            .detach();
        cx.observe_global::<Preferences>(|panel, cx| {
            let prefs = cx.global::<Preferences>();
            panel.palette = prefs.status_colors;
            panel.grouping = prefs.panel_group_mode;
            cx.notify();
        })
        .detach();
    }

    pub(crate) fn replace_snapshot(&mut self, snapshot: Arc<JobsSnapshot>, cx: &mut Context<Self>) {
        if self.snapshot.hub_instance_id != snapshot.hub_instance_id {
            self.expanded = None;
            self.focused = None;
        } else {
            let contains =
                |id: &SharedString| snapshot.jobs.iter().any(|job| &list::row_id(job) == id);
            self.expanded.take_if(|id| !contains(id));
            self.focused.take_if(|id| !contains(id));
        }
        if is_live(&snapshot) {
            self.request_error = None;
        }
        note_seen_jobs(&snapshot, cx);
        self.snapshot = snapshot;
        cx.notify();
    }

    /// Expand the row of `job_id` and scroll to it: a clicked notification
    /// shows its job. A member's group opens with it.
    pub(crate) fn reveal(&mut self, job_id: &str, cx: &mut Context<Self>) {
        let Some(job) = self.snapshot.jobs.iter().find(|job| job.id == job_id) else {
            tracing::warn!(
                job = job_id,
                "a clicked notification's job is not in the panel"
            );
            return;
        };
        let id = list::row_id(job);
        self.focused = Some(id.clone());
        self.expanded = Some(id.clone());
        let items = self.items(cx.global::<Preferences>().panel_member_visibility);
        if let Some(index) = list::row_index(&items, &id) {
            self.scroll.scroll_to_item(index);
        }
        cx.notify();
    }

    fn toggle_details(&mut self, id: SharedString, cx: &mut Context<Self>) {
        self.focused = Some(id.clone());
        self.expanded = if self.expanded.as_ref() == Some(&id) {
            None
        } else {
            Some(id)
        };
        cx.notify();
    }

    /// Open, Copy or Log for a row. A navigation that landed somewhere
    /// closes the panel; anything else leaves its result on screen.
    fn run_row_action(
        &mut self,
        job: &JobView,
        action: RowAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let outcome = hook::perform(job, action, cx);
        if outcome.opened {
            window.remove_window();
            return;
        }
        self.message = Some((outcome.message, Instant::now()));
        cx.notify();
    }

    fn items(&self, members: MemberVisibility) -> Vec<PanelItem<'_>> {
        let jobs = &self.snapshot.jobs;
        let sections = list::sections(jobs, self.grouping, OffsetDateTime::now_utc());
        list::items(jobs, sections, members, self.expanded.as_ref())
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let key = keystroke.key.as_str();
        // A focused coach button handles its own Return.
        let coach_owns = key == "escape" || self.focus.is_focused(window);
        if Self::coaching(cx) && coach_owns && self.coach_key(key, cx) {
            cx.stop_propagation();
            return;
        }
        if key == "," && keystroke.modifiers.platform {
            cx.defer(show_settings);
        } else if key == "tab" {
            if keystroke.modifiers.shift {
                window.focus_prev(cx);
            } else {
                window.focus_next(cx);
            }
        } else if key == "escape" {
            self.escape(window, cx);
        } else if matches!(key, "up" | "down") {
            self.focus.focus(window, cx);
            self.move_focus(if key == "up" { Step::Up } else { Step::Down }, cx);
        } else if matches!(key, "enter" | "space") && self.focus.is_focused(window) {
            // A focused header button handles its own Enter and Space.
            self.toggle_focused(cx);
        } else {
            return;
        }
        cx.stop_propagation();
    }

    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.group_picker {
            self.group_picker = false;
            cx.notify();
        } else {
            window.remove_window();
        }
    }

    fn move_focus(&mut self, direction: Step, cx: &mut Context<Self>) {
        let rows = list::job_rows(&self.items(cx.global::<Preferences>().panel_member_visibility));
        let Some((index, id)) = list::step(&rows, self.focused.as_ref(), direction).cloned() else {
            return;
        };
        self.focused = Some(id);
        self.scroll.scroll_to_item(index);
        cx.notify();
    }

    fn toggle_focused(&mut self, cx: &mut Context<Self>) {
        let rows = list::job_rows(&self.items(cx.global::<Preferences>().panel_member_visibility));
        if let Some((_, id)) = list::activated(&rows, self.focused.as_ref()).cloned() {
            self.toggle_details(id, cx);
        }
    }

    /// POST to the hub without blocking the panel; one request at a time.
    fn request(&mut self, path: &'static str, cx: &mut Context<Self>) {
        if self.request_pending {
            return;
        }
        self.request_pending = true;
        self.request_error = None;
        cx.notify();
        let result = cx.background_spawn(async move {
            Hub::loopback().send_json(path, HttpMethod::POST, &serde_json::Value::Null)
        });
        cx.spawn(async move |panel, cx| {
            let result = result.await;
            if let Err(error) = &result {
                tracing::warn!(%error, path, "panel request failed");
            }
            // An error here means the panel closed while the request ran.
            let _ = panel.update(cx, |panel, cx| {
                panel.request_pending = false;
                panel.request_error = result.err().map(|error| error.to_string());
                cx.notify();
            });
        })
        .detach();
    }

    fn body(
        &self,
        items: Vec<PanelItem<'_>>,
        connection: Connection,
        theme: Theme,
        cx: &Context<Self>,
    ) -> AnyElement {
        let now = OffsetDateTime::now_utc();
        let list = div()
            .id("jobs")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.scroll);
        // The empty state is the list's one item, so fitting can measure it.
        if items.is_empty() {
            return list
                .child(self.empty_state(connection, theme, cx).flex_shrink_0())
                .into_any_element();
        }
        list.children(items.into_iter().map(|item| {
            match item {
                PanelItem::Heading(title) => heading(title, theme),
                PanelItem::Job(job, member) => self.row(job, member, now, theme, cx),
                PanelItem::Subtasks(count) => self.subtasks(count, theme, cx),
                PanelItem::Details(job) => self.details(job, theme, cx),
            }
            .flex_shrink_0()
        }))
        .into_any_element()
    }

    /// The line under the header, if any.
    fn notice(&self, connection: Connection, now: Instant) -> Option<Notice<'_>> {
        let message = self
            .message
            .as_ref()
            .filter(|(_, at)| now.duration_since(*at) < MESSAGE_TTL)
            .map(|(message, _)| message.as_str());
        notice(
            self.request_error.as_deref().or(message),
            connection,
            !self.snapshot.jobs.is_empty(),
        )
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::for_window(window);
        let prefs = *cx.global::<Preferences>();
        let now = Instant::now();
        let offline_since = cx.try_global::<OfflineSince>().and_then(|since| since.0);
        let connection = Connection::of(&self.snapshot, offline_since, now);
        let native = self.native.get();
        let coaching = Self::coaching(cx);
        let items = if coaching {
            Vec::new()
        } else {
            self.items(prefs.panel_member_visibility)
        };
        let fit = self.fit_listener(native, items.len().max(1), prefs);
        let column = if coaching {
            column().child(self.coach(theme, cx))
        } else {
            column()
                .child(self.header(connection, theme, cx))
                .when_some(self.notice(connection, now), |panel, notice| {
                    panel.child(notice.render(theme))
                })
                .child(self.body(items, connection, theme, cx))
        };

        div()
            .id("nerve-panel")
            .role(Role::Group)
            .aria_label("Nerve status panel")
            .relative()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .text_size(px(13.))
            .line_height(px(17.))
            .child(column.on_children_prepainted(fit))
            .child(self.grip(theme, cx))
    }
}

/// Swift's `hasSeenJobs`: once any job has been shown, an empty list means
/// "no active conversations", not "connect your first agent".
fn note_seen_jobs(snapshot: &JobsSnapshot, cx: &mut gpui::App) {
    if !snapshot.jobs.is_empty() {
        cx.set_global(SeenJobs(true));
    }
}

/// What sits above the resize grip; its last child is what fitting measures.
fn column() -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .pb(px(RESIZE_FOOTER_HEIGHT))
}

fn heading(title: String, theme: Theme) -> Div {
    div()
        .px_3()
        .pt(px(10.))
        .pb(px(3.))
        .text_size(px(10.))
        .text_color(theme.secondary)
        .font_weight(FontWeight::SEMIBOLD)
        .child(title.to_uppercase())
}

/// The line under the header.
#[derive(Debug, PartialEq, Eq)]
enum Notice<'a> {
    /// A failed request, or a row action's result.
    Message(&'a str),
    /// The rows are the last received status, not live.
    Offline,
}

impl Notice<'_> {
    fn render(&self, theme: Theme) -> Div {
        let line = div()
            .px_4()
            .py_1()
            .flex()
            .items_center()
            .gap_2()
            .flex_shrink_0()
            .border_b_1()
            .border_color(theme.rule)
            .text_size(px(11.))
            .text_color(theme.secondary);
        match self {
            Self::Message(message) => line.child(message.to_string()),
            Self::Offline => line
                .child(
                    svg()
                        .path("offline.svg")
                        .size(px(NOTICE_ICON_SIZE))
                        .text_color(theme.secondary),
                )
                .child(OFFLINE_NOTICE),
        }
    }
}

/// A frame from a reachable hub: what clears a stale request error.
fn is_live(snapshot: &JobsSnapshot) -> bool {
    !snapshot.offline && snapshot.error.is_none()
}

/// A message wins; otherwise rows kept past the grace say they are stale.
/// With no rows the empty state says so itself.
fn notice(message: Option<&str>, connection: Connection, has_rows: bool) -> Option<Notice<'_>> {
    message
        .map(Notice::Message)
        .or_else(|| (connection == Connection::Lost && has_rows).then_some(Notice::Offline))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_rows_say_so_only_after_the_grace() {
        assert_eq!(notice(None, Connection::Lost, true), Some(Notice::Offline));
        assert_eq!(notice(None, Connection::Live, true), None);
        assert_eq!(notice(None, Connection::Lost, false), None);
        assert_eq!(
            notice(Some("refresh failed"), Connection::Lost, true),
            Some(Notice::Message("refresh failed"))
        );
    }

    #[test]
    fn only_a_live_frame_clears_a_failed_request() {
        let live = JobsSnapshot::default();
        assert!(is_live(&live));
        assert!(!is_live(&JobsSnapshot {
            offline: true,
            ..live.clone()
        }));
        assert!(!is_live(&JobsSnapshot {
            error: Some("Nerve hub is not reachable".into()),
            ..live
        }));
    }
}

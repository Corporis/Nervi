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
pub(crate) mod header;
mod hook;
pub(crate) mod list;
pub(crate) mod row;
mod sizing;
pub(crate) mod theme;
mod tooltip;

pub(crate) use empty::SETUP_GUIDE_URL;
pub(crate) use hook::perform as perform_row_action;
pub(crate) use hook::{RowActions, install_row_actions};
pub(crate) use sizing::last_fit;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use gpui::{
    AnyElement, App, Context, Div, FocusHandle, FontWeight, KeyDownEvent, Role, ScrollHandle,
    SharedString, Task, Window, div, prelude::*, px, svg,
};
use nervi_surface_core::{
    action::RowAction,
    display,
    frame::JobView,
    hub::{HttpMethod, Hub},
    store::{HubProblem, JobsSnapshot},
};
use time::OffsetDateTime;

use self::{
    connection::{Connection, GRACE, OfflineSince},
    empty::SetupGuide,
    list::{PanelItem, Step},
    sizing::{NativePanel, ResizeDrag},
    theme::{Display, Theme},
};
use crate::{
    app::{panel_dismissed, retry_hub, show_settings, update_preferences},
    preferences::{GroupMode, MemberVisibility, Palette, Preferences},
};

const MONOSPACE: &str = if cfg!(windows) { "Consolas" } else { "Menlo" };
pub(crate) const PANEL_TITLE: &str = "Nervi";
pub(crate) const COMPACT_START_HEIGHT: f32 =
    header::BAR_HEIGHT + row::ROW_HEIGHT + RESIZE_FOOTER_HEIGHT + 2.;
const RESIZE_FOOTER_HEIGHT: f32 = 34.;
/// The tick while something on screen counts seconds.
const AGE_REFRESH: Duration = Duration::from_secs(1);
/// The longest the panel goes without a redraw.
const IDLE_REFRESH: Duration = Duration::from_secs(60);
/// How long an action's result ("Copied", "Nothing opened it") stays up.
const MESSAGE_TTL: Duration = Duration::from_secs(4);
const OFFLINE_NOTICE: &str = "Connection interrupted · showing last received status";
const RETRYING_NOTICE: &str = "Reconnecting…";
/// How long a copied value's label says "Copied".
const COPIED_TTL: Duration = Duration::from_millis(1500);
/// What the first press of Clear says; a second press within
/// [`MESSAGE_TTL`] clears.
const CLEAR_CONFIRM: &str =
    "Press Clear again to remove this machine's jobs. Remote machines keep theirs.";
/// What a failed Refresh or Clear says; the transport's words go to the log.
const REQUEST_FAILED: &str = "The hub did not answer. Try again in a moment.";
const NOTICE_ICON_SIZE: f32 = 12.;

pub(crate) struct Panel {
    snapshot: Arc<JobsSnapshot>,
    palette: Palette,
    grouping: GroupMode,
    group_picker: bool,
    request_pending: bool,
    /// Why the last Refresh or Clear failed, until a live frame arrives.
    request_error: Option<String>,
    /// The last action's result, and when it happened.
    message: Option<Message>,
    /// When Clear was pressed once; a second press in time clears.
    clear_armed: Option<Instant>,
    /// The details value just copied, and when: its label says "Copied".
    copied: Option<(SharedString, Instant)>,
    /// The redraw timer; replacing it cancels the one before.
    tick: Option<Task<()>>,
    /// What the user typed to narrow the rows; empty shows every row.
    query: String,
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
            clear_armed: None,
            copied: None,
            tick: None,
            query: String::new(),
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
        cx.on_next_frame(window, |panel, _, cx| panel.restart_tick(cx));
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
        let members = cx.global::<Preferences>().panel_member_visibility;
        let focused_row = |panel: &Self| {
            panel
                .focused
                .as_ref()
                .and_then(|id| list::row_index(&panel.items(members), id))
        };
        let visible_focus = focused_row(self)
            .filter(|index| (self.scroll.top_item()..=self.scroll.bottom_item()).contains(index));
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
        if let Some(previous) = visible_focus
            && let Some(current) = focused_row(self)
            && current != previous
        {
            self.scroll.scroll_to_item(current);
        }
        self.restart_tick(cx);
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
        // A member Batch Members hides is reached through its group's row.
        let index = list::row_index(&items, &id)
            .or_else(|| list::group_row_index(&items, &self.snapshot.jobs, job));
        if let Some(index) = index {
            self.scroll.scroll_to_item(index);
        }
        cx.notify();
    }

    fn toggle_details(&mut self, id: SharedString, cx: &mut Context<Self>) {
        self.focused = Some(id.clone());
        let opening = self.expanded.as_ref() != Some(&id);
        self.expanded = opening.then(|| id.clone());
        if opening {
            // Bring what opened into view: the row's details are its last item.
            let items = self.items(cx.global::<Preferences>().panel_member_visibility);
            if let Some(index) = list::details_index(&items, &id) {
                self.scroll.scroll_to_item(index);
            }
        }
        cx.notify();
    }

    /// The focused row's job, when one is focused and still listed.
    fn focused_job(&self) -> Option<JobView> {
        let focused = self.focused.as_ref()?;
        self.snapshot
            .jobs
            .iter()
            .find(|job| &list::row_id(job) == focused)
            .cloned()
    }

    /// A row key: Return opens, Space expands, ⌘C copies, ⌘L shows the log.
    fn row_key(&mut self, key: RowKey, window: &mut Window, cx: &mut Context<Self>) {
        let action = match key {
            RowKey::Toggle => return self.toggle_focused(cx),
            RowKey::Open => RowAction::Open,
            RowKey::Copy => RowAction::Copy,
            RowKey::Log => RowAction::Log,
        };
        let job = match key {
            RowKey::Open => self.activated_job(cx),
            _ => self.focused_job(),
        };
        let Some(job) = job else { return };
        if action == RowAction::Log && !declares(&job, RowAction::Log) {
            self.show_message(NO_LOG, Tone::Info, cx);
            return;
        }
        self.run_row_action(&job, action, window, cx);
    }

    /// The row Return acts on: the focused one, else the first.
    fn activated_job(&self, cx: &Context<Self>) -> Option<JobView> {
        let rows = list::job_rows(&self.items(cx.global::<Preferences>().panel_member_visibility));
        let (_, id) = list::activated(&rows, self.focused.as_ref())?;
        self.snapshot
            .jobs
            .iter()
            .find(|job| &list::row_id(job) == id)
            .cloned()
    }

    fn show_message(&mut self, text: impl Into<String>, tone: Tone, cx: &mut Context<Self>) {
        self.message = Some(Message {
            text: text.into(),
            at: Instant::now(),
            tone,
        });
        self.restart_tick(cx);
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
        if action == RowAction::Open {
            self.show_message(OPENING, Tone::Info, cx);
        }
        cx.spawn_in(window, async move |panel, cx| {
            let outcome = outcome.await;
            // An error here means the panel closed while the action ran.
            let _ = panel.update_in(cx, |panel, window, cx| {
                if outcome.opened {
                    window.remove_window();
                    return;
                }
                let tone = if outcome.succeeded {
                    Tone::Info
                } else {
                    Tone::Danger
                };
                panel.show_message(outcome.message, tone, cx);
            });
        })
        .detach();
    }

    fn items(&self, members: MemberVisibility) -> Vec<PanelItem<'_>> {
        let jobs = &self.snapshot.jobs;
        let sections = list::sections(jobs, self.grouping, OffsetDateTime::now_utc());
        let sections = list::filtered(jobs, sections, &self.query);
        list::items(jobs, sections, members, self.expanded.as_ref())
    }

    /// Ages, the offline grace and messages are computed at render; without
    /// a tick they freeze between frames. It wakes when one of them would
    /// read differently, not every second regardless, and starts over
    /// whenever something new starts counting.
    fn restart_tick(&mut self, cx: &mut Context<Self>) {
        let first = self.next_tick(cx);
        self.tick = Some(cx.spawn(async move |panel, cx| {
            let mut wait = first;
            loop {
                cx.background_executor().timer(wait).await;
                let Ok(next) = panel.update(cx, |panel, cx| {
                    cx.notify();
                    panel.next_tick(cx)
                }) else {
                    break;
                };
                wait = next;
            }
        }));
    }

    /// How long until something on screen reads differently: a second while
    /// a message, a "Copied" label, an armed Clear or a lost connection's
    /// grace is counting; otherwise when the soonest age label next changes.
    fn next_tick(&self, cx: &App) -> Duration {
        let live = |at: Instant, ttl: Duration| at.elapsed() < ttl;
        let offline = cx.try_global::<OfflineSince>().and_then(|since| since.0);
        let timed = self
            .message
            .as_ref()
            .is_some_and(|message| live(message.at, MESSAGE_TTL))
            || self
                .copied
                .as_ref()
                .is_some_and(|(_, at)| live(*at, COPIED_TTL))
            || self.clear_armed.is_some_and(|at| live(at, MESSAGE_TTL))
            || offline.is_some_and(|since| live(since, GRACE + AGE_REFRESH));
        if timed {
            return AGE_REFRESH;
        }
        let now = OffsetDateTime::now_utc();
        self.snapshot
            .jobs
            .iter()
            .flat_map(|job| [display::elapsed_since(job), job.updated_at])
            .flatten()
            .map(|since| display::seconds_until_label_changes(now, since))
            .min()
            .map_or(IDLE_REFRESH, |seconds| {
                Duration::from_secs(seconds.unsigned_abs()).clamp(AGE_REFRESH, IDLE_REFRESH)
            })
    }

    /// Typing narrows the rows: a printable key adds to the filter,
    /// Backspace takes from it. `true` when the key was the filter's.
    fn filter_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let keystroke = &event.keystroke;
        let modifiers = &keystroke.modifiers;
        if modifiers.platform || modifiers.control || modifiers.function {
            return false;
        }
        if keystroke.key == "backspace" {
            if self.query.pop().is_none() {
                return false;
            }
        } else {
            let Some(typed) = keystroke
                .key_char
                .as_deref()
                .filter(|typed| typed_text(typed, &self.query))
            else {
                return false;
            };
            self.query.push_str(typed);
        }
        self.focused = None;
        self.scroll.scroll_to_item(0);
        cx.notify();
        true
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
        if self.focus.is_focused(window) && self.filter_key(event, cx) {
            cx.stop_propagation();
            return;
        }
        let primary = if cfg!(windows) {
            keystroke.modifiers.control
        } else {
            keystroke.modifiers.platform
        };
        if key == "," && primary {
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
        } else if let Some(row) = row_key(key, primary)
            // A focused button handles its own Return and Space.
            && (primary || self.focus.is_focused(window))
        {
            self.row_key(row, window, cx);
        } else {
            return;
        }
        cx.stop_propagation();
    }

    /// Escape closes what is open, one layer at a time: the grouping picker,
    /// then the filter, then an expanded row, then the panel.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.group_picker {
            self.group_picker = false;
            cx.notify();
        } else if !self.query.is_empty() {
            self.query.clear();
            cx.notify();
        } else if self.expanded.take().is_some() {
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

    /// Retry now: wake the hub reader, which starts the hub if it must.
    fn retry(&mut self, cx: &mut Context<Self>) {
        retry_hub(cx);
        self.request_error = None;
        self.show_message(RETRYING_NOTICE, Tone::Info, cx);
    }

    /// Clear asks twice: the first press says what it will do.
    fn clear(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let armed = self
            .clear_armed
            .take()
            .is_some_and(|at| now.duration_since(at) < MESSAGE_TTL);
        if armed {
            self.message = None;
            self.request(header::CLEAR_PATH, Some(CLEARED), cx);
        } else {
            self.clear_armed = Some(now);
            self.show_message(CLEAR_CONFIRM, Tone::Info, cx);
        }
    }

    /// A details value was copied: its label says so for a moment.
    pub(super) fn copied(&mut self, id: SharedString, cx: &mut Context<Self>) {
        self.copied = Some((id, Instant::now()));
        self.restart_tick(cx);
        cx.notify();
    }

    /// Whether the details value `id` was just copied.
    pub(super) fn just_copied(&self, id: &str) -> bool {
        self.copied
            .as_ref()
            .is_some_and(|(copied, at)| copied == id && at.elapsed() < COPIED_TTL)
    }

    /// POST to the hub without blocking the panel; one request at a time.
    /// `done` is what a success says, if anything.
    fn request(&mut self, path: &'static str, done: Option<&'static str>, cx: &mut Context<Self>) {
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
                panel.request_error = result.as_ref().err().map(|_| REQUEST_FAILED.to_owned());
                if let (Ok(_), Some(done)) = (&result, done) {
                    panel.show_message(done, Tone::Info, cx);
                }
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
        let open_column = items
            .iter()
            .any(|item| matches!(item, PanelItem::Job(job, _) if row::has_quick_open(job)));
        list.children(items.into_iter().map(|item| {
            match item {
                PanelItem::Heading(title) => heading(title, theme),
                PanelItem::Job(job, member) => self.row(job, member, open_column, now, theme, cx),
                PanelItem::Subtasks(group, count) => self.subtasks(group, count, theme, cx),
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
            .filter(|message| now.duration_since(message.at) < MESSAGE_TTL)
            .map(|message| (message.text.as_str(), message.tone));
        let error = self
            .request_error
            .as_deref()
            .map(|error| (error, Tone::Danger));
        if !self.query.is_empty() && error.is_none() && message.is_none() {
            return Some(Notice::Filter(&self.query));
        }
        notice(
            error.or(message),
            connection,
            !self.snapshot.jobs.is_empty(),
            self.snapshot.problem.as_ref(),
        )
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::for_window(window, cx);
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
        let fit = self.fit_listener(native, items.len().max(1), prefs, coaching);
        let column = if coaching {
            column().pb(px(13.)).child(self.coach(theme, cx))
        } else {
            column()
                .child(self.header(connection, theme, cx))
                .when_some(self.notice(connection, now), |panel, notice| {
                    panel.child(notice.render(theme))
                })
                .child(self.body(items, connection, theme, cx))
        };

        div()
            .id("nervi-panel")
            .role(Role::Group)
            .aria_label("Nervi status panel")
            .relative()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .text_size(px(13.))
            .line_height(px(17.))
            .child(column.on_children_prepainted(fit))
            .when(!coaching, |panel| {
                panel.child(self.footer(connection, theme))
            })
            .child(self.grip(theme, cx))
    }
}

/// Once any job has been shown, an empty list means "no active
/// conversations", not "connect your first agent" — across launches, so it
/// is remembered in the blob (`hasSeenJobs`).
fn note_seen_jobs(snapshot: &JobsSnapshot, cx: &mut gpui::App) {
    if !snapshot.jobs.is_empty() && !cx.global::<Preferences>().has_seen_jobs {
        update_preferences(cx, |prefs| prefs.has_seen_jobs = true);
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

/// An action's result, for the line under the header.
struct Message {
    text: String,
    at: Instant,
    tone: Tone,
}

/// Whether a message reports something that went wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tone {
    Info,
    Danger,
}

const CLEARED: &str = "Cleared this machine's jobs";
const REFRESHED: &str = "Refreshed";
const NO_LOG: &str = "This job has no log";
const OPENING: &str = "Opening…";

/// What a key does to the rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowKey {
    Open,
    Toggle,
    Copy,
    Log,
}

/// Whether `typed` extends a filter: printable text, and a space only
/// inside a word (a leading Space still expands the row).
fn typed_text(typed: &str, query: &str) -> bool {
    let printable = !typed.is_empty() && typed.chars().all(|c| !c.is_control());
    printable && (typed != " " || !query.is_empty())
}

/// Return opens, Space expands, ⌘C copies, ⌘L shows the log.
fn row_key(key: &str, command: bool) -> Option<RowKey> {
    match (key, command) {
        ("enter", false) => Some(RowKey::Open),
        ("space", false) => Some(RowKey::Toggle),
        ("c", true) => Some(RowKey::Copy),
        ("l", true) => Some(RowKey::Log),
        _ => None,
    }
}

/// Whether `job` declares a button for `action`.
fn declares(job: &JobView, action: RowAction) -> bool {
    job.actions
        .iter()
        .any(|declared| RowAction::from_kind(&declared.kind) == Some(action))
}

/// The line under the header.
#[derive(Debug, PartialEq, Eq)]
enum Notice<'a> {
    /// A failed request, or an action's result.
    Message(&'a str, Tone),
    /// The rows are the last received status, not live; why, when known.
    Offline(Option<&'static str>),
    /// The rows are narrowed to what the user typed.
    Filter(&'a str),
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
            Self::Message(message, Tone::Info) => line.child(message.to_string()),
            Self::Message(message, Tone::Danger) => {
                line.text_color(theme.danger).child(message.to_string())
            }
            Self::Filter(query) => line.child(format!("Showing “{query}” · Esc shows every job")),
            Self::Offline(cause) => line
                .child(
                    svg()
                        .path("offline.svg")
                        .size(px(NOTICE_ICON_SIZE))
                        .text_color(theme.secondary),
                )
                .child(match cause {
                    Some(cause) => format!("{cause} · showing last received status"),
                    None => OFFLINE_NOTICE.to_owned(),
                }),
        }
    }
}

/// A frame from a reachable hub: what clears a stale request error.
fn is_live(snapshot: &JobsSnapshot) -> bool {
    !snapshot.offline && snapshot.error.is_none()
}

/// A message wins; otherwise rows kept past the grace say they are stale,
/// and why when the reader knows. With no rows the empty state says so itself.
fn notice<'a>(
    message: Option<(&'a str, Tone)>,
    connection: Connection,
    has_rows: bool,
    problem: Option<&HubProblem>,
) -> Option<Notice<'a>> {
    message
        .map(|(text, tone)| Notice::Message(text, tone))
        .or_else(|| {
            (connection == Connection::Lost && has_rows)
                .then(|| Notice::Offline(problem.map(cause)))
        })
}

/// A hub problem in a few words, for the line above retained rows.
fn cause(problem: &HubProblem) -> &'static str {
    match problem {
        HubProblem::Missing => "Nervi hub not found",
        HubProblem::Failed(_) => "Nervi hub could not start",
        HubProblem::Incompatible => "Nervi hub needs an update",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_rows_say_so_only_after_the_grace() {
        assert_eq!(
            notice(None, Connection::Lost, true, None),
            Some(Notice::Offline(None))
        );
        assert_eq!(notice(None, Connection::Live, true, None), None);
        assert_eq!(notice(None, Connection::Lost, false, None), None);
        assert_eq!(
            notice(
                Some(("refresh failed", Tone::Danger)),
                Connection::Lost,
                true,
                None
            ),
            Some(Notice::Message("refresh failed", Tone::Danger))
        );
    }

    #[test]
    fn typing_filters_but_a_leading_space_still_expands() {
        assert!(typed_text("a", ""));
        assert!(typed_text("项", ""));
        assert!(!typed_text(" ", ""), "Space on its own expands the row");
        assert!(typed_text(" ", "fix"), "a space inside a query is text");
        assert!(!typed_text("\u{7f}", ""));
    }

    #[test]
    fn return_opens_space_expands_and_command_keys_copy_or_show_the_log() {
        assert_eq!(row_key("enter", false), Some(RowKey::Open));
        assert_eq!(row_key("space", false), Some(RowKey::Toggle));
        assert_eq!(row_key("c", true), Some(RowKey::Copy));
        assert_eq!(row_key("l", true), Some(RowKey::Log));
        assert_eq!(row_key("c", false), None, "a bare letter is not a command");
        assert_eq!(row_key("enter", true), None);
    }

    #[test]
    fn stale_rows_name_a_known_cause() {
        assert_eq!(
            notice(
                None,
                Connection::Lost,
                true,
                Some(&HubProblem::Incompatible)
            ),
            Some(Notice::Offline(Some("Nervi hub needs an update")))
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
            error: Some("Nervi hub is not reachable".into()),
            ..live
        }));
    }
}

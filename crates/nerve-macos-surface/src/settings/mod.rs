//! Settings: a window of its own, drawn here, that writes the settings blob
//! (`settings_blob::merge`) and asks the hub for what only the hub may do —
//! machine connections and the notification policy.
//!
//! The sidebar is System Settings': a tinted material, and a coloured badge
//! per section. The detail is one centred column of grouped cards.

mod controls;
mod general;
mod hosts;
mod machines;
mod notifications;
mod stored;
mod theme;

use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, ElementId, FocusHandle, FontWeight, Global,
    KeyDownEvent, Render, Role, SharedString, Task, TitlebarOptions, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, div, img,
    point, prelude::*, px, size,
};
use nerve_surface_core::status::StatusClass;
use objc2_app_kit::NSWorkspace;
use serde_json::Value;

use self::{
    controls::{BODY, FOOTNOTE, icon},
    machines::Machine,
    stored::Stored,
    theme::Theme,
};
use crate::{
    panel::theme::{is_dark, opaque_required},
    preferences::Preferences,
    settings_blob,
};

const TITLE: &str = "Nerve Settings";
const SIZE: (f32, f32) = (720., 560.);
const MIN_SIZE: (f32, f32) = (600., 420.);
const SIDEBAR: f32 = 200.;
/// Clear of the traffic lights, which sit in the sidebar's top.
const SIDEBAR_TOP: f32 = 52.;
const COLUMN: f32 = 600.;
const COLUMN_INSET: f32 = 20.;
const GROUP_GAP: f32 = 22.;
const BADGE: f32 = 22.;
/// How often the Machines page asks the hub again, as the old Settings did.
const MACHINE_POLL: Duration = Duration::from_secs(3);
/// A click on a pop-up that a click outside its menu just closed only closes it.
const REOPEN_GUARD: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    General,
    Machines,
    Appearance,
    Notifications,
    About,
}

impl Section {
    const ALL: [Self; 5] = [
        Self::General,
        Self::Machines,
        Self::Appearance,
        Self::Notifications,
        Self::About,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Machines => "Machines",
            Self::Appearance => "Appearance",
            Self::Notifications => "Notifications",
            Self::About => "About",
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            Self::General => "settings.svg",
            Self::Machines => "desktop.svg",
            Self::Appearance => "palette.svg",
            Self::Notifications => "bell.svg",
            Self::About => "info.svg",
        }
    }

    /// The badge colour: `NSColor`'s system gray, teal, indigo, red, blue.
    fn tint(self) -> u32 {
        match self {
            Self::General => 0x8e8e93,
            Self::Machines => 0x30b0c7,
            Self::Appearance => 0x5e5ce6,
            Self::Notifications => 0xff3b30,
            Self::About => 0x007aff,
        }
    }
}

pub(crate) struct SettingsWindow {
    section: Section,
    focus: FocusHandle,
    /// The pop-up whose menu is open.
    menu: Option<&'static str>,
    /// When a click outside last closed a menu, and which.
    menu_closed: Option<(&'static str, Instant)>,
    /// The status whose colours are showing.
    color: Option<StatusClass>,
    machines: Option<Result<Vec<Machine>, String>>,
    discovering: bool,
    poll: Option<Task<()>>,
}

struct Open(WindowHandle<SettingsWindow>);

impl Global for Open {}

/// Bring Settings forward, opening it if it is not open.
pub(crate) fn show(cx: &mut App) {
    if let Some(handle) = cx.try_global::<Open>().map(|open| open.0)
        && handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        cx.activate(true);
        return;
    }
    let bounds = Bounds::centered(None, size(px(SIZE.0), px(SIZE.1)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(TITLE.into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(16.), px(18.))),
        }),
        window_background: if opaque_required() {
            WindowBackgroundAppearance::Opaque
        } else {
            WindowBackgroundAppearance::Blurred
        },
        window_min_size: Some(size(px(MIN_SIZE.0), px(MIN_SIZE.1))),
        kind: WindowKind::Normal,
        focus: true,
        show: true,
        ..WindowOptions::default()
    };
    match cx.open_window(options, |window, cx| {
        window.set_window_title(TITLE);
        cx.new(|cx| SettingsWindow::new(window, cx))
    }) {
        Ok(handle) => {
            cx.set_global(Open(handle));
            cx.activate(true);
        }
        Err(error) => tracing::error!(%error, "cannot open Settings"),
    }
}

/// Redraw Settings, if it is open, after the hub or the blob changed.
pub(crate) fn refresh(cx: &mut App) {
    if let Some(handle) = cx.try_global::<Open>().map(|open| open.0) {
        let _ = handle.update(cx, |_, _, cx| cx.notify());
    }
}

impl SettingsWindow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            section: Section::General,
            focus,
            menu: None,
            menu_closed: None,
            color: None,
            machines: None,
            discovering: false,
            poll: None,
        }
    }

    /// Save `fields` and show them everywhere: the ribbon, the panel, the
    /// hub's notification preferences, and this window.
    fn write(cx: &mut Context<Self>, fields: impl IntoIterator<Item = (&'static str, Value)>) {
        settings_blob::merge(fields);
        crate::app::settings_changed(cx);
        cx.notify();
    }

    fn choose(&mut self, section: Section, cx: &mut Context<Self>) {
        self.section = section;
        self.menu = None;
        self.color = None;
        if section == Section::Machines {
            self.poll_machines(cx);
        }
        cx.notify();
    }

    fn toggle_menu(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let just_closed = self
            .menu_closed
            .take()
            .is_some_and(|(closed, at)| closed == id && at.elapsed() < REOPEN_GUARD);
        self.menu = if self.menu == Some(id) || just_closed {
            None
        } else {
            Some(id)
        };
        cx.notify();
    }

    fn dismiss_menu(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if self.menu == Some(id) {
            self.menu = None;
            self.menu_closed = Some((id, Instant::now()));
            cx.notify();
        }
    }

    /// Ask the hub for its machines now and every few seconds while the
    /// Machines page is showing.
    fn poll_machines(&mut self, cx: &mut Context<Self>) {
        if self.poll.is_some() {
            return;
        }
        self.poll = Some(cx.spawn(async move |this, cx| {
            loop {
                let list = cx
                    .background_executor()
                    .spawn(async { machines::list() })
                    .await;
                let showing = this
                    .update(cx, |this, cx| {
                        this.machines = Some(list);
                        cx.notify();
                        this.section == Section::Machines
                    })
                    .unwrap_or(false);
                if !showing {
                    let _ = this.update(cx, |this, _| this.poll = None);
                    return;
                }
                cx.background_executor().timer(MACHINE_POLL).await;
            }
        }));
    }

    /// Run `request` against the hub, then show the machines as they are.
    fn ask_hub(
        &mut self,
        what: &'static str,
        request: impl FnOnce() -> Result<(), String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { request() })
                .await;
            if let Err(error) = &result {
                tracing::error!(%error, what, "the hub refused a Settings request");
            }
            let list = cx
                .background_executor()
                .spawn(async { machines::list() })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.discovering = false;
                this.machines = Some(list);
                cx.notify();
            });
        })
        .detach();
    }

    fn discover(&mut self, cx: &mut Context<Self>) {
        self.discovering = true;
        cx.notify();
        self.ask_hub("discover machines", machines::discover, cx);
    }

    fn set_enabled(&mut self, machine: Machine, enabled: bool, cx: &mut Context<Self>) {
        self.ask_hub(
            "switch a machine",
            move || machines::set_enabled(&machine, enabled),
            cx,
        );
    }

    fn set_notify_policy(&mut self, single: bool, cx: &mut Context<Self>) {
        self.ask_hub(
            "set the notify policy",
            move || machines::set_notify_policy(single),
            cx,
        );
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        match keystroke.key.as_str() {
            "tab" if keystroke.modifiers.shift => window.focus_prev(cx),
            "tab" => window.focus_next(cx),
            "escape" if self.menu.is_some() => {
                self.menu = None;
                cx.notify();
            }
            "w" if keystroke.modifiers.platform => window.remove_window(),
            "up" | "down" if self.focus.is_focused(window) => {
                let at = Section::ALL
                    .iter()
                    .position(|s| *s == self.section)
                    .unwrap_or_default();
                let next = if keystroke.key == "up" {
                    at.saturating_sub(1)
                } else {
                    (at + 1).min(Section::ALL.len() - 1)
                };
                self.choose(Section::ALL[next], cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn sidebar(&self, theme: Theme, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let keyboard = self.focus.is_focused(window);
        let rows = Section::ALL.into_iter().map(|section| {
            let chosen = section == self.section;
            let key = format!("section-{}", section.title());
            div()
                .id(ElementId::Name(key.clone().into()))
                .debug_selector(move || key.clone())
                .role(Role::Tab)
                .aria_label(section.title())
                .h(px(32.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(7.))
                .cursor_pointer()
                .when(chosen && keyboard, |row| {
                    row.bg(theme.accent).text_color(gpui::white())
                })
                .when(chosen && !keyboard, |row| row.bg(theme.selection))
                .child(
                    div()
                        .size(px(BADGE))
                        .flex_none()
                        .rounded(px(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(crate::panel::theme::with_alpha(section.tint(), 1.))
                        .child(icon(
                            section.glyph(),
                            14.,
                            crate::panel::theme::with_alpha(0xffffff, 1.),
                        )),
                )
                .child(section.title())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.focus.focus(window, cx);
                    this.choose(section, cx);
                }))
        });
        div()
            .id("sidebar")
            .track_focus(&self.focus)
            .flex_none()
            .w(px(SIDEBAR))
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.separator)
            .child(
                div()
                    .flex_1()
                    .pt(px(SIDEBAR_TOP))
                    .px(px(10.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(rows),
            )
            .child(
                div()
                    .border_t_1()
                    .border_color(theme.separator)
                    .px(px(12.))
                    .py(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(FOOTNOTE))
                    .child(img("logo.png").size(px(18.)))
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::MEDIUM)
                            .child("Nerve"),
                    )
                    .child(
                        div()
                            .text_color(theme.tertiary)
                            .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                    ),
            )
            .into_any_element()
    }

    fn page(&mut self, theme: Theme, dark: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let prefs = *cx.global::<Preferences>();
        let stored = Stored::read();
        let groups = match self.section {
            Section::General => {
                let reduce_motion =
                    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
                general::general(self, prefs, reduce_motion, theme, cx)
            }
            Section::Appearance => general::appearance(self, prefs, &stored, dark, theme, cx),
            Section::Notifications => {
                let snapshot = crate::app::snapshot(cx);
                notifications::notifications(self, &stored, &snapshot, theme, cx)
            }
            Section::Machines => {
                self.poll_machines(cx);
                hosts::machines(self, theme, cx)
            }
            Section::About => return hosts::about(theme, cx),
        };
        groups
            .into_iter()
            .map(|group| group.render(theme))
            .collect()
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::for_window(window);
        let dark = is_dark(window.appearance());
        if window.focused(cx).is_none() {
            self.focus.focus(window, cx);
        }
        let title = SharedString::from(self.section.title());
        let page = self.page(theme, dark, cx);
        let sidebar = self.sidebar(theme, window, cx);
        div()
            .size_full()
            .flex()
            .flex_row()
            .text_size(px(BODY))
            .text_color(theme.text)
            .on_key_down(cx.listener(Self::key_down))
            .child(sidebar)
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .h_full()
                    .flex()
                    .flex_col()
                    .bg(theme.window)
                    .child(
                        div()
                            .flex_none()
                            .h(px(SIDEBAR_TOP))
                            .px(px(COLUMN_INSET))
                            .flex()
                            .items_center()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .id("detail")
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_y_scroll()
                            .child(
                                div()
                                    .w_full()
                                    .max_w(px(COLUMN))
                                    .mx_auto()
                                    .px(px(COLUMN_INSET))
                                    .pb(px(COLUMN_INSET))
                                    .flex()
                                    .flex_col()
                                    .gap(px(GROUP_GAP))
                                    .children(page),
                            ),
                    ),
            )
    }
}

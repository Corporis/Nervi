//! Settings: a window of its own, drawn here, that writes the settings blob
//! (`settings_blob::merge`) and asks the hub for what only the hub may do —
//! machine connections and the notification policy.
//!
//! The sidebar is System Settings': a tinted material, and a coloured badge
//! per section. The detail is one centred column of grouped cards.

mod controls;
mod corporis_form;
mod corporis_group;
pub(crate) mod corporis_window;
mod general;
mod hosts;
mod machines;
mod notifications;
mod sleep;
mod stored;
pub(crate) mod theme;

use std::{
    collections::BTreeSet,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    AnyElement, App, Context, FocusHandle, Global, KeyDownEvent, Render, Task, Window, img,
    prelude::*, px,
};
#[cfg(target_os = "macos")]
use objc2_app_kit::NSWorkspace;
use serde_json::Value;

pub(crate) use self::machines::{Health, Machine};
use self::{
    corporis_form::{Form, Tab},
    stored::Stored,
    theme::Theme,
};
use crate::{
    panel::theme::{opaque_required, window_dark},
    preferences::Preferences,
    settings_blob,
};

const TITLE: &str = "Nervi Settings";
pub(crate) const SIZE: (f32, f32) = (720., 670.);
pub(crate) const MIN_SIZE: (f32, f32) = (600., 420.);
#[cfg(feature = "snapshot")]
pub(crate) use corporis_form::SIDEBAR;

/// How often the Machines page asks the hub again while it shows.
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
    pub(crate) const ALL: [Self; 5] = [
        Self::General,
        Self::Machines,
        Self::Appearance,
        Self::Notifications,
        Self::About,
    ];

    pub(crate) fn title(self) -> &'static str {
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
}

pub(crate) struct SettingsWindow {
    section: Section,
    focus: FocusHandle,
    /// The pop-up whose menu is open.
    menu: Option<&'static str>,
    /// When a click outside last closed a menu, and which.
    menu_closed: Option<(&'static str, Instant)>,
    /// The status whose colours are showing.
    color: Option<nervi_surface_core::status::StatusClass>,
    machines: Option<Result<Vec<Machine>, String>>,
    discovering: bool,
    /// Machines whose switch was flipped and whose request has not come back.
    switching: BTreeSet<String>,
    /// Why the hub refused the last Machines request, until the next one works.
    hub_error: Option<String>,
    /// Why macOS refused the last Open at Login change.
    login_error: Option<String>,
    /// Why the closed-lid helper could not be registered, if it could not.
    #[cfg(target_os = "macos")]
    helper_error: Option<String>,
    /// The hub's health, read when About opens.
    health: Option<Result<Health, String>>,
    /// About's Copy Diagnostics just copied.
    diagnostics_copied: bool,
    poll: Option<Task<()>>,
}

struct Open(corporis_window::Slot<SettingsWindow>);

impl Global for Open {}

/// Bring Settings forward on `section`.
pub(crate) fn show_section(cx: &mut App, section: Section) {
    show_on(Some(section), cx);
}

/// Bring Settings forward, opening it if it is not open.
pub(crate) fn show(cx: &mut App) {
    show_on(None, cx);
}

fn show_on(section: Option<Section>, cx: &mut App) {
    use corporis_window::Slot;
    let open = cx.try_global::<Open>().map(|open| &open.0);
    if section.is_none() && matches!(open, Some(Slot::Opening(_))) {
        return;
    }
    let existing = open.and_then(Slot::window);
    if corporis_window::activate(existing, cx) {
        if let (Some(handle), Some(section)) = (existing, section) {
            // Gone again already is as good as shown.
            let _ = handle.update(cx, |this, _, cx| this.choose(section, cx));
        }
        return;
    }
    let options = corporis_window::SettingsWindow {
        title: TITLE,
        initial: SIZE,
        minimum: MIN_SIZE,
        opaque: opaque_required(),
        traffic_lights: Some((16., 18.)),
    };
    let build = move |window: &mut Window, cx: &mut Context<SettingsWindow>| {
        let mut this = SettingsWindow::new(window, cx);
        if let Some(section) = section {
            this.choose(section, cx);
        }
        this
    };
    let opening = options.open(cx, build, |opened, cx| {
        let slot = opened.map(Slot::Open).unwrap_or_else(|error| {
            tracing::error!(%error, "cannot open Settings");
            Slot::Empty
        });
        cx.set_global(Open(slot));
    });
    // One still opening on another section is dropped here, and never opens.
    cx.set_global(Open(Slot::Opening(opening)));
}

/// The blob as last read: parsed once per change, not once per render.
struct Blob(Rc<Stored>);

impl Global for Blob {}

/// The blob, read now if it has not been yet.
fn stored(cx: &mut App) -> Rc<Stored> {
    if let Some(blob) = cx.try_global::<Blob>() {
        return Rc::clone(&blob.0);
    }
    let stored = Rc::new(Stored::read());
    cx.set_global(Blob(Rc::clone(&stored)));
    stored
}

/// The blob changed, here or in another process: read it again and redraw.
pub(crate) fn reload(cx: &mut App) {
    cx.set_global(Blob(Rc::new(Stored::read())));
    refresh(cx);
}

/// Redraw Settings, if it is open (gone is as good as redrawn).
pub(crate) fn refresh(cx: &mut App) {
    if let Some(handle) = cx.try_global::<Open>().and_then(|open| open.0.window()) {
        let _ = handle.update(cx, |_, _, cx| cx.notify());
    }
}

/// Refresh the ribbon preview and the producers seen by Notifications.
pub(crate) fn snapshot_changed(cx: &mut App) {
    if let Some(handle) = cx.try_global::<Open>().and_then(|open| open.0.window()) {
        let _ = handle.update(cx, |this, _, cx| {
            if matches!(this.section, Section::Notifications | Section::Appearance) {
                cx.notify();
            }
        });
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
            switching: BTreeSet::new(),
            hub_error: None,
            login_error: None,
            #[cfg(target_os = "macos")]
            helper_error: None,
            health: None,
            diagnostics_copied: false,
            poll: None,
        }
    }

    /// Settings on `section` with `machines` and the hub's `health` as if
    /// just read: a snapshot run asks the hub for nothing, and starts no poll.
    #[cfg(feature = "snapshot")]
    pub(crate) fn sample(
        section: Section,
        machines: Vec<Machine>,
        health: Health,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            section,
            machines: Some(Ok(machines)),
            health: Some(Ok(health)),
            poll: Some(Task::ready(())),
            ..Self::new(window, cx)
        }
    }

    /// Save `fields` and show them everywhere: the ribbon, the panel, the
    /// hub's notification preferences, and this window.
    fn write(cx: &mut Context<Self>, fields: impl IntoIterator<Item = (&'static str, Value)>) {
        settings_blob::merge(fields);
        // Reload also updates this window. Run it after the control or native
        // picker callback releases the Settings entity.
        App::defer(cx, crate::app::settings_changed);
    }

    fn choose(&mut self, section: Section, cx: &mut Context<Self>) {
        self.section = section;
        self.menu = None;
        self.color = None;
        if section == Section::Machines {
            self.poll_machines(cx);
        }
        if section == Section::About {
            self.read_health(cx);
        }
        self.diagnostics_copied = false;
        cx.notify();
    }

    /// Ask the hub how it is, for About.
    fn read_health(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let health = cx
                .background_executor()
                .spawn(async { machines::health() })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.health = Some(health);
                cx.notify();
            });
        })
        .detach();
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

    /// Run `request` against the hub, then show the machines as they are,
    /// and why the hub refused, if it did. `machine` is the switch it flips.
    fn ask_hub(
        &mut self,
        what: &'static str,
        machine: Option<String>,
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
                if let Some(machine) = &machine {
                    this.switching.remove(machine);
                }
                this.hub_error = result.err().map(|error| refusal(what, &error));
                this.machines = Some(list);
                cx.notify();
            });
        })
        .detach();
    }

    fn discover(&mut self, cx: &mut Context<Self>) {
        self.discovering = true;
        cx.notify();
        self.ask_hub("read ~/.ssh/config", None, machines::discover, cx);
    }

    fn set_enabled(&mut self, machine: Machine, enabled: bool, cx: &mut Context<Self>) {
        if !self.switching.insert(machine.id.clone()) {
            return;
        }
        cx.notify();
        let id = machine.id.clone();
        let what = if enabled {
            "connect to the host"
        } else {
            "disconnect the host"
        };
        self.ask_hub(
            what,
            Some(id),
            move || machines::set_enabled(&machine, enabled),
            cx,
        );
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_some() && matches!(event.keystroke.key.as_str(), "escape" | "up" | "down") {
            match event.keystroke.key.as_str() {
                "escape" => {
                    self.menu = None;
                    cx.notify();
                }
                "up" => window.focus_prev(cx),
                _ => window.focus_next(cx),
            }
            cx.stop_propagation();
            return;
        }
        if let Some(section) =
            corporis_form::navigate(event, window, cx, &self.focus, &Section::ALL, self.section)
        {
            self.choose(section, cx);
        }
    }
    fn page(&mut self, theme: Theme, dark: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let prefs = *cx.global::<Preferences>();
        let stored = stored(cx);
        let groups = match self.section {
            Section::General => general::general(self, prefs, theme, cx),
            Section::Appearance => {
                #[cfg(windows)]
                let reduce_motion = crate::surface::reduced_motion();
                #[cfg(target_os = "macos")]
                let reduce_motion =
                    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
                // A snapshot run draws on the defaults, whatever this Mac uses.
                #[cfg(feature = "snapshot")]
                let reduce_motion = reduce_motion && !crate::snapshot::drawing();
                general::appearance(self, prefs, &stored, dark, reduce_motion, theme, cx)
            }
            Section::Notifications => {
                let snapshot = crate::app::snapshot(cx);
                notifications::notifications(&stored, &snapshot, theme, cx)
            }
            Section::Machines => {
                self.poll_machines(cx);
                hosts::machines(self, theme, cx)
            }
            Section::About => return hosts::about(self, theme, cx),
        };
        groups
            .into_iter()
            .map(|group| group.render(theme))
            .collect()
    }
}

/// A refused Machines request, in words: what was asked, then the hub's reply.
fn refusal(what: &str, error: &str) -> String {
    format!("Could not {what}: {error}")
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::for_window(window, cx);
        let dark = window_dark(window, cx);
        if window.focused(cx).is_none() {
            self.focus.focus(window, cx);
        }
        let page = self.page(theme, dark, cx);
        let tabs = Section::ALL.map(|section| Tab {
            section,
            id: format!("section-{}", section.title()),
            title: section.title(),
            icon: section.glyph(),
        });
        Form {
            name: "Nervi",
            version: env!("CARGO_PKG_VERSION"),
            focus: &self.focus,
            tabs: &tabs,
            selected: self.section,
            window: theme.window,
            sidebar: theme.sidebar,
            separator: theme.separator,
            text: theme.text,
            secondary: theme.secondary,
            accent: theme.accent,
            on_accent: crate::panel::theme::on(theme.accent),
            selection: theme.selection,
        }
        .render(
            img("logo.png").size(px(30.)),
            |path, color| controls::icon(path, 18., color).into_any_element(),
            page,
            Self::choose,
            window,
            cx,
        )
        .on_key_down(cx.listener(Self::key_down))
    }
}

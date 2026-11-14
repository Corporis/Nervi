//! The preview's composition root: the menu bar item, the hub reader, the panel.

use std::{
    error::Error,
    fmt::Display,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use gpui::{
    ActivationPolicy, App, AppContext, Bounds, WindowBounds, WindowHandle, WindowKind,
    WindowOptions, px, size,
};
use nerve_surface_core::{
    action::RowAction,
    locate::{FileProbe, HubLocator},
    log::Throttle,
    panel::can_reopen,
    store::{JobsSnapshot, JobsStore, Notifications},
    stream::stream_path,
    tooltip::{self, Offline},
};
use objc2_app_kit::NSWorkspace;
use tray_icon::{
    Icon, MouseButton, MouseButtonState, Rect, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};

use crate::actions;
use crate::anchor::{initial_height, tray_anchor};
use crate::notifications;
use crate::observers;
use crate::panel::{
    self, PANEL_TITLE, Panel,
    connection::{GRACE, OfflineSince, lost, offline_since},
    theme::is_dark,
};
use crate::panel_icons::PanelIcons;
use crate::preferences::Preferences;
use crate::ribbon::{FRAME_INTERVAL, Ribbon};
use crate::settings_watch;

/// The log file's name, `nerve-macos-gpui.log`.
const LOG_COMPONENT: &str = "nerve-macos-gpui";
/// The label this surface attaches under.
const SURFACE_LABEL: &str = "macos";
const QUIT_ID: &str = "quit";
const SETTINGS_ID: &str = "settings";
/// How long after an appearance notification NSApp reports the new look.
const APPEARANCE_SETTLE: Duration = Duration::from_millis(200);
/// How often a ribbon that is not moving checks whether it should.
const STILL_FRAME_INTERVAL: Duration = Duration::from_millis(400);

enum TrayCommand {
    /// A completed click, with where the clicked status item sits.
    Toggle(Rect),
    Settings,
    Quit,
}

struct Surface {
    tray: TrayIcon,
    /// The hover text the menu bar item shows now.
    tooltip: String,
    snapshot: Arc<JobsSnapshot>,
    ribbon: Ribbon,
    ribbon_ticking: bool,
    ribbon_visible: bool,
    ribbon_style: (bool, bool),
    /// Repaint failures can repeat every frame; log them once per window.
    ribbon_errors: Throttle,
    visibility_errors: Throttle,
    panel: Option<WindowHandle<Panel>>,
    /// When losing focus last closed the panel.
    dismissed: Option<Instant>,
    /// The status item last clicked; each display's menu bar has its own.
    clicked: Option<Rect>,
}

impl gpui::Global for Surface {}

pub(crate) fn run() {
    nerve_surface_core::log::init(LOG_COMPONENT, env!("CARGO_CRATE_NAME"));
    let (commands, receiver) = async_channel::unbounded();
    let application = gpui_platform::application().with_assets(PanelIcons);
    application.on_reopen(show_panel);
    let links = commands.clone();
    application.on_open_urls(move |urls| {
        if urls.iter().any(|url| opens_settings(url)) {
            // A send fails only once the receiver is gone, while the app quits.
            let _ = links.try_send(TrayCommand::Settings);
        }
    });
    application.run(move |cx| {
        cx.set_activation_policy(ActivationPolicy::Accessory);
        let store = JobsStore::new();
        if let Err(error) = install_surface(cx, commands, &store) {
            tracing::error!(%error, "cannot add Nerve to the menu bar");
            cx.quit();
            return;
        }
        // The first frame may change nothing, so apply "hide when idle" now.
        update_ribbon(cx);
        follow_tray(cx, receiver);
        panel::install_row_actions(cx, actions::MacRowActions);
        let reader = notifications::install(cx, &store);
        notifications::configure(cx);
        follow_environment(cx);
        settings_watch::watch(cx, settings_changed);
        follow_hub(cx, store, reader);
        show_panel(cx);
    });
}

/// `nerve://settings`: what the Tether panel's Settings button opens.
fn opens_settings(url: &str) -> bool {
    url.trim_end_matches('/')
        .eq_ignore_ascii_case("nerve://settings")
}

fn install_surface(
    cx: &mut App,
    commands: async_channel::Sender<TrayCommand>,
    store: &JobsStore,
) -> Result<(), Box<dyn Error>> {
    let now = Instant::now();
    let prefs = Preferences::load();
    let ribbon = Ribbon::new(now, prefs);
    cx.set_global(prefs);
    let style = ribbon_style(cx);
    let snapshot = store.snapshot();
    let tooltip = tray_tooltip(&snapshot, None, now);
    let icon = ribbon.frame(now, style.0, style.1).icon()?;
    let tray = create_tray(commands, icon, &tooltip)?;
    cx.set_global(Surface {
        tray,
        tooltip,
        ribbon,
        ribbon_ticking: false,
        ribbon_visible: true,
        ribbon_style: style,
        ribbon_errors: Throttle::default(),
        visibility_errors: Throttle::default(),
        snapshot,
        panel: None,
        dismissed: None,
        clicked: None,
    });
    Ok(())
}

fn follow_tray(cx: &mut App, receiver: async_channel::Receiver<TrayCommand>) {
    cx.spawn(async move |cx| {
        while let Ok(command) = receiver.recv().await {
            cx.update(|cx| match command {
                TrayCommand::Toggle(rect) => toggle_panel(cx, rect),
                TrayCommand::Settings => show_settings(cx),
                TrayCommand::Quit => cx.quit(),
            });
        }
    })
    .detach();
}

/// Read the hub on a thread of its own and hand every new snapshot to the UI,
/// then raise whatever notifications the hub routed here.
fn follow_hub(cx: &mut App, store: JobsStore, reader: Notifications) {
    // One pending wake is enough. Every wake reads the latest full snapshot,
    // so a full channel already has the next read queued.
    let (updates, receiver) = async_channel::bounded(1);
    store.clone().spawn_reader(
        hub_locator(),
        stream_path(SURFACE_LABEL),
        reader,
        move || {
            let _ = updates.try_send(());
        },
    );
    cx.spawn(async move |cx| {
        while receiver.recv().await.is_ok() {
            let snapshot = store.snapshot();
            cx.update(|cx| {
                update_snapshot(snapshot, cx);
                notifications::deliver_pending(cx);
            });
        }
    })
    .detach();
}

/// The usual install search, then the hub bundled next to this executable.
///
/// The bundle's own copy is a debug build inside `target/`, which the next
/// build deletes. Whichever binary runs `ensure` first becomes this machine's
/// hub, so the bundled one is only the fallback for a machine with none.
fn hub_locator() -> HubLocator<FileProbe> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let locator = HubLocator::new(FileProbe, home);
    match std::env::current_exe() {
        Ok(exe) => match exe.parent() {
            Some(bundle) => locator.with_fallback(bundle),
            None => locator,
        },
        Err(error) => {
            tracing::warn!(%error, "cannot find the bundled hub");
            locator
        }
    }
}

fn toggle_panel(cx: &mut App, rect: Rect) {
    let surface = cx.global_mut::<Surface>();
    surface.clicked = Some(rect);
    let panel = surface.panel.take();
    let dismissed = surface.dismissed.take();
    let closed = panel.is_some_and(|panel| {
        panel
            .update(cx, |_, window, _| window.remove_window())
            .is_ok()
    });
    // The click that closed the panel must not immediately reopen it.
    if !closed && can_reopen(dismissed, Instant::now()) {
        show_panel(cx);
    }
}

/// The panel closed itself because it lost focus.
pub(crate) fn panel_dismissed(cx: &mut App) {
    cx.global_mut::<Surface>().dismissed = Some(Instant::now());
}

fn create_tray(
    commands: async_channel::Sender<TrayCommand>,
    icon: Icon,
    tooltip: &str,
) -> Result<TrayIcon, Box<dyn Error>> {
    let menu = Menu::new();
    menu.append(&MenuItem::with_id(SETTINGS_ID, "Settings…", true, None))?;
    menu.append(&MenuItem::with_id(QUIT_ID, "Quit Nerve", true, None))?;

    // A send fails only once the receiver is gone, while the app quits.
    let clicks = commands.clone();
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            rect,
            ..
        } = event
        {
            let _ = clicks.try_send(TrayCommand::Toggle(rect));
        }
    }));
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let command = match event.id().as_ref() {
            QUIT_ID => TrayCommand::Quit,
            SETTINGS_ID => TrayCommand::Settings,
            _ => return,
        };
        let _ = commands.try_send(command);
    }));

    Ok(TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip(tooltip)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()?)
}

fn update_snapshot(snapshot: Arc<JobsSnapshot>, cx: &mut App) {
    let (_, motion) = ribbon_style(cx);
    let now = Instant::now();
    let previous = cx.try_global::<OfflineSince>().and_then(|since| since.0);
    let surface = cx.global_mut::<Surface>();
    if Arc::ptr_eq(&surface.snapshot, &snapshot) {
        return;
    }
    let since = offline_since(previous, surface.snapshot.offline, &snapshot, now);
    let changed = surface.ribbon.replace(&snapshot, now, motion);
    surface.snapshot = Arc::clone(&snapshot);
    let panel = surface.panel;
    cx.set_global(OfflineSince(since));
    update_tooltip(cx);
    if since.is_some() && previous.is_none() {
        update_tooltip_after_grace(cx);
    }
    if changed {
        update_ribbon(cx);
    }
    if let Some(panel) = panel
        && panel
            .update(cx, |panel, _, cx| panel.replace_snapshot(snapshot, cx))
            .is_err()
    {
        cx.global_mut::<Surface>().panel = None;
    }
    crate::settings::refresh(cx);
}

/// The menu bar item's hover text: how many jobs are active, as Swift's
/// label says, or that the hub is gone once the panel's grace has passed.
fn tray_tooltip(snapshot: &JobsSnapshot, offline_since: Option<Instant>, now: Instant) -> String {
    let offline = if lost(snapshot, offline_since, now) {
        Offline::HubDown
    } else {
        Offline::No
    };
    tooltip::render(snapshot.summary.total, None, offline)
}

fn update_tooltip(cx: &mut App) {
    let since = cx.try_global::<OfflineSince>().and_then(|since| since.0);
    let surface = cx.global_mut::<Surface>();
    let text = tray_tooltip(&surface.snapshot, since, Instant::now());
    if text == surface.tooltip {
        return;
    }
    match surface.tray.set_tooltip(Some(&text)) {
        Ok(()) => surface.tooltip = text,
        Err(error) => tracing::error!(%error, "cannot update the menu bar tooltip"),
    }
}

/// A drop says nothing until the grace ends; then the tooltip says offline,
/// unless a frame arrived in the meantime.
fn update_tooltip_after_grace(cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(GRACE).await;
        cx.update(update_tooltip);
    })
    .detach();
}

pub(crate) fn show_panel(cx: &mut App) {
    let Some(panel) = cx.try_global::<Surface>().map(|surface| surface.panel) else {
        return;
    };
    if let Some(panel) = panel
        && panel
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return;
    }
    let surface = cx.global::<Surface>();
    let snapshot = Arc::clone(&surface.snapshot);
    let prefs = *cx.global::<Preferences>();
    let (display_id, bounds) = match tray_anchor(&surface.tray, surface.clicked, prefs) {
        Some((display_id, bounds)) => (Some(display_id), bounds),
        None => {
            let panel_size = size(px(prefs.panel_width), px(initial_height(prefs)));
            (None, Bounds::centered(None, panel_size, cx))
        }
    };

    match cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            display_id,
            titlebar: None,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            ..Default::default()
        },
        |window, cx| {
            window.set_window_title(PANEL_TITLE);
            cx.new(|cx| Panel::new(snapshot, window, cx))
        },
    ) {
        Ok(panel) => cx.global_mut::<Surface>().panel = Some(panel),
        Err(error) => tracing::error!(%error, "cannot open the panel"),
    }
}

pub(crate) fn show_settings(cx: &mut App) {
    crate::settings::show(cx);
    let panel = cx.global_mut::<Surface>().panel.take();
    if let Some(panel) = panel {
        // Already gone is as good as closed.
        let _ = panel.update(cx, |_, window, _| window.remove_window());
    }
}

/// The hub's latest snapshot, as the panel and the ribbon have it.
pub(crate) fn snapshot(cx: &App) -> Arc<JobsSnapshot> {
    Arc::clone(&cx.global::<Surface>().snapshot)
}

/// The settings blob changed: here, in Settings, or in another process.
pub(crate) fn settings_changed(cx: &mut App) {
    apply_preferences(cx, Preferences::load());
    notifications::configure(cx);
    crate::settings::refresh(cx);
}

/// Repaint the ribbon when Light/Dark or Reduce Motion changes, idle or not.
fn follow_environment(cx: &mut App) {
    // One pending wake is enough: every wake repaints from the current state.
    let (wake, receiver) = async_channel::bounded(1);
    cx.set_global(observers::observe(wake));
    cx.spawn(async move |cx| {
        while receiver.recv().await.is_ok() {
            cx.background_executor().timer(APPEARANCE_SETTLE).await;
            cx.update(update_ribbon);
        }
    })
    .detach();
}

/// A banner was clicked: Open its job, as the row's Open does. When that
/// took the user nowhere (Open only copied, or failed), show the panel; when
/// the panel shows, expand and scroll to the job's row.
pub(crate) fn open_from_notification(cx: &mut App, job_id: Option<String>) {
    let surface = cx.global::<Surface>();
    let snapshot = Arc::clone(&surface.snapshot);
    let panel_open = surface.panel.is_some();
    let job = job_id
        .as_deref()
        .and_then(|id| snapshot.jobs.iter().find(|job| job.id == id));
    let outcome = job.map(|job| actions::perform(job, RowAction::Open));
    if let Some(outcome) = outcome.as_ref().filter(|outcome| !outcome.succeeded) {
        tracing::warn!(
            message = outcome.message,
            "opening a clicked notification's job failed"
        );
    }
    let opened = outcome.is_some_and(|outcome| outcome.opened);
    if !opened {
        cx.activate(true);
        show_panel(cx);
    }
    if let Some(id) = job_id.filter(|_| !opened || panel_open) {
        reveal_in_panel(cx, &id);
    }
}

fn reveal_in_panel(cx: &mut App, job_id: &str) {
    let Some(panel) = cx.global::<Surface>().panel else {
        return;
    };
    if panel
        .update(cx, |panel, _, cx| panel.reveal(job_id, cx))
        .is_err()
    {
        cx.global_mut::<Surface>().panel = None;
    }
}

pub(crate) fn update_preferences(cx: &mut App, update: impl FnOnce(&mut Preferences)) {
    let previous = *cx.global::<Preferences>();
    let mut prefs = previous;
    update(&mut prefs);
    prefs = prefs.clamped();
    if prefs == previous {
        return;
    }
    prefs.save_changes(previous);
    apply_preferences(cx, prefs);
}

fn apply_preferences(cx: &mut App, prefs: Preferences) {
    if prefs == *cx.global::<Preferences>() {
        return;
    }
    cx.set_global(prefs);
    let now = Instant::now();
    let (_, motion) = ribbon_style(cx);
    let surface = cx.global_mut::<Surface>();
    surface.ribbon.set_preferences(prefs, now);
    surface.ribbon.replace(&surface.snapshot, now, motion);
    update_ribbon(cx);
}

/// `(dark, motion)`: how the ribbon is painted right now.
///
/// An offline hub does not still the ribbon: Swift's label keeps its motion
/// over the last received status (`MenuBarRibbonLabel.ambientActive`).
fn ribbon_style(cx: &App) -> (bool, bool) {
    let prefs = cx.global::<Preferences>();
    let motion = prefs.animations_enabled
        && (!prefs.respect_system_reduce_motion
            || !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion());
    (is_dark(cx.window_appearance()), motion)
}

fn update_ribbon(cx: &mut App) {
    let delay = paint_ribbon(cx, true);
    if cx.global::<Surface>().ribbon_ticking || delay.is_none() {
        return;
    }
    cx.global_mut::<Surface>().ribbon_ticking = true;
    cx.spawn(async move |cx| {
        let mut delay = delay;
        while let Some(interval) = delay {
            cx.background_executor().timer(interval).await;
            delay = cx.update(|cx| paint_ribbon(cx, false));
        }
        cx.update(|cx| cx.global_mut::<Surface>().ribbon_ticking = false);
    })
    .detach();
}

/// Paint one ribbon frame; `Some(delay)` until the next one is due.
fn paint_ribbon(cx: &mut App, force: bool) -> Option<Duration> {
    let prefs = *cx.global::<Preferences>();
    let style = ribbon_style(cx);
    let (dark, motion) = style;
    let surface = cx.global_mut::<Surface>();
    let visible = !prefs.hide_when_idle || surface.snapshot.summary.total > 0;
    if visible != surface.ribbon_visible {
        match surface.tray.set_visible(visible) {
            Ok(()) => surface.ribbon_visible = visible,
            Err(error) => report(
                &mut surface.visibility_errors,
                "cannot change the menu bar item's visibility",
                &error,
            ),
        }
    }
    let now = Instant::now();
    if force || motion || surface.ribbon_style != style {
        surface.ribbon_style = style;
        let frame = surface.ribbon.frame(now, dark, motion);
        if let Err(error) = frame
            .icon()
            .map_err(Box::<dyn Error>::from)
            .and_then(|icon| surface.tray.set_icon(Some(icon)).map_err(Into::into))
        {
            report(
                &mut surface.ribbon_errors,
                "cannot update the ribbon",
                &error,
            );
        }
    }

    (prefs.animations_enabled && surface.ribbon.needs_frame(now)).then_some(if motion {
        FRAME_INTERVAL
    } else {
        STILL_FRAME_INTERVAL
    })
}

/// Log a failure that may repeat every frame, at most once per window.
fn report(throttle: &mut Throttle, what: &'static str, error: &dyn Display) {
    if let Some(suppressed) = throttle.allow(Instant::now()) {
        tracing::error!(%error, suppressed, "{what}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_settings_link_opens_settings() {
        assert!(opens_settings("nerve://settings"));
        assert!(opens_settings("nerve://settings/"));
        assert!(opens_settings("NERVE://Settings"));
        assert!(!opens_settings("nerve://job/42"));
        assert!(!opens_settings("https://settings"));
    }

    #[test]
    fn the_tooltip_counts_active_jobs_and_says_offline_only_after_the_grace() {
        let now = Instant::now();
        let mut snapshot = JobsSnapshot::default();
        snapshot.summary.total = 3;
        assert_eq!(tray_tooltip(&snapshot, None, now), "Nerve — 3 active jobs");

        snapshot.offline = true;
        assert_eq!(
            tray_tooltip(&snapshot, Some(now), now + GRACE / 2),
            "Nerve — 3 active jobs"
        );
        assert_eq!(
            tray_tooltip(&snapshot, Some(now), now + GRACE),
            "Nerve — offline (hub not running)\nlast seen 3 active jobs"
        );
    }
}

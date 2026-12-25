//! The app's composition root: the menu bar item, the hub reader, the panel.

mod instance;

use std::{
    error::Error,
    fmt::Display,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use gpui::{
    ActivationPolicy, App, AppContext, Bounds, Render, WindowBounds, WindowKind, WindowOptions, px,
    size,
};
use nervi_surface_core::{
    action::RowAction,
    locate::{FileProbe, HubLocator},
    log::Throttle,
    panel::can_reopen,
    store::{JobsSnapshot, JobsStore, Notifications},
    stream::stream_path,
};
use objc2_app_kit::NSWorkspace;
use tray_icon::{
    Icon, MouseButton, MouseButtonState, Rect, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

use crate::actions;
use crate::activity;
use crate::anchor::{initial_height, tray_anchor};
use crate::keep_awake;
use crate::notifications;
use crate::observers;
use crate::panel::{
    self, PANEL_TITLE, Panel,
    connection::{GRACE, OfflineSince, headline, offline_since, tray_tooltip},
    theme::is_dark,
};
use crate::panel_icons::PanelIcons;
use crate::preferences::Preferences;
use crate::ribbon::{FRAME_INTERVAL, Ribbon};
use crate::settings::corporis_window::{Slot, open_window};
use crate::settings_watch;
use crate::tray_menu::{SIZE as MENU_SIZE, TrayMenu};

/// How long the welcome coach waits for the status item's place, and how
/// often it looks.
const PLACED_WAIT: Duration = Duration::from_secs(2);
const PLACED_POLL: Duration = Duration::from_millis(50);
/// The log file's name, `nervi-macos.log`.
const LOG_COMPONENT: &str = "nervi-macos";
/// The label this surface attaches under.
const SURFACE_LABEL: &str = "macos";
/// How long after an appearance notification NSApp reports the new look.
const APPEARANCE_SETTLE: Duration = Duration::from_millis(200);
/// How often a ribbon that is not moving checks whether it should.
const STILL_FRAME_INTERVAL: Duration = Duration::from_millis(400);

enum TrayCommand {
    /// A completed click, with where the clicked status item sits.
    Toggle(Rect),
    /// The global shortcut: open the panel, or close it.
    Shortcut,
    Show,
    Settings,
    Menu(Rect),
}

struct Surface {
    tray: TrayIcon,
    menu: Slot<TrayMenu>,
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
    panel: Slot<Panel>,
    /// The job to show in the panel once it has opened.
    reveal: Option<String>,
    /// When losing focus last closed the panel.
    dismissed: Option<Instant>,
    /// The status item last clicked; each display's menu bar has its own.
    clicked: Option<Rect>,
    /// The hub reader's store, so the panel's Retry can wake it.
    store: JobsStore,
}

impl gpui::Global for Surface {}

pub(crate) fn run() {
    let (commands, receiver) = async_channel::unbounded();
    let settings = std::env::args().skip(1).any(|arg| opens_settings(&arg));
    let _instance = match instance::claim(commands.clone(), settings) {
        Ok(Some(instance)) => instance,
        Ok(None) => return,
        Err(error) => {
            eprintln!("Nervi: {error}");
            std::process::exit(1);
        }
    };
    nervi_surface_core::log::init(LOG_COMPONENT, env!("CARGO_CRATE_NAME"));
    log_panics();
    if settings {
        let _ = commands.try_send(TrayCommand::Settings);
    }
    let application = gpui_platform::application().with_assets(PanelIcons);
    application.on_reopen(show_panel);
    let links = commands.clone();
    let shortcut_commands = commands.clone();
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
            tracing::error!(%error, "cannot add Nervi to the menu bar");
            cx.quit();
            return;
        }
        // Before anything else: a notification clicked while Nervi was not
        // running is answered to the delegate during launch.
        let reader = notifications::install(cx, &store);
        // The first frame may change nothing, so apply "hide when idle" now.
        update_ribbon(cx);
        let presses = shortcut_commands.clone();
        crate::shortcut::install(cx, move || {
            // A send fails only once the receiver is gone, while the app quits.
            let _ = presses.try_send(TrayCommand::Shortcut);
        });
        crate::shortcut::apply(cx, cx.global::<Preferences>().panel_shortcut_enabled);
        follow_tray(cx, receiver);
        panel::install_row_actions(cx, actions::MacRowActions);
        notifications::configure(cx);
        follow_environment(cx);
        keep_awake::install(cx);
        activity::install(cx);
        settings_watch::watch(cx, settings_changed);
        follow_hub(cx, store, reader);
        // The welcome coach is drawn in the panel; after it, the panel opens
        // when asked.
        if !cx.global::<Preferences>().has_completed_first_run {
            welcome(cx);
        }
    });
}

/// Open the panel for the welcome coach once the status item has its place
/// in the menu bar, so the panel opens under it; after [`PLACED_WAIT`] it
/// opens anyway. A menu-bar app is not made active by its own launch, and
/// the panel closes when Nervi is not active: Nervi comes forward first.
fn welcome(cx: &mut App) {
    cx.spawn(async move |cx| {
        let deadline = Instant::now() + PLACED_WAIT;
        while Instant::now() < deadline {
            let placed = cx.update(|cx| {
                let surface = cx.global::<Surface>();
                tray_anchor(&surface.tray, None, 1., *cx.global::<Preferences>()).is_some()
            });
            if placed {
                break;
            }
            cx.background_executor().timer(PLACED_POLL).await;
        }
        cx.update(|cx| {
            cx.activate(true);
            show_panel(cx);
        });
    })
    .detach();
}

/// `nervi://settings`: what the Cordis panel's Settings button opens.
fn opens_settings(url: &str) -> bool {
    url.trim_end_matches('/')
        .eq_ignore_ascii_case("nervi://settings")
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
        menu: Slot::Empty,
        tooltip,
        ribbon,
        ribbon_ticking: false,
        ribbon_visible: true,
        ribbon_style: style,
        ribbon_errors: Throttle::default(),
        visibility_errors: Throttle::default(),
        snapshot,
        panel: Slot::Empty,
        reveal: None,
        dismissed: None,
        clicked: None,
        store: store.clone(),
    });
    Ok(())
}

fn follow_tray(cx: &mut App, receiver: async_channel::Receiver<TrayCommand>) {
    cx.spawn(async move |cx| {
        while let Ok(command) = receiver.recv().await {
            cx.update(|cx| match command {
                TrayCommand::Toggle(rect) => toggle_panel(cx, rect),
                TrayCommand::Shortcut => shortcut_pressed(cx),
                TrayCommand::Show => {
                    cx.activate(true);
                    show_panel(cx);
                }
                TrayCommand::Settings => show_settings(cx),
                TrayCommand::Menu(rect) => show_menu(cx, rect),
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
        format!("{}&opens=true", stream_path(SURFACE_LABEL)),
        reader,
        move || {
            let _ = updates.try_send(());
        },
    );
    cx.spawn(async move |cx| {
        while receiver.recv().await.is_ok() {
            let snapshot = store.snapshot();
            cx.update(|cx| {
                open_for_others(&store, &snapshot, cx);
                update_snapshot(snapshot, cx);
                notifications::deliver_pending(cx);
            });
        }
        // The reader thread is gone (a panic, already in the log): what is on
        // screen is no longer live, and must not look it.
        tracing::error!("the hub reader stopped; showing the last status as offline");
        let stopped = Arc::new(JobsSnapshot {
            offline: true,
            ..(*store.snapshot()).clone()
        });
        cx.update(|cx| update_snapshot(stopped, cx));
    })
    .detach();
}

/// Open what another surface asked for through the hub: a sandboxed app
/// reaches only its own tabs, never a Terminal or iTerm2 one. The answer is
/// the row's own Open, and whether it landed.
fn open_for_others(store: &JobsStore, snapshot: &JobsSnapshot, cx: &mut App) {
    for request in store.drain_open_requests() {
        let outcome = snapshot
            .jobs
            .iter()
            .find(|job| job.id == request.job_id)
            .map(|job| panel::perform_row_action(job, RowAction::Open, cx));
        let store = store.clone();
        cx.spawn(async move |_| {
            let opened = match outcome {
                Some(outcome) => outcome.await.opened,
                None => false,
            };
            store.open_result(request.id, opened);
        })
        .detach();
    }
}

/// Where the hub bundled next to this executable ranks in the install search.
///
/// A release bundle's hub is its own release: asked first, so `ensure` can
/// replace an older hub on the machine. A dev bundle's copy is a debug build
/// inside `target/`, which the next build deletes, so there it is only the
/// fallback for a machine with none.
fn hub_locator() -> HubLocator<FileProbe> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let locator = HubLocator::new(FileProbe, home);
    match std::env::current_exe() {
        Ok(exe) => match exe.parent() {
            Some(bundle) if cfg!(debug_assertions) => locator.with_fallback(bundle),
            Some(bundle) => locator.with_first(bundle),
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
    let panel = std::mem::replace(&mut surface.panel, Slot::Empty);
    let dismissed = surface.dismissed.take();
    let closed = close(panel, cx);
    // The click that closed the panel must not immediately reopen it.
    if !closed && can_reopen(dismissed, Instant::now()) {
        show_panel(cx);
    }
}

/// Send a panic to the log file before the default hook prints it: an app
/// opened from Finder has no terminal to print to.
fn log_panics() {
    let print = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|at| format!("{}:{}", at.file(), at.line()))
            .unwrap_or_default();
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|text| (*text).to_owned())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        tracing::error!(location, message, "Nervi panicked");
        print(info);
    }));
}

/// The global shortcut: close the panel if it is open, else open it and
/// bring Nervi forward so the keyboard reaches it.
fn shortcut_pressed(cx: &mut App) {
    if close_panel(cx) {
        return;
    }
    cx.activate(true);
    show_panel(cx);
}

/// Redraw the panel, if it is open, with the colours as they are now.
/// Close the window of `slot`, or keep it from opening; whether there was one.
fn close<V: Render + 'static>(slot: Slot<V>, cx: &mut App) -> bool {
    match slot {
        Slot::Empty => false,
        // Dropped with the slot, the request opens nothing.
        Slot::Opening(_) => true,
        Slot::Open(window) => window
            .update(cx, |_, window, _| window.remove_window())
            .is_ok(),
    }
}

fn close_panel(cx: &mut App) -> bool {
    let panel = std::mem::replace(&mut cx.global_mut::<Surface>().panel, Slot::Empty);
    close(panel, cx)
}

fn redraw_panel(cx: &mut App) {
    if let Some(panel) = cx.global::<Surface>().panel.window() {
        // Gone is as good as redrawn.
        let _ = panel.update(cx, |_, _, cx| cx.notify());
    }
}

/// Whether the panel is on screen. A handle to a window that already
/// closed does not count.
pub(crate) fn panel_open(cx: &mut App) -> bool {
    cx.global::<Surface>()
        .panel
        .window()
        .is_some_and(|panel| panel.update(cx, |_, _, _| ()).is_ok())
}

/// The panel closed itself because it lost focus.
pub(crate) fn panel_dismissed(cx: &mut App) {
    let surface = cx.global_mut::<Surface>();
    surface.dismissed = Some(Instant::now());
    surface.panel = Slot::Empty;
}

fn show_menu(cx: &mut App, rect: Rect) {
    let menu = std::mem::replace(&mut cx.global_mut::<Surface>().menu, Slot::Empty);
    if close(menu, cx) {
        return;
    }
    let surface = cx.global::<Surface>();
    let title = headline(&surface.tooltip);
    let anchor = crate::anchor::popup_anchor(&surface.tray, Some(rect), MENU_SIZE.0, MENU_SIZE.1);
    let (display_id, bounds) = match anchor {
        Some((id, bounds)) => (Some(id), bounds),
        None => (
            None,
            Bounds::centered(None, size(px(MENU_SIZE.0), px(MENU_SIZE.1)), cx),
        ),
    };
    cx.activate(true);
    let opening = open_window(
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
        cx,
        |window, cx| cx.new(|cx| TrayMenu::new(title, window, cx)),
        |opened, cx| {
            cx.global_mut::<Surface>().menu = opened.map(Slot::Open).unwrap_or_else(|error| {
                tracing::error!(%error, "cannot open the tray menu");
                Slot::Empty
            });
        },
    );
    cx.global_mut::<Surface>().menu = Slot::Opening(opening);
}

fn create_tray(
    commands: async_channel::Sender<TrayCommand>,
    icon: Icon,
    tooltip: &str,
) -> Result<TrayIcon, Box<dyn Error>> {
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click {
            button,
            button_state: MouseButtonState::Up,
            rect,
            ..
        } = event
        {
            let command = match button {
                MouseButton::Left => TrayCommand::Toggle(rect),
                MouseButton::Right => TrayCommand::Menu(rect),
                _ => return,
            };
            let _ = commands.try_send(command);
        }
    }));
    Ok(TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip(tooltip)
        .with_menu_on_right_click(false)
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
    let panel = surface.panel.window();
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
        cx.global_mut::<Surface>().panel = Slot::Empty;
    }
    keep_awake::update(cx);
    crate::settings::snapshot_changed(cx);
}

fn update_tooltip(cx: &mut App) {
    let since = cx.try_global::<OfflineSince>().and_then(|since| since.0);
    let surface = cx.global_mut::<Surface>();
    let text = tray_tooltip(&surface.snapshot, since, Instant::now());
    if text == surface.tooltip {
        return;
    }
    match surface.tray.set_tooltip(Some(&text)) {
        Ok(()) => {
            let menu = surface.menu.window();
            surface.tooltip = text;
            let title = headline(&surface.tooltip);
            if let Some(menu) = menu {
                let _ = menu.update(cx, |menu, _, cx| menu.update_headline(title, cx));
            }
        }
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
    let Some(surface) = cx.try_global::<Surface>() else {
        return;
    };
    if matches!(surface.panel, Slot::Opening(_)) {
        return;
    }
    if let Some(panel) = surface.panel.window()
        && panel
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return;
    }
    let surface = cx.global::<Surface>();
    let snapshot = Arc::clone(&surface.snapshot);
    let prefs = *cx.global::<Preferences>();
    let height = initial_height(prefs, panel::last_fit(cx));
    let (display_id, bounds) = match tray_anchor(&surface.tray, surface.clicked, height, prefs) {
        Some((display_id, bounds)) => (Some(display_id), bounds),
        None => {
            let panel_size = size(px(prefs.panel_width), px(height));
            (None, Bounds::centered(None, panel_size, cx))
        }
    };

    let opening = open_window(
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
        cx,
        |window, cx| {
            window.set_window_title(PANEL_TITLE);
            cx.new(|cx| Panel::new(snapshot, window, cx))
        },
        |opened, cx| {
            let surface = cx.global_mut::<Surface>();
            surface.panel = opened.map(Slot::Open).unwrap_or_else(|error| {
                tracing::error!(%error, "cannot open the panel");
                Slot::Empty
            });
            if let Some(id) = surface.reveal.take() {
                reveal_in_panel(cx, &id);
            }
        },
    );
    let surface = cx.global_mut::<Surface>();
    surface.panel = Slot::Opening(opening);
    surface.reveal = None;
}

pub(crate) fn show_settings(cx: &mut App) {
    crate::settings::show(cx);
    close_panel(cx);
}

/// Reconnect to the hub now instead of waiting out the reader's backoff;
/// the reader runs `ensure` again on the way.
pub(crate) fn retry_hub(cx: &App) {
    cx.global::<Surface>().store.retry_now();
}

/// The hub's latest snapshot, as the panel and the ribbon have it.
pub(crate) fn snapshot(cx: &App) -> Arc<JobsSnapshot> {
    // A snapshot run has no menu bar item: its sample stands in.
    #[cfg(feature = "snapshot")]
    if let Some(sample) = crate::snapshot::jobs(cx) {
        return sample;
    }
    Arc::clone(&cx.global::<Surface>().snapshot)
}

/// The settings blob changed: here, in Settings, or in another process.
pub(crate) fn settings_changed(cx: &mut App) {
    apply_preferences(cx, Preferences::load());
    notifications::configure(cx);
    crate::settings::reload(cx);
}

/// Repaint the ribbon and the panel when Light/Dark, the accent colour or an
/// accessibility display option changes, idle or not.
fn follow_environment(cx: &mut App) {
    // One pending wake is enough: every wake repaints from the current state.
    let (wake, receiver) = async_channel::bounded(1);
    cx.set_global(observers::observe(wake));
    panel::theme::environment_changed(cx);
    cx.spawn(async move |cx| {
        while receiver.recv().await.is_ok() {
            cx.background_executor().timer(APPEARANCE_SETTLE).await;
            cx.update(|cx| {
                panel::theme::environment_changed(cx);
                update_ribbon(cx);
                redraw_panel(cx);
            });
        }
    })
    .detach();
}

/// A banner was clicked: Open its job, as the row's Open does. When that
/// took the user nowhere (Open only copied, or failed), show the panel; when
/// the panel shows, expand and scroll to the job's row.
pub(crate) fn open_from_notification(cx: &mut App, job_id: Option<String>) {
    let panel_open = panel_open(cx);
    let snapshot = Arc::clone(&cx.global::<Surface>().snapshot);
    let job = job_id
        .as_deref()
        .and_then(|id| snapshot.jobs.iter().find(|job| job.id == id));
    let Some(job) = job else {
        // The job left, or the banner named none: the panel says what is now.
        cx.activate(true);
        show_panel(cx);
        return;
    };
    let outcome = panel::perform_row_action(job, RowAction::Open, cx);
    cx.spawn(async move |cx| {
        let outcome = outcome.await;
        if !outcome.succeeded {
            tracing::warn!(
                message = outcome.message,
                "opening a clicked notification's job failed"
            );
        }
        let opened = outcome.opened;
        cx.update(|cx| {
            if !opened {
                cx.activate(true);
                show_panel(cx);
            }
            if let Some(id) = job_id.filter(|_| !opened || panel_open) {
                reveal_in_panel(cx, &id);
            }
        });
    })
    .detach();
}

fn reveal_in_panel(cx: &mut App, job_id: &str) {
    let surface = cx.global_mut::<Surface>();
    if matches!(surface.panel, Slot::Opening(_)) {
        surface.reveal = Some(job_id.to_owned());
    }
    let Some(panel) = surface.panel.window() else {
        return;
    };
    if panel
        .update(cx, |panel, _, cx| panel.reveal(job_id, cx))
        .is_err()
    {
        cx.global_mut::<Surface>().panel = Slot::Empty;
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
    crate::shortcut::apply(cx, prefs.panel_shortcut_enabled);
    keep_awake::update(cx);
    let now = Instant::now();
    let (_, motion) = ribbon_style(cx);
    let surface = cx.global_mut::<Surface>();
    surface.ribbon.set_preferences(prefs, now);
    surface.ribbon.replace(&surface.snapshot, now, motion);
    update_ribbon(cx);
}

/// `(dark, motion)`: how the ribbon is painted right now.
///
/// An offline hub does not still the ribbon: it keeps its motion over the
/// last received status.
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
    use crate::panel::connection::needs_you;
    use nervi_surface_core::store::HubProblem;

    #[test]
    fn only_the_settings_link_opens_settings() {
        assert!(opens_settings("nervi://settings"));
        assert!(opens_settings("nervi://settings/"));
        assert!(opens_settings("NERVI://Settings"));
        assert!(!opens_settings("nervi://job/42"));
        assert!(!opens_settings("https://settings"));
    }

    #[test]
    fn the_tooltip_names_the_first_job_that_needs_you() {
        let snapshot = JobsSnapshot {
            jobs: nervi_surface_core::testkit::jobs(serde_json::json!([
                {"id": "busy", "name": "build", "current": {"type": "tool"}},
                {"id": "ask", "name": "review", "attention": {"level": "required", "reason": "input"}}
            ])),
            ..JobsSnapshot::default()
        };
        assert_eq!(needs_you(&snapshot).map(|job| job.id.as_str()), Some("ask"));
        assert_eq!(
            headline("Nervi — 2 active jobs\n▸ review"),
            "Nervi — 2 active jobs"
        );
    }

    #[test]
    fn a_missing_hub_says_it_is_not_installed() {
        let now = Instant::now();
        let snapshot = JobsSnapshot {
            offline: true,
            problem: Some(HubProblem::Missing),
            ..JobsSnapshot::default()
        };
        assert_eq!(
            tray_tooltip(&snapshot, Some(now), now + GRACE),
            "Nervi — nervi-hub not installed"
        );
    }

    #[test]
    fn the_tooltip_counts_active_jobs_and_says_offline_only_after_the_grace() {
        let now = Instant::now();
        let mut snapshot = JobsSnapshot::default();
        snapshot.summary.total = 3;
        assert_eq!(tray_tooltip(&snapshot, None, now), "Nervi — 3 active jobs");

        snapshot.offline = true;
        assert_eq!(
            tray_tooltip(&snapshot, Some(now), now + GRACE / 2),
            "Nervi — 3 active jobs"
        );
        assert_eq!(
            tray_tooltip(&snapshot, Some(now), now + GRACE),
            "Nervi — offline (hub not running)\nlast seen 3 active jobs"
        );
    }
}

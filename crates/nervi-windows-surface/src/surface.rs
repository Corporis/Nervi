use crate::settings::corporis_window::{Slot, open_window};
use crate::{
    app,
    panel::{self, Panel},
    panel_icons::PanelIcons,
    preferences::Preferences,
};
use crate::{
    panel::connection::{GRACE, OfflineSince, headline, tray_tooltip},
    ribbon::{FRAME_INTERVAL, Ribbon},
    tray_menu::TrayMenu,
};
use async_channel::Sender;
use gpui::{App, Bounds, QuitMode, Window, WindowBounds, WindowOptions, prelude::*, px, size};
use nervi_surface_core::{
    locate::{FileProbe, HubLocator},
    store::{JobsStore, Notifications},
    stream::stream_path,
};
use nervi_windows_surface::{
    flyout::anchor,
    platform::{aumid, autostart, instance},
};
use std::{cell::RefCell, path::PathBuf, rc::Rc, time::Instant};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub(crate) enum Event {
    Toggle,
    Show,
    Refresh,
    Open(String),
    Reveal { id: String, show: bool },
    Settings,
    Menu,
    RibbonFrame,
    Tooltip,
}

pub(crate) fn reduced_motion() -> bool {
    windows::UI::ViewManagement::UISettings::new()
        .and_then(|settings| settings.AnimationsEnabled())
        .is_ok_and(|enabled| !enabled)
}

/// The panel, and the job to show in it once it has opened.
struct Shown {
    window: Slot<Panel>,
    reveal: Option<String>,
}

struct Surface {
    store: JobsStore,
    tray: TrayIcon,
    ribbon: Ribbon,
    frame: Option<gpui::Task<()>>,
    visible: bool,
    tooltip: String,
    // Shared with the requests that open them, which record the window.
    menu: Rc<RefCell<Slot<TrayMenu>>>,
    panel: Rc<RefCell<Shown>>,
    commands: Sender<Event>,
}

impl Surface {
    fn show(&mut self, toggle: bool, cx: &mut App) {
        if matches!(self.panel.borrow().window, Slot::Opening(_)) {
            if toggle {
                self.panel.borrow_mut().window = Slot::Empty;
            }
            return;
        }
        let panel = self.panel.borrow().window.window();
        if let Some(panel) = panel {
            if panel
                .update(cx, |_, w, _| {
                    if toggle {
                        w.remove_window();
                    } else {
                        w.activate_window();
                    }
                })
                .is_ok()
            {
                return;
            }
        }
        let prefs = cx.global::<Preferences>();
        let height = if prefs.fit_panel {
            panel::last_fit(cx).unwrap_or(panel::COMPACT_START_HEIGHT)
        } else {
            prefs.panel_height
        };
        let panel_size = (prefs.panel_width, height);
        let options = self.popup_options(panel_size, cx);
        let snapshot = self.store.snapshot();
        let build = move |window: &mut Window, cx: &mut App| {
            window.set_window_title(panel::PANEL_TITLE);
            cx.new(|cx| Panel::new(snapshot, window, cx))
        };
        let shown = self.panel.clone();
        let opening = open_window(options, cx, build, move |opened, cx| {
            let reveal = shown.borrow_mut().reveal.take();
            match opened {
                Ok(panel) => {
                    shown.borrow_mut().window = Slot::Open(panel);
                    if let Some(id) = reveal {
                        let _ = panel.update(cx, |p, _, cx| p.reveal(&id, cx));
                    }
                }
                Err(error) => {
                    shown.borrow_mut().window = Slot::Empty;
                    eprintln!("Opening Nervi panel: {error}");
                }
            }
        });
        *self.panel.borrow_mut() = Shown {
            window: Slot::Opening(opening),
            reveal: None,
        };
    }

    /// Show the row of `id`, now or once the panel has opened.
    fn reveal(&self, id: String, cx: &mut App) {
        let panel = self.panel.borrow().window.window();
        if let Some(panel) = panel {
            let _ = panel.update(cx, |p, _, cx| p.reveal(&id, cx));
        } else if matches!(self.panel.borrow().window, Slot::Opening(_)) {
            self.panel.borrow_mut().reveal = Some(id);
        }
    }

    fn open_notification(&mut self, id: String, cx: &mut App) {
        let snapshot = self.store.snapshot();
        let Some(job) = snapshot.jobs.iter().find(|job| job.id == id) else {
            self.show(false, cx);
            return;
        };
        let panel = self.panel.borrow().window.window();
        let open = panel.is_some_and(|handle| handle.update(cx, |_, _, _| ()).is_ok());
        let action =
            panel::perform_row_action(job, nervi_surface_core::action::RowAction::Open, cx);
        let commands = self.commands.clone();
        cx.spawn(async move |_| {
            let outcome = action.await;
            if !outcome.opened || open {
                let _ = commands.try_send(Event::Reveal {
                    id,
                    show: !outcome.opened,
                });
            }
        })
        .detach();
    }

    fn popup_options(&self, panel_size: (f32, f32), cx: &App) -> WindowOptions {
        let logical_size = size(px(panel_size.0), px(panel_size.1));
        let placement = self.tray.rect().and_then(|r| {
            let item = anchor::Rect::new(
                r.position.x.round() as i32,
                r.position.y.round() as i32,
                r.size.width as i32,
                r.size.height as i32,
            );
            let d = display_info::DisplayInfo::from_point(
                item.x + item.width / 2,
                item.y + item.height / 2,
            )
            .ok()?;
            let monitor = anchor::Rect::new(d.x, d.y, d.width as i32, d.height as i32);
            let (x, y) = anchor::place_scaled(item, monitor, panel_size, d.scale_factor);
            Some((
                gpui::DisplayId::new(d.raw_handle.0 as u64),
                Bounds::new(gpui::point(px(x), px(y)), logical_size),
            ))
        });
        let (display_id, bounds) = match placement {
            Some((display, bounds)) => (Some(display), bounds),
            None => (None, Bounds::centered(None, logical_size, cx)),
        };
        WindowOptions {
            display_id,
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            kind: gpui::WindowKind::PopUp,
            ..Default::default()
        }
    }

    fn show_menu(&mut self, cx: &mut App) {
        match self.menu.replace(Slot::Empty) {
            // Dropped, the request opens nothing.
            Slot::Opening(_) => return,
            Slot::Open(menu)
                if menu
                    .update(cx, |_, window, _| window.remove_window())
                    .is_ok() =>
            {
                return;
            }
            _ => {}
        }
        let options = self.popup_options(crate::tray_menu::SIZE, cx);
        let title = headline(&self.tooltip);
        let menu = self.menu.clone();
        let opening = open_window(
            options,
            cx,
            move |window, cx| cx.new(|cx| TrayMenu::new(title, window, cx)),
            move |opened, _| {
                let slot = opened.map(Slot::Open).unwrap_or_else(|error| {
                    eprintln!("Opening Nervi menu: {error}");
                    Slot::Empty
                });
                menu.replace(slot);
            },
        );
        self.menu.replace(Slot::Opening(opening));
    }

    fn paint_ribbon(&mut self, cx: &mut App, refresh: bool) {
        let prefs = *cx.global::<Preferences>();
        let motion =
            prefs.animations_enabled && (!prefs.respect_system_reduce_motion || !reduced_motion());
        let snapshot = self.store.snapshot();
        let visible = !prefs.hide_when_idle || snapshot.summary.total > 0;
        if self.visible != visible && self.tray.set_visible(visible).is_ok() {
            self.visible = visible;
        }
        let now = Instant::now();
        if refresh {
            self.ribbon.set_preferences(prefs, now);
            self.ribbon.replace(&snapshot, now, motion);
        }
        if !visible {
            self.frame = None;
            return;
        }
        let dark = panel::theme::is_dark(cx.window_appearance());
        if let Ok(icon) = self.ribbon.frame(now, dark, motion).icon() {
            let _ = self.tray.set_icon(Some(icon));
        }
        if motion && self.ribbon.needs_frame(now) && self.frame.is_none() {
            let tx = self.commands.clone();
            self.frame = Some(cx.spawn(async move |cx| {
                cx.background_executor().timer(FRAME_INTERVAL).await;
                let _ = tx.try_send(Event::RibbonFrame);
            }));
        }
    }

    fn update_tooltip(&mut self, cx: &mut App) {
        let text = tray_tooltip(
            &self.store.snapshot(),
            cx.global::<OfflineSince>().0,
            Instant::now(),
        );
        if text != self.tooltip && self.tray.set_tooltip(Some(&text)).is_ok() {
            let menu = self.menu.borrow().window();
            if let Some(menu) = menu {
                let _ = menu.update(cx, |menu, _, cx| menu.update_headline(headline(&text), cx));
            }
            self.tooltip = text;
        }
    }

    fn refresh(&mut self, cx: &mut App) {
        let snapshot = self.store.snapshot();
        let entering_offline = snapshot.offline && cx.global::<OfflineSince>().0.is_none();
        app::update_snapshot(cx, &snapshot);
        self.update_tooltip(cx);
        if entering_offline {
            let commands = self.commands.clone();
            cx.spawn(async move |cx| {
                cx.background_executor().timer(GRACE).await;
                let _ = commands.try_send(Event::Tooltip);
            })
            .detach();
        }
        self.paint_ribbon(cx, true);
        for event in self.store.drain_notifications() {
            let commands = self.commands.clone();
            let id = event.job_id;
            let delivered = tauri_winrt_notification::Toast::new(aumid::AUMID)
                .title(&event.title)
                .text1(&event.body)
                .sound(
                    event
                        .sound
                        .then_some(tauri_winrt_notification::Sound::Default),
                )
                .on_activated(move |_| {
                    let _ = commands.try_send(Event::Open(id.clone()));
                    Ok(())
                })
                .show()
                .is_ok();
            self.store.notification_result(event.id, delivered);
        }
        let panel = self.panel.borrow().window.window();
        if let Some(panel) = panel {
            let _ = panel.update(cx, |p, _, cx| p.replace_snapshot(snapshot, cx));
        }
    }
}

pub fn run() {
    let activation = std::env::args()
        .skip(1)
        .find_map(|value| instance::Activation::from_argument(&value))
        .unwrap_or(instance::Activation::Panel);
    let listener = match instance::claim(instance::LOCK_PORT) {
        Ok(instance::Claim::Owned(listener)) => listener,
        Ok(instance::Claim::Yield) => {
            let _ = activation.send(instance::LOCK_PORT);
            return;
        }
        Err(error) => {
            eprintln!("Nervi instance: {error}");
            return;
        }
    };
    let (commands, events) = async_channel::unbounded();
    gpui_platform::application()
        .with_assets(PanelIcons)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            let store = JobsStore::new();
            app::install(cx, store.clone(), commands.clone());
            let ribbon = Ribbon::new(Instant::now(), *cx.global::<Preferences>());
            let make_tray = || -> Result<TrayIcon, Box<dyn std::error::Error>> {
                let frame = ribbon.frame(
                    Instant::now(),
                    panel::theme::is_dark(cx.window_appearance()),
                    false,
                );
                Ok(TrayIconBuilder::new()
                    .with_tooltip("Nervi")
                    .with_icon(frame.icon()?)
                    .build()?)
            };
            let tray = match make_tray() {
                Ok(tray) => tray,
                Err(error) => {
                    eprintln!("Nervi tray: {error}");
                    cx.quit();
                    return;
                }
            };
            let click = commands.clone();
            TrayIconEvent::set_event_handler(Some(move |event| {
                if let TrayIconEvent::Click {
                    button,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    let event = match button {
                        MouseButton::Left => Event::Toggle,
                        MouseButton::Right => Event::Menu,
                        _ => return,
                    };
                    let _ = click.try_send(event);
                }
            }));
            let owner = commands.clone();
            std::thread::spawn(move || {
                if listener.set_nonblocking(false).is_ok() {
                    for socket in listener.incoming() {
                        let Ok(socket) = socket else {
                            continue;
                        };
                        let event = match instance::Activation::read(socket) {
                            instance::Activation::Panel => Event::Show,
                            instance::Activation::Settings => Event::Settings,
                        };
                        if owner.try_send(event).is_err() {
                            break;
                        }
                    }
                }
            });
            aumid::register(None);
            app::configure_notifications(cx);
            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_secs(30))
                        .await;
                    cx.update(|cx| app::configure_notifications(cx));
                }
            })
            .detach();
            let mut locator = HubLocator::new(
                FileProbe,
                PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()),
            );
            if let Ok(exe) = std::env::current_exe()
                && let Some(parent) = exe.parent()
            {
                locator = locator.with_first(parent);
            }
            let (wake, updates) = async_channel::bounded(1);
            store.clone().spawn_reader(
                locator,
                stream_path("windows"),
                Notifications::Deliver,
                move || {
                    let _ = wake.try_send(());
                },
            );
            let refresh = commands.clone();
            cx.spawn(async move |_| {
                while updates.recv().await.is_ok() {
                    if refresh.send(Event::Refresh).await.is_err() {
                        break;
                    }
                }
            })
            .detach();
            if activation == instance::Activation::Settings {
                let _ = commands.try_send(Event::Settings);
            } else if !std::env::args().any(|arg| arg == autostart::AUTOSTART_FLAG) {
                let _ = commands.try_send(Event::Show);
            }
            let mut surface = Surface {
                store,
                tray,
                ribbon,
                frame: None,
                visible: true,
                tooltip: String::new(),
                menu: Rc::new(RefCell::new(Slot::Empty)),
                panel: Rc::new(RefCell::new(Shown {
                    window: Slot::Empty,
                    reveal: None,
                })),
                commands,
            };
            cx.spawn(async move |cx| {
                while let Ok(event) = events.recv().await {
                    cx.update(|cx| match event {
                        Event::Menu => surface.show_menu(cx),
                        Event::RibbonFrame => {
                            surface.frame = None;
                            surface.paint_ribbon(cx, false);
                        }
                        Event::Tooltip => surface.update_tooltip(cx),
                        Event::Settings => crate::app::open_settings(cx),
                        Event::Show => surface.show(false, cx),
                        Event::Toggle if app::can_toggle(cx) => surface.show(true, cx),
                        Event::Toggle => (),
                        Event::Refresh => surface.refresh(cx),
                        Event::Open(id) => surface.open_notification(id, cx),
                        Event::Reveal { id, show } => {
                            if show {
                                surface.show(false, cx);
                            }
                            surface.reveal(id, cx);
                        }
                    });
                }
            })
            .detach();
        });
}

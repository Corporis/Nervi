mod panel;
use async_channel::Sender;
use gpui::{
    App, Bounds, QuitMode, TitlebarOptions, WindowBounds, WindowHandle, WindowOptions, prelude::*,
    px, size,
};
use nervi_surface_core::{
    action::RowAction,
    locate::{FileProbe, HubLocator},
    notify::NotificationPreferences,
    store::{JobsStore, Notifications},
    stream::stream_path,
    tooltip::{self, Offline},
};
use nervi_windows_surface::{
    flyout::anchor,
    platform::{aumid, autostart, instance, theme},
    settings::{Settings, settings_path},
    tray::{
        bands,
        icon::{self, IconSpec},
    },
};
use panel::Panel;
use std::path::PathBuf;
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem},
};

enum Event {
    Toggle,
    Show,
    Refresh,
    Group,
    Toasts,
    Sound,
    Startup,
    Open(String),
    Resize(f32, f32),
    Quit,
}

fn tray_icon(store: &JobsStore) -> Result<Icon, tray_icon::BadIcon> {
    let snapshot = store.snapshot();
    let spec = IconSpec {
        size: 32,
        bands: bands::stack(&snapshot.summary.tally()),
        offline: snapshot.offline,
        theme: theme::current(),
    };
    Icon::from_rgba(icon::render(&spec), 32, 32)
}

fn prefs(settings: &Settings) -> NotificationPreferences {
    NotificationPreferences {
        enabled: settings.toasts_enabled,
        sound: settings.toast_sound,
        ..Default::default()
    }
    .with_floor(settings.toast_floor)
}

struct Surface {
    store: JobsStore,
    settings: Settings,
    tray: TrayIcon,
    panel: Option<WindowHandle<Panel>>,
    commands: Sender<Event>,
}

impl Surface {
    fn show(&mut self, toggle: bool, cx: &mut App) {
        if let Some(panel) = self.panel {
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
        let panel_size = (self.settings.panel_width, self.settings.panel_height);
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
        let options = WindowOptions {
            display_id,
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Nervi".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        match cx.open_window(options, |window, cx| {
            cx.new(|cx| {
                let commands = self.commands.clone();
                cx.observe_window_bounds(window, |panel: &mut Panel, window, _| {
                    if !window.is_maximized() {
                        let s = window.bounds().size;
                        panel.panel_size = (s.width.into(), s.height.into());
                    }
                })
                .detach();
                cx.on_release(move |panel, _| {
                    let _ =
                        commands.try_send(Event::Resize(panel.panel_size.0, panel.panel_size.1));
                })
                .detach();
                Panel {
                    store: self.store.clone(),
                    settings: self.settings.clone(),
                    message: String::new(),
                    expanded: None,
                    panel_size,
                }
            })
        }) {
            Ok(panel) => self.panel = Some(panel),
            Err(error) => eprintln!("Opening Nervi panel: {error}"),
        }
    }

    fn refresh(&mut self, cx: &mut App) {
        let snapshot = self.store.snapshot();
        let offline = if snapshot.offline {
            Offline::HubDown
        } else {
            Offline::No
        };
        let _ = self.tray.set_tooltip(Some(tooltip::render(
            snapshot.summary.total,
            snapshot.jobs.first(),
            offline,
        )));
        if let Ok(icon) = tray_icon(&self.store) {
            let _ = self.tray.set_icon(Some(icon));
        }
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
        if let Some(panel) = self.panel {
            let _ = panel.update(cx, |p, _, cx| {
                p.settings = self.settings.clone();
                cx.notify();
            });
        }
    }
}

pub fn run() {
    let listener = match instance::claim(instance::LOCK_PORT) {
        Ok(instance::Claim::Owned(listener)) => listener,
        Ok(instance::Claim::Yield) => {
            let _ = instance::activate(instance::LOCK_PORT);
            return;
        }
        Err(error) => {
            eprintln!("Nervi instance: {error}");
            return;
        }
    };
    let (commands, events) = async_channel::unbounded();
    gpui_platform::application()
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            let store = JobsStore::new();
            let mut settings = Settings::load(&settings_path());
            settings.autostart = autostart::is_enabled();
            let menu = Menu::new();
            let startup = CheckMenuItem::with_id(
                "startup",
                "Start with Windows",
                true,
                settings.autostart,
                None,
            );
            let toasts = CheckMenuItem::with_id(
                "toasts",
                "Notifications",
                true,
                settings.toasts_enabled,
                None,
            );
            let sound = CheckMenuItem::with_id(
                "sound",
                "Notification sound",
                true,
                settings.toast_sound,
                None,
            );
            let make_tray = || -> Result<TrayIcon, Box<dyn std::error::Error>> {
                menu.append(&MenuItem::with_id("show", "Show jobs", true, None))?;
                menu.append(&MenuItem::with_id("group", "Cycle grouping", true, None))?;
                menu.append_items(&[
                    &toasts,
                    &sound,
                    &startup,
                    &MenuItem::with_id("quit", "Quit Nervi", true, None),
                ])?;
                Ok(TrayIconBuilder::new()
                    .with_tooltip("Nervi")
                    .with_icon(tray_icon(&store)?)
                    .with_menu(Box::new(menu))
                    .with_menu_on_left_click(false)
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
                if matches!(
                    event,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                ) {
                    let _ = click.try_send(Event::Toggle);
                }
            }));
            let menus = commands.clone();
            MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
                let event = match event.id().as_ref() {
                    "show" => Event::Show,
                    "group" => Event::Group,
                    "toasts" => Event::Toasts,
                    "sound" => Event::Sound,
                    "startup" => Event::Startup,
                    "quit" => Event::Quit,
                    _ => return,
                };
                let _ = menus.try_send(event);
            }));
            let owner = commands.clone();
            std::thread::spawn(move || {
                if listener.set_nonblocking(false).is_ok() {
                    for socket in listener.incoming() {
                        if socket.is_err() || owner.try_send(Event::Show).is_err() {
                            break;
                        }
                    }
                }
            });
            aumid::register(None);
            store.configure_notifications(prefs(&settings));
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
            if !std::env::args().any(|arg| arg == autostart::AUTOSTART_FLAG) {
                let _ = commands.try_send(Event::Show);
            }
            let mut surface = Surface {
                store,
                settings,
                tray,
                panel: None,
                commands,
            };
            cx.spawn(async move |cx| {
                while let Ok(event) = events.recv().await {
                    cx.update(|cx| match event {
                        Event::Quit => cx.quit(),
                        Event::Show => surface.show(false, cx),
                        Event::Toggle => surface.show(true, cx),
                        Event::Refresh => surface.refresh(cx),
                        Event::Open(id) => {
                            surface.show(false, cx);
                            if let Some(panel) = surface.panel {
                                let _ =
                                    panel.update(cx, |p, w, cx| p.act(&id, RowAction::Open, w, cx));
                            }
                        }
                        setting => {
                            match setting {
                                Event::Resize(w, h) => surface.settings.set_panel_size(w, h),
                                Event::Group => {
                                    surface.settings.group_mode = surface.settings.group_mode.next()
                                }
                                Event::Toasts => {
                                    surface.settings.toasts_enabled = toasts.is_checked()
                                }
                                Event::Sound => surface.settings.toast_sound = sound.is_checked(),
                                Event::Startup => {
                                    surface.settings.autostart =
                                        autostart::set(startup.is_checked());
                                    startup.set_checked(surface.settings.autostart);
                                }
                                _ => unreachable!(),
                            }
                            if let Err(error) = surface.settings.save(&settings_path()) {
                                eprintln!("Saving Nervi preferences: {error}");
                            }
                            surface
                                .store
                                .configure_notifications(prefs(&surface.settings));
                            surface.refresh(cx);
                        }
                    });
                }
            })
            .detach();
        });
}

//! The panel's global shortcut, ⌃⌥N, when Settings turns it on.
//!
//! Off by default: a system-wide key belongs to the user, and another app
//! may already hold it. Registration fails loudly in Settings, not silently.

use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};
use gpui::{App, Global};

/// How Settings and the menu name the shortcut.
#[cfg(target_os = "macos")]
pub(crate) const TITLE: &str = "⌃⌥N";
#[cfg(windows)]
pub(crate) const TITLE: &str = "Ctrl+Alt+N";

struct Shortcut {
    manager: GlobalHotKeyManager,
    hotkey: HotKey,
    registered: bool,
    /// Why the last registration failed, for Settings.
    error: Option<String>,
}

impl Global for Shortcut {}

/// Create the manager and send every press to `pressed`. Nothing is
/// registered until [`apply`] is told to.
pub(crate) fn install(cx: &mut App, pressed: impl Fn() + Send + Sync + 'static) {
    let manager = match GlobalHotKeyManager::new() {
        Ok(manager) => manager,
        Err(error) => {
            tracing::error!(%error, "no global shortcut on this Mac");
            return;
        }
    };
    let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyN);
    let id = hotkey.id();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.id() == id && event.state() == HotKeyState::Pressed {
            pressed();
        }
    }));
    cx.set_global(Shortcut {
        manager,
        hotkey,
        registered: false,
        error: None,
    });
}

/// Register the shortcut when `on`, release it when not.
pub(crate) fn apply(cx: &mut App, on: bool) {
    let Some(shortcut) = cx.try_global::<Shortcut>() else {
        return;
    };
    if shortcut.registered == on {
        return;
    }
    let result = if on {
        shortcut.manager.register(shortcut.hotkey)
    } else {
        shortcut.manager.unregister(shortcut.hotkey)
    };
    let shortcut = cx.global_mut::<Shortcut>();
    match result {
        Ok(()) => {
            shortcut.registered = on;
            shortcut.error = None;
        }
        Err(error) => {
            tracing::error!(%error, on, "cannot change the global shortcut");
            shortcut.error = Some(error.to_string());
        }
    }
}

/// Why the shortcut could not be registered, if it could not.
pub(crate) fn error(cx: &App) -> Option<String> {
    cx.try_global::<Shortcut>()?.error.clone()
}

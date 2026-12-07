#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod app;
#[cfg(windows)]
mod clock;
#[cfg(windows)]
#[path = "../../nervi-macos-surface/src/keep_awake/mod.rs"]
mod keep_awake;
#[cfg(windows)]
mod login_item;
#[cfg(windows)]
mod notifications;
#[cfg(windows)]
#[path = "../../nervi-macos-surface/src/panel/mod.rs"]
mod panel;
#[cfg(windows)]
#[path = "../../nervi-macos-surface/src/panel_icons.rs"]
mod panel_icons;
#[cfg(windows)]
#[path = "../../nervi-macos-surface/src/preferences.rs"]
mod preferences;
#[cfg(windows)]
#[path = "../../nervi-macos-surface/src/ribbon.rs"]
mod ribbon;
#[cfg(windows)]
#[path = "../../nervi-macos-surface/src/settings/mod.rs"]
mod settings;
#[cfg(windows)]
mod settings_blob;
#[cfg(windows)]
#[path = "../../nervi-macos-surface/src/shortcut.rs"]
mod shortcut;
#[cfg(all(windows, feature = "snapshot"))]
#[path = "../../nervi-macos-surface/src/snapshot.rs"]
mod snapshot;
#[cfg(windows)]
mod surface;
#[cfg(windows)]
#[path = "../../nervi-macos-surface/src/tray_menu.rs"]
mod tray_menu;

fn main() {
    #[cfg(all(windows, feature = "snapshot"))]
    if let Some(out) = std::env::var_os(snapshot::DIR) {
        return snapshot::draw(out.into());
    }
    #[cfg(windows)]
    surface::run();
}

#[cfg(target_os = "macos")]
mod actions;
#[cfg(target_os = "macos")]
mod activity;
#[cfg(target_os = "macos")]
mod anchor;
#[cfg(target_os = "macos")]
mod app;
#[cfg(target_os = "macos")]
mod keep_awake;
#[cfg(target_os = "macos")]
mod login_item;
#[cfg(target_os = "macos")]
mod notifications;
#[cfg(target_os = "macos")]
mod observers;
#[cfg(target_os = "macos")]
mod panel;
#[cfg(target_os = "macos")]
mod panel_icons;
#[cfg(target_os = "macos")]
mod preferences;
#[cfg(target_os = "macos")]
mod ribbon;
#[cfg(target_os = "macos")]
mod settings;
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod settings_blob;
#[cfg(target_os = "macos")]
mod settings_watch;
#[cfg(target_os = "macos")]
mod shortcut;
#[cfg(all(target_os = "macos", feature = "snapshot"))]
mod snapshot;
#[cfg(target_os = "macos")]
mod terminal_tab;
#[cfg(target_os = "macos")]
mod tray_menu;
fn main() {
    #[cfg(all(target_os = "macos", feature = "snapshot"))]
    if let Some(out) = std::env::var_os(snapshot::DIR) {
        snapshot::draw(out.into());
        return;
    }

    #[cfg(target_os = "macos")]
    app::run();

    #[cfg(not(target_os = "macos"))]
    {
        eprintln!("Nervi requires macOS.");
        std::process::exit(1);
    }
}

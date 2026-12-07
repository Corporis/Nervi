#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod surface;
fn main() {
    #[cfg(windows)]
    surface::run();
}

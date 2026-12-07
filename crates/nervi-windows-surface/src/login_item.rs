use nervi_windows_surface::platform::autostart;
pub(crate) enum Item {
    App,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoginItem {
    Off,
    On,
    NeedsApproval,
    Unavailable,
}
impl LoginItem {
    pub(crate) fn wanted(self) -> bool {
        matches!(self, Self::On | Self::NeedsApproval)
    }
}
pub(crate) fn status(_: Item) -> LoginItem {
    #[cfg(feature = "snapshot")]
    if crate::snapshot::drawing() {
        return LoginItem::Off;
    }
    if !autostart::is_enabled() {
        return LoginItem::Off;
    }
    let approved = windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run")
        .and_then(|key| key.get_value(autostart::ENTRY));
    if approved.is_ok_and(|value| matches!(value.as_ref().first(), Some(3 | 7))) {
        LoginItem::NeedsApproval
    } else {
        LoginItem::On
    }
}
pub(crate) fn set(_: Item, on: bool) -> Result<(), String> {
    if autostart::set(on) == on {
        Ok(())
    } else {
        Err("Windows could not update the startup entry.".into())
    }
}
pub(crate) fn open_login_items() {
    let _ = opener::open("ms-settings:startupapps");
}

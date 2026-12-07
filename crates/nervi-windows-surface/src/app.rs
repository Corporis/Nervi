use crate::{
    panel::{
        self,
        connection::{OfflineSince, offline_since},
    },
    preferences::Preferences,
    surface::Event,
};
use async_channel::Sender;
use gpui::{App, Global};
use nervi_surface_core::{
    action::{self, Clipboard, RowAction, ShellOpener},
    frame::JobView,
    open::Reach,
    store::{JobsSnapshot, JobsStore},
};
use std::{path::Path, sync::Arc, time::Instant};

struct Host {
    store: JobsStore,
    commands: Sender<Event>,
    offline: bool,
    dismissed: Option<Instant>,
}
impl Global for Host {}

pub(crate) fn install(cx: &mut App, store: JobsStore, commands: Sender<Event>) {
    let mut prefs = Preferences::load();
    if crate::settings_blob::read().is_none() {
        let path = nervi_windows_surface::settings::settings_path();
        if path.is_file() {
            let legacy = nervi_windows_surface::settings::Settings::load(&path);
            prefs.panel_width = legacy.panel_width;
            prefs.panel_height = legacy.panel_height;
            use crate::preferences::GroupMode;
            use nervi_windows_surface::settings::GroupMode as Old;
            prefs.panel_group_mode = match legacy.group_mode {
                Old::Machine => GroupMode::Machine,
                Old::Priority => GroupMode::Priority,
                Old::Status => GroupMode::Status,
            };
            prefs.save_changes(Preferences::default());
            crate::settings_blob::merge([
                (
                    "notificationsPaused",
                    serde_json::json!(!legacy.toasts_enabled),
                ),
                (
                    "notificationSoundEnabled",
                    serde_json::json!(legacy.toast_sound),
                ),
                ("toastFloor", serde_json::json!(legacy.toast_floor)),
            ]);
        }
    }
    crate::settings_blob::sync_companion();
    cx.set_global(prefs);
    cx.set_global(OfflineSince(None));
    let shortcut_commands = commands.clone();
    cx.set_global(Host {
        store,
        commands,
        offline: false,
        dismissed: None,
    });
    panel::theme::environment_changed(cx);
    panel::install_row_actions(cx, Desktop);
    crate::shortcut::install(cx, move || {
        let _ = shortcut_commands.try_send(Event::Toggle);
    });
    crate::shortcut::apply(cx, prefs.panel_shortcut_enabled);
    crate::keep_awake::install(cx);
    crate::keep_awake::update(cx);
}
pub(crate) fn update_snapshot(cx: &mut App, snapshot: &JobsSnapshot) {
    let since = offline_since(
        cx.global::<OfflineSince>().0,
        cx.global::<Host>().offline,
        snapshot,
        Instant::now(),
    );
    cx.set_global(OfflineSince(since));
    cx.global_mut::<Host>().offline = snapshot.offline;
    crate::keep_awake::update(cx);
    crate::settings::snapshot_changed(cx);
}
pub(crate) fn update_preferences(cx: &mut App, f: impl FnOnce(&mut Preferences)) {
    let previous = *cx.global::<Preferences>();
    let mut prefs = previous;
    f(&mut prefs);
    let prefs = prefs.clamped();
    if prefs != previous {
        prefs.save_changes(previous);
        settings_changed(cx);
    }
}
pub(crate) fn panel_dismissed(cx: &mut App) {
    cx.global_mut::<Host>().dismissed = Some(Instant::now());
}
pub(crate) fn can_toggle(cx: &App) -> bool {
    nervi_surface_core::panel::can_reopen(cx.global::<Host>().dismissed, Instant::now())
}
pub(crate) fn retry_hub(cx: &App) {
    cx.global::<Host>().store.retry_now();
}
pub(crate) fn snapshot(cx: &App) -> Arc<JobsSnapshot> {
    #[cfg(feature = "snapshot")]
    if let Some(sample) = crate::snapshot::jobs(cx) {
        return sample;
    }
    cx.global::<Host>().store.snapshot()
}
pub(crate) fn show_settings(cx: &mut App) {
    let _ = cx.global::<Host>().commands.try_send(Event::Settings);
}
pub(crate) fn show_panel(cx: &mut App) {
    let _ = cx.global::<Host>().commands.try_send(Event::Show);
}
pub(crate) fn open_settings(cx: &mut App) {
    crate::settings::show(cx);
}

pub(crate) struct Desktop;
impl ShellOpener for Desktop {
    fn open_url(&self, url: &str) -> bool {
        opener::open(url).is_ok()
    }
    fn open_path(&self, path: &Path) -> bool {
        if path.is_dir() {
            opener::open(path).is_ok()
        } else {
            path.is_file() && opener::reveal(path).is_ok()
        }
    }
    fn reach(&self) -> Reach {
        Reach {
            terminal_tabs: false,
            ssh_urls: true,
        }
    }
}
impl Clipboard for Desktop {
    fn set_text(&mut self, text: &str) -> bool {
        clipboard_win::set_clipboard_string(text).is_ok()
    }
}
impl panel::RowActions for Desktop {
    fn reach(&self) -> Reach {
        ShellOpener::reach(self)
    }
    fn perform(&self, job: &JobView, action: RowAction) -> action::Outcome {
        action::perform(job, action, self, &mut Desktop)
    }
}

pub(crate) fn settings_changed(cx: &mut App) {
    let prefs = Preferences::load();
    cx.set_global(prefs);
    crate::shortcut::apply(cx, prefs.panel_shortcut_enabled);
    crate::keep_awake::update(cx);
    configure_notifications(cx);
    let _ = cx.global::<Host>().commands.try_send(Event::Refresh);
    crate::settings::reload(cx);
}
pub(crate) fn configure_notifications(cx: &App) {
    cx.global::<Host>()
        .store
        .configure_notifications(crate::notifications::preferences(cx));
}

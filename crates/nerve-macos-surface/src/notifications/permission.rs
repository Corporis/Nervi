//! Asking for notification permission, as `NotificationService.swift` does.
//!
//! A menu bar app only gets the system dialog while it is briefly a regular
//! app. After a denial macOS will not ask again, so the first launch that
//! finds one offers System Settings instead — once; the preview remembers
//! that in its own defaults, never in the shared blob.

use gpui::{ActivationPolicy, App, AsyncApp};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSWorkspace};
use objc2_foundation::{NSBundle, NSString, NSURL, NSUserDefaults};

use super::{Authorization, Notifier};

/// The preview's own record that it has explained permission once.
const EXPLAINED_KEY: &str = "nerve.gpui.notificationPermissionExplained";
const ALERT_TITLE: &str = "Allow notifications";
const ALERT_TEXT: &str = "Nerve banners you when an agent needs you, fails, or finishes a long task. Turn on notifications for Nerve GPUI in System Settings.";
const OPEN_SETTINGS: &str = "Open System Settings";
const NOT_NOW: &str = "Not Now";
/// The Notifications pane for this app, newest spelling first; `{id}` is the
/// bundle identifier.
const SETTINGS_URLS: [&str; 3] = [
    "x-apple.systempreferences:com.apple.Notifications-Settings.extension?id={id}",
    "x-apple.systempreferences:com.apple.preference.notifications?id={id}",
    "x-apple.systempreferences:com.apple.Notifications-Settings.extension",
];

/// The launch-time step for the permission the center reported.
pub(super) fn explain(cx: &mut App, authorization: Authorization) {
    match authorization {
        Authorization::NotDetermined => {
            become_regular(cx);
            cx.global::<Notifier>().center.request_authorization();
            mark_explained();
        }
        Authorization::Denied if !explained() => {
            mark_explained();
            become_regular(cx);
            cx.spawn(async move |cx: &mut AsyncApp| {
                // Outside `update`: the alert runs a nested event loop.
                if ask_to_open_settings() {
                    open_settings();
                }
                cx.update(finish_prompt);
            })
            .detach();
        }
        Authorization::Denied | Authorization::Allowed => {}
    }
}

/// Back to a menu bar app once the dialog is gone.
pub(super) fn finish_prompt(cx: &mut App) {
    cx.set_activation_policy(ActivationPolicy::Accessory);
}

fn become_regular(cx: &mut App) {
    cx.set_activation_policy(ActivationPolicy::Regular);
    cx.activate(true);
}

fn ask_to_open_settings() -> bool {
    let Some(marker) = MainThreadMarker::new() else {
        tracing::error!("the permission alert must run on the main thread");
        return false;
    };
    let alert = NSAlert::new(marker);
    alert.setMessageText(&NSString::from_str(ALERT_TITLE));
    alert.setInformativeText(&NSString::from_str(ALERT_TEXT));
    alert.addButtonWithTitle(&NSString::from_str(OPEN_SETTINGS));
    alert.addButtonWithTitle(&NSString::from_str(NOT_NOW));
    alert.runModal() == NSAlertFirstButtonReturn
}

fn open_settings() {
    let id = NSBundle::mainBundle()
        .bundleIdentifier()
        .map(|id| id.to_string())
        .unwrap_or_default();
    let workspace = NSWorkspace::sharedWorkspace();
    let opened = SETTINGS_URLS.iter().any(|template| {
        NSURL::URLWithString(&NSString::from_str(&template.replace("{id}", &id)))
            .is_some_and(|url| workspace.openURL(&url))
    });
    if !opened {
        tracing::error!("cannot open the Notifications settings");
    }
}

fn explained() -> bool {
    NSUserDefaults::standardUserDefaults().boolForKey(&NSString::from_str(EXPLAINED_KEY))
}

fn mark_explained() {
    NSUserDefaults::standardUserDefaults().setBool_forKey(true, &NSString::from_str(EXPLAINED_KEY));
}

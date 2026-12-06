//! A closed lid, held awake by the root helper `nerve-awake-helper`.
//!
//! The helper is a LaunchDaemon in the bundle, registered through
//! `SMAppService` and allowed once by the user in System Settings → General →
//! Login Items. Nerve hands it a short lease (`nerve_platform::awake`) while
//! it wants the lid held, and lets the lease lapse when it does not. While
//! the lease is out, closing the lid plays the chosen sound: the Mac stays
//! awake. No sound means it sleeps.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui::{ActivationPolicy, App, AsyncApp, Task};
use nerve_platform::awake::{LEASE_DIR, LEASE_PATH, LEASE_SECS, lease_text};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSSound};
use objc2_foundation::NSString;
use serde_json::Value;

use crate::login_item::{self, Item, LoginItem};
use crate::preferences::{LidSound, Preferences};
use crate::settings_blob;

/// The helper's plist in `Contents/Library/LaunchDaemons`.
pub(crate) const HELPER: Item = Item::Daemon("app.nerve.Nerve.awake.plist");
/// A lease is rewritten once it has less than this left.
const RENEW_BEFORE_SECS: i64 = LEASE_SECS - 20;
/// How often the lid is looked at while a lease is out.
const LID_POLL: Duration = Duration::from_secs(1);
/// The blob field recording that the user was asked once.
const ASKED_KEY: &str = "hasAskedLidClosed";
const ALERT_TITLE: &str = "Keep your Mac awake with the lid closed?";
const ALERT_TEXT: &str = "While an agent works, Nerve can keep this Mac awake with its lid closed, on battery too, and let it sleep when the work is done. A sound plays when you close the lid and the Mac stays awake.\n\nThis needs a small helper that you allow once in System Settings → General → Login Items. You can change this later in Settings → General → Sleep.";
const ALLOW: &str = "Allow…";
const NOT_NOW: &str = "Not Now";

/// The lease Nerve has out.
#[derive(Default)]
pub(super) struct Lid {
    /// Unix seconds the written lease runs to; 0 when none is out.
    until: i64,
}

impl Lid {
    /// Hand out, renew or withdraw the lease for whether a closed lid
    /// should stay awake now.
    pub(super) fn set(&mut self, wanted: bool) {
        let now = unix_now();
        if !wanted {
            if self.until != 0 {
                withdraw();
                self.until = 0;
            }
            return;
        }
        if self.until - now < RENEW_BEFORE_SECS {
            match write(now + LEASE_SECS) {
                Ok(()) => self.until = now + LEASE_SECS,
                Err(error) => tracing::error!(%error, "cannot hand the helper its lease"),
            }
        }
    }
}

/// Whether the helper may hold a closed lid now: the user wants it and
/// macOS lets it run.
pub(crate) fn ready(prefs: &Preferences) -> bool {
    prefs.keep_awake_lid_closed && login_item::status(HELPER) == LoginItem::On
}

/// Register or unregister the helper; macOS asks the user to allow it.
pub(crate) fn enable(on: bool) -> Result<(), String> {
    login_item::set(HELPER, on)?;
    if on && login_item::status(HELPER) == LoginItem::NeedsApproval {
        login_item::open_login_items();
    }
    Ok(())
}

/// Ask once, on the first run that gets this far, whether a closed lid
/// should stay awake; `true` when the question shows now. Only Nerve.app
/// can carry the helper.
pub(crate) fn ask_once(cx: &mut App) -> bool {
    if asked() || login_item::status(HELPER) == LoginItem::Unavailable {
        return false;
    }
    settings_blob::merge([(ASKED_KEY, Value::Bool(true))]);
    cx.set_activation_policy(ActivationPolicy::Regular);
    cx.activate(true);
    cx.spawn(async move |cx: &mut AsyncApp| {
        // Outside `update`: the alert runs a nested event loop.
        let allowed = ask();
        cx.update(|cx| {
            cx.set_activation_policy(ActivationPolicy::Accessory);
            if allowed {
                settings_blob::merge([("keepAwakeLidClosed", Value::Bool(true))]);
                if let Err(error) = enable(true) {
                    tracing::error!(%error, "cannot register the closed-lid helper");
                }
                crate::app::settings_changed(cx);
            }
        });
    })
    .detach();
    true
}

fn asked() -> bool {
    settings_blob::read()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|blob| blob.get(ASKED_KEY)?.as_bool())
        .unwrap_or(false)
}

fn ask() -> bool {
    let Some(marker) = MainThreadMarker::new() else {
        tracing::error!("the closed-lid question must run on the main thread");
        return false;
    };
    let alert = NSAlert::new(marker);
    alert.setMessageText(&NSString::from_str(ALERT_TITLE));
    alert.setInformativeText(&NSString::from_str(ALERT_TEXT));
    alert.addButtonWithTitle(&NSString::from_str(ALLOW));
    alert.addButtonWithTitle(&NSString::from_str(NOT_NOW));
    alert.runModal() == NSAlertFirstButtonReturn
}

fn write(until: i64) -> std::io::Result<()> {
    std::fs::create_dir_all(LEASE_DIR)?;
    // Written whole beside it and renamed, so the helper never reads half.
    let staged = format!("{LEASE_PATH}.new");
    std::fs::write(&staged, lease_text(until))?;
    std::fs::rename(staged, LEASE_PATH)
}

fn withdraw() {
    if let Err(error) = std::fs::remove_file(LEASE_PATH)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::error!(%error, "cannot withdraw the helper's lease");
    }
}

/// Play the chosen sound each time the lid shuts; dropped when the lease is
/// withdrawn.
pub(super) fn watch(cx: &mut App) -> Task<()> {
    cx.spawn(async move |cx: &mut AsyncApp| {
        let mut was_closed = super::clamshell::closed();
        loop {
            cx.background_executor().timer(LID_POLL).await;
            let closed = super::clamshell::closed();
            if closed && !was_closed {
                let sound = cx.update(|cx| cx.global::<Preferences>().keep_awake_lid_sound);
                play(sound);
            }
            was_closed = closed;
        }
    })
}

fn play(sound: LidSound) {
    let Some(name) = sound.sound() else {
        return;
    };
    match NSSound::soundNamed(&NSString::from_str(name)) {
        Some(sound) => {
            sound.play();
        }
        None => tracing::warn!(name, "no such system sound"),
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

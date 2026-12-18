//! System appearance and Reduce Motion, observed app-wide.
//!
//! GPUI only reports appearance per window, and the ribbon is drawn without
//! one, so an idle ribbon would keep its old colours until something else
//! repainted it. These observers wake the app instead.
#![allow(unsafe_code)]

use std::ptr::NonNull;

use async_channel::{Sender, TrySendError};
use block2::RcBlock;
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::{NSWorkspace, NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification};
use objc2_foundation::{
    NSDistributedNotificationCenter, NSNotification, NSNotificationCenter, NSObjectProtocol,
    NSOperationQueue, NSString,
};

/// Posted system-wide when Light/Dark (or Auto) switches.
const THEME_CHANGED: &str = "AppleInterfaceThemeChangedNotification";
/// Posted system-wide when the accent or highlight colour changes.
const COLORS_CHANGED: &str = "AppleColorPreferencesChangedNotification";

/// The registrations; dropping it would leave the centers' copies running,
/// so it lives as long as the app.
pub(crate) struct Observers {
    _tokens: [Retained<ProtocolObject<dyn NSObjectProtocol>>; 3],
}

impl gpui::Global for Observers {}

/// Send `()` on `wake` whenever appearance, the accent colour or the
/// accessibility display options change. A full channel already has a wake queued.
pub(crate) fn observe(wake: Sender<()>) -> Observers {
    let block = RcBlock::new(move |_: NonNull<NSNotification>| {
        if let Err(TrySendError::Closed(())) = wake.try_send(()) {
            tracing::debug!("appearance changed after the app loop ended");
        }
    });
    let theme = NSString::from_str(THEME_CHANGED);
    let colors = NSString::from_str(COLORS_CHANGED);
    let distributed = NSDistributedNotificationCenter::defaultCenter();
    let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: the static is a valid notification name for the process' life.
    let accessibility = unsafe { NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification };
    Observers {
        _tokens: [
            add(&distributed, &theme, &block),
            add(&distributed, &colors, &block),
            add(&workspace, accessibility, &block),
        ],
    }
}

/// Run `block` on the main queue whenever `center` posts `name`.
pub(crate) fn add(
    center: &NSNotificationCenter,
    name: &NSString,
    block: &RcBlock<dyn Fn(NonNull<NSNotification>)>,
) -> Retained<ProtocolObject<dyn NSObjectProtocol>> {
    let main = NSOperationQueue::mainQueue();
    // SAFETY: the block only sends on a thread-safe channel, so it is
    // sendable, and it runs on the main queue.
    unsafe {
        center.addObserverForName_object_queue_usingBlock(Some(name), None, Some(&main), block)
    }
}

//! The shared AppKit color panel, bound to one status while Settings owns it.
#![allow(unsafe_code)]

use std::ptr::NonNull;

use block2::RcBlock;
use gpui::{Context, Task};
use nervi_surface_core::{palette::Rgb, status::StatusClass};
use objc2::{MainThreadMarker, rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::{NSColor, NSColorPanel, NSColorPanelColorDidChangeNotification, NSColorSpace};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSObjectProtocol, NSOperationQueue, NSString,
};

use super::SettingsWindow;

pub(super) struct ColorPicker {
    pub(super) class: StatusClass,
    panel: Retained<NSColorPanel>,
    observer: Retained<ProtocolObject<dyn NSObjectProtocol>>,
    _changes: Task<()>,
}

impl ColorPicker {
    pub(super) fn open(class: StatusClass, color: Rgb, cx: &mut Context<SettingsWindow>) -> Self {
        let main = MainThreadMarker::new().expect("Settings runs on the main thread");
        let panel = NSColorPanel::sharedColorPanel(main);
        panel.setShowsAlpha(false);
        panel.setContinuous(false);
        panel.setTitle(&NSString::from_str(&format!("{} Color", class.title())));
        panel.setColor(&NSColor::colorWithSRGBRed_green_blue_alpha(
            f64::from(color.r) / 255.,
            f64::from(color.g) / 255.,
            f64::from(color.b) / 255.,
            1.,
        ));

        let (send, receive) = async_channel::unbounded();
        let changed = RcBlock::new(move |_: NonNull<NSNotification>| {
            let main = MainThreadMarker::new().expect("Color changes arrive on the main queue");
            let color = NSColorPanel::sharedColorPanel(main).color();
            if let Some(rgb) = color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()) {
                let byte = |v: f64| (v.clamp(0., 1.) * 255.).round() as u8;
                let _ = send.try_send(Rgb::new(
                    byte(rgb.redComponent()),
                    byte(rgb.greenComponent()),
                    byte(rgb.blueComponent()),
                ));
            }
        });
        // SAFETY: AppKit posts this notification for the shared panel. The block
        // runs on the main queue, and the token is removed before releasing the panel.
        let observer = unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(NSColorPanelColorDidChangeNotification),
                Some(&panel),
                Some(&NSOperationQueue::mainQueue()),
                &changed,
            )
        };
        let changes = cx.spawn(async move |this, cx| {
            while let Ok(rgb) = receive.recv().await {
                if this
                    .update(cx, |_, cx| SettingsWindow::save_color(class, rgb, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        panel.makeKeyAndOrderFront(None);
        Self {
            class,
            panel,
            observer,
            _changes: changes,
        }
    }
}

impl Drop for ColorPicker {
    fn drop(&mut self) {
        // SAFETY: this is the observer token returned by the same notification center.
        unsafe { NSNotificationCenter::defaultCenter().removeObserver((*self.observer).as_ref()) };
        self.panel.orderOut(None);
    }
}

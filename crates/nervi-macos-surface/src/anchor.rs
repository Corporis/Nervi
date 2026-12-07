//! Where the panel opens: under the status item that was clicked.

use gpui::{Bounds, DisplayId, Pixels, point, px, size};
use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;
use objc2_foundation::{NSNumber, NSPoint, NSRect, NSSize, NSString};
use tray_icon::{Rect, TrayIcon};

use crate::panel::COMPACT_START_HEIGHT;
use crate::preferences::Preferences;

/// The gap between the menu bar item and the panel's top edge.
const ITEM_GAP: f64 = 5.;

#[derive(Clone, Copy)]
struct Screen {
    id: u64,
    frame: NSRect,
    visible: NSRect,
    scale: f64,
}

/// How tall a panel opens before it has measured its rows: as tall as the
/// last fitted panel, so it does not open short and then grow.
pub(crate) fn initial_height(prefs: Preferences, last_fit: Option<f32>) -> f32 {
    if prefs.fit_panel {
        last_fit
            .unwrap_or(COMPACT_START_HEIGHT)
            .min(prefs.panel_height)
    } else {
        prefs.panel_height
    }
}

/// The display and bounds for a panel under the clicked (or own) status item.
pub(crate) fn tray_anchor(
    tray: &TrayIcon,
    clicked: Option<Rect>,
    height: f32,
    prefs: Preferences,
) -> Option<(DisplayId, Bounds<Pixels>)> {
    popup_anchor(tray, clicked, prefs.panel_width, height)
}

pub(crate) fn popup_anchor(
    tray: &TrayIcon,
    clicked: Option<Rect>,
    width: f32,
    height: f32,
) -> Option<(DisplayId, Bounds<Pixels>)> {
    let marker = MainThreadMarker::new()?;
    // The primary display comes first.
    let screens: Vec<_> = NSScreen::screens(marker)
        .iter()
        .filter_map(|screen| {
            Some(Screen {
                id: screen_id(&screen)?,
                frame: screen.frame(),
                visible: screen.visibleFrame(),
                scale: screen.backingScaleFactor(),
            })
        })
        .collect();
    let (screen, item) = clicked
        .and_then(|rect| clicked_item(rect, &screens))
        .or_else(|| {
            // Opened without a click: the status item's own window.
            let window = tray.ns_status_item()?.button(marker)?.window()?;
            let id = screen_id(&*window.screen()?)?;
            let screen = screens.iter().find(|screen| screen.id == id)?;
            let item = window.frame();
            placed(item, screen).then_some((*screen, item))
        })?;
    Some((
        DisplayId::new(screen.id),
        panel_bounds(item, screen, height, width),
    ))
}

/// Whether the status item has its place in the menu bar yet. Just after
/// launch its window is an empty rect at the screen's bottom-left corner,
/// and a panel under it would open off the bottom of the screen.
fn placed(item: NSRect, screen: &Screen) -> bool {
    let middle = screen.frame.origin.y + screen.frame.size.height / 2.;
    item.size.width > 0. && item.size.height > 0. && item.origin.y > middle
}

fn screen_id(screen: &NSScreen) -> Option<u64> {
    Some(
        screen
            .deviceDescription()
            .objectForKey(&NSString::from_str("NSScreenNumber"))?
            .downcast::<NSNumber>()
            .ok()?
            .unsignedLongLongValue(),
    )
}

/// The display a click landed on, and the clicked item's AppKit frame.
///
/// tray-icon reports the item in pixels of its own display, measured down
/// from the top of the primary one.
fn clicked_item(rect: Rect, screens: &[Screen]) -> Option<(Screen, NSRect)> {
    let primary_height = screens.first()?.frame.size.height;
    screens.iter().find_map(|screen| {
        let width = f64::from(rect.size.width) / screen.scale;
        let height = f64::from(rect.size.height) / screen.scale;
        let x = rect.position.x / screen.scale;
        let y = primary_height - rect.position.y / screen.scale - height;
        let (center_x, center_y) = (x + width / 2., y + height / 2.);
        let frame = screen.frame;
        (center_x >= frame.origin.x
            && center_x < frame.origin.x + frame.size.width
            && center_y >= frame.origin.y
            && center_y < frame.origin.y + frame.size.height)
            .then(|| {
                (
                    *screen,
                    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height)),
                )
            })
    })
}

fn panel_bounds(item: NSRect, screen: Screen, height: f32, width: f32) -> Bounds<Pixels> {
    let visible = screen.visible;
    let width = f64::from(width).min(visible.size.width);
    let height = f64::from(height).min(visible.size.height);
    let left = (item.origin.x + (item.size.width - width) / 2.).clamp(
        visible.origin.x,
        visible.origin.x + visible.size.width - width,
    );
    let top = (item.origin.y - ITEM_GAP).clamp(
        visible.origin.y + height,
        visible.origin.y + visible.size.height,
    );
    // AppKit uses global coordinates from the bottom left. GPUI positions the
    // popup from the top left of the specified display, in logical points.
    Bounds {
        origin: point(
            px((left - screen.frame.origin.x) as f32),
            px((screen.frame.origin.y + screen.frame.size.height - top) as f32),
        ),
        size: size(px(width as f32), px(height as f32)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fitted_panel_opens_as_tall_as_it_last_fitted() {
        let fitted = Preferences {
            fit_panel: true,
            panel_height: 400.,
            ..Preferences::default()
        };
        assert_eq!(initial_height(fitted, None), COMPACT_START_HEIGHT);
        assert_eq!(initial_height(fitted, Some(260.)), 260.);
        assert_eq!(initial_height(fitted, Some(900.)), 400.);
        let fixed = Preferences {
            fit_panel: false,
            ..fitted
        };
        assert_eq!(initial_height(fixed, Some(260.)), 400.);
    }
    use tray_icon::dpi::{PhysicalPosition, PhysicalSize};

    fn rect(x: f64, y: f64, width: u32, height: u32) -> NSRect {
        NSRect::new(
            NSPoint::new(x, y),
            NSSize::new(f64::from(width), f64::from(height)),
        )
    }

    #[test]
    fn the_panel_opens_under_the_status_item_that_was_clicked() {
        let primary = Screen {
            id: 1,
            frame: rect(0., 0., 1512, 982),
            visible: rect(0., 0., 1512, 944),
            scale: 2.,
        };
        let external = Screen {
            id: 2,
            frame: rect(1512., 0., 1920, 1080),
            visible: rect(1512., 0., 1920, 1056),
            scale: 1.,
        };
        let screens = [primary, external];
        // tray-icon: pixels of the clicked display, down from the primary's top.
        let click = |x: f64, y: f64, width, height| Rect {
            position: PhysicalPosition::new(x, y),
            size: PhysicalSize::new(width, height),
        };

        let (screen, item) = clicked_item(click(2400., 0., 80, 48), &screens).unwrap();
        assert_eq!(screen.id, 1);
        assert_eq!(item, rect(1200., 958., 40, 24));

        let (screen, item) = clicked_item(click(3000., -98., 40, 24), &screens).unwrap();
        assert_eq!(screen.id, 2);
        assert_eq!(item, rect(3000., 1056., 40, 24));
        let prefs = Preferences::default();
        let bounds = panel_bounds(item, screen, initial_height(prefs, None), prefs.panel_width);
        // Centered under the item, in the external display's own coordinates.
        assert_eq!(bounds.origin.x, px(3020. - 230. - 1512.));
        assert_eq!(bounds.origin.y, px(1080. - 1051.));

        assert!(clicked_item(click(90000., 0., 40, 24), &screens).is_none());
    }

    #[test]
    fn a_status_item_without_its_place_yet_anchors_nothing() {
        let screen = Screen {
            id: 1,
            frame: rect(0., 0., 1512, 982),
            visible: rect(0., 0., 1512, 944),
            scale: 2.,
        };
        assert!(placed(rect(1200., 958., 40, 24), &screen));
        assert!(!placed(rect(0., 0., 0, 0), &screen), "just launched");
        assert!(
            !placed(rect(0., 0., 40, 24), &screen),
            "not in the menu bar"
        );
    }
}

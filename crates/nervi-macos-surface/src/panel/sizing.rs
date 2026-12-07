//! How big the panel is: fitting it to its rows, and the resize grip.
//!
//! GPUI positions the popup once; every later size change goes straight to
//! the AppKit window behind it.

use gpui::{
    App, Bounds, Context, CursorStyle, DispatchPhase, Global, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, Role, ScrollHandle, Size, Window, canvas, div,
    prelude::*, px, size, svg,
};
#[cfg(target_os = "macos")]
use objc2::{MainThreadMarker, rc::Retained};
#[cfg(target_os = "macos")]
use objc2_app_kit::{NSApplication, NSWindow};
#[cfg(target_os = "macos")]
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

#[cfg(target_os = "macos")]
use super::PANEL_TITLE;
use super::{Panel, theme::Theme, tooltip::tip};
use crate::{
    app::update_preferences,
    preferences::{PANEL_HEIGHT_RANGE, PANEL_WIDTH_RANGE, Preferences},
};

/// The body's height before its first layout has been measured.
const UNMEASURED_BODY_HEIGHT: f32 = 64.;
/// A panel fitted to a short list stops shrinking here, below the saved
/// height range: a fitted panel has no floor but its rows.
const FITTED_MIN_HEIGHT: f32 = 80.;
/// A drag shorter than this is a click on the grip, not a resize.
const RESIZE_THRESHOLD: f32 = 2.;
/// AppKit frames closer than this are already the size asked for.
#[cfg(target_os = "macos")]
const FRAME_TOLERANCE: f64 = 0.5;
const GRIP_SIZE: f32 = 16.;
const RESIZE_LABEL: &str = "Resize panel";
const RESIZE_HINT: &str = "Resize panel · double-click to fit the rows";

/// The height the last fitted panel settled on, for the next one to open at.
struct LastFit(f32);

impl Global for LastFit {}

/// The height the last fitted panel settled on, if one has.
pub(crate) fn last_fit(cx: &App) -> Option<f32> {
    cx.try_global::<LastFit>().map(|fit| fit.0)
}

#[cfg(target_os = "macos")]
type ScreenPoint = NSPoint;
#[cfg(windows)]
type ScreenPoint = Point<f64>;
#[cfg(target_os = "macos")]
type Native = Retained<NSWindow>;
#[cfg(windows)]
type Native = ();
#[cfg(windows)]
#[derive(Default)]
pub(super) struct NativePanel;
#[cfg(windows)]
impl NativePanel {
    pub(super) fn get(&self) -> Option<Native> {
        Some(())
    }
}

pub(super) struct ResizeDrag {
    start: ScreenPoint,
    original: Size<Pixels>,
    target: Size<Pixels>,
}

/// The AppKit window behind a panel, found by title once and then kept.
///
/// Only a visible window is kept: until the new panel is on screen, the
/// lookup is repeated rather than pinned to whatever matched first.
#[cfg(target_os = "macos")]
#[derive(Default)]
pub(super) struct NativePanel(Option<Retained<NSWindow>>);

#[cfg(target_os = "macos")]
impl NativePanel {
    pub(super) fn get(&mut self) -> Option<Retained<NSWindow>> {
        if let Some(window) = &self.0 {
            return Some(window.clone());
        }
        let marker = MainThreadMarker::new()?;
        let title = NSString::from_str(PANEL_TITLE);
        let window = NSApplication::sharedApplication(marker)
            .windows()
            .iter()
            .find(|window| window.title().isEqualToString(&title))?;
        if window.isVisible() {
            self.0 = Some(window.clone());
        }
        Some(window)
    }
}

impl Panel {
    /// Resize to the rows (or the coach) after each layout, unless the user
    /// is dragging.
    pub(super) fn fit_listener(
        &self,
        native: Option<Native>,
        item_count: usize,
        prefs: Preferences,
        coaching: bool,
    ) -> impl Fn(Vec<Bounds<Pixels>>, &mut Window, &mut App) + 'static {
        let fitting = self.drag.is_none();
        let scroll = self.scroll.clone();
        move |bounds, window, cx| {
            let (true, Some(body)) = (fitting, bounds.last()) else {
                return;
            };
            let content = content_height(&scroll, item_count);
            let chrome = (window.viewport_size().height - body.size.height).as_f32();
            let height = if coaching {
                coach_height(chrome + content)
            } else {
                panel_height(prefs, chrome + content)
            };
            // A snapshot has no AppKit window to fit: it reads the height.
            #[cfg(feature = "snapshot")]
            cx.set_global(crate::snapshot::Fitted(height));
            let Some(native) = &native else { return };
            let target = size(px(prefs.panel_width), px(height));
            if !coaching && prefs.fit_panel && last_fit(cx) != Some(height) {
                cx.set_global(LastFit(height));
            }
            resize_panel(native.clone(), target, window, cx);
        }
    }

    fn drag_to_mouse(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(native) = self.native.get() else {
            return;
        };
        let Some(drag) = &mut self.drag else { return };
        let mouse = panel_screen_point(&native, position, window);
        let target = size(
            (drag.original.width + px((mouse.x - drag.start.x) as f32))
                .clamp(px(PANEL_WIDTH_RANGE.0), px(PANEL_WIDTH_RANGE.1)),
            (drag.original.height + px((drag.start.y - mouse.y) as f32))
                .clamp(px(PANEL_HEIGHT_RANGE.0), px(PANEL_HEIGHT_RANGE.1)),
        );
        if target != drag.target {
            drag.target = target;
            resize_panel(native, target, window, cx);
        }
    }

    fn finish_resize(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.drag_to_mouse(position, window, cx);
        let Some(drag) = self.drag.take() else { return };
        let moved = |to: Pixels, from: Pixels| (to - from).as_f32().abs() >= RESIZE_THRESHOLD;
        let width_changed = moved(drag.target.width, drag.original.width);
        let height_changed = moved(drag.target.height, drag.original.height);
        if width_changed || height_changed {
            update_preferences(cx, |prefs| {
                if width_changed {
                    prefs.panel_width = drag.target.width.as_f32();
                }
                if height_changed {
                    prefs.fit_panel = false;
                    prefs.panel_height = drag.target.height.as_f32();
                }
            });
        }
        cx.notify();
    }

    fn start_resize(&mut self, event: &MouseDownEvent, window: &Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        // A double click goes back to fitting the rows.
        if event.click_count == 2 {
            update_preferences(cx, |prefs| prefs.fit_panel = true);
            return;
        }
        let Some(native) = self.native.get() else {
            return;
        };
        let original = window.viewport_size();
        self.drag = Some(ResizeDrag {
            start: panel_screen_point(&native, event.position, window),
            original,
            target: original,
        });
        cx.notify();
    }

    pub(super) fn grip(&self, theme: Theme, cx: &Context<Self>) -> impl IntoElement {
        div()
            .id("resize-panel")
            .role(Role::Group)
            .aria_label(RESIZE_LABEL)
            .tooltip(tip(RESIZE_HINT))
            .absolute()
            .right(px(3.))
            .bottom(px(2.))
            .size(px(GRIP_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .cursor(CursorStyle::ResizeUpLeftDownRight)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|panel, event, window, cx| panel.start_resize(event, window, cx)),
            )
            .child(
                svg()
                    .path("resize.svg")
                    .size(px(12.))
                    .text_color(theme.secondary),
            )
            .child(drag_tracker(cx).absolute().size_full())
    }
}

/// Follows the mouse anywhere in the window while the grip is held.
fn drag_tracker(cx: &Context<Panel>) -> gpui::Canvas<()> {
    let weak = cx.weak_entity();
    canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            let moved = weak.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.dragging() {
                    // Gone means the panel closed mid-drag; nothing to resize.
                    let _ = moved.update(cx, |panel, cx| {
                        panel.drag_to_mouse(event.position, window, cx)
                    });
                }
            });
            let released = weak.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    let _ = released.update(cx, |panel, cx| {
                        panel.finish_resize(event.position, window, cx)
                    });
                }
            });
        },
    )
}

/// The laid-out height of the list's items (the empty state is one).
fn content_height(scroll: &ScrollHandle, item_count: usize) -> f32 {
    let first = scroll.bounds_for_item(0);
    let last = item_count
        .checked_sub(1)
        .and_then(|last| scroll.bounds_for_item(last));
    match (first, last) {
        (Some(first), Some(last)) => (last.bottom() - first.top()).as_f32(),
        _ => UNMEASURED_BODY_HEIGHT,
    }
}

/// The coach shows whole, whatever the saved height: a first run must not
/// have to find its Done button by scrolling. It is not a fit the list
/// opens at later.
fn coach_height(content: f32) -> f32 {
    content
        .ceil()
        .clamp(FITTED_MIN_HEIGHT, PANEL_HEIGHT_RANGE.1)
}

fn panel_height(prefs: Preferences, content: f32) -> f32 {
    if prefs.fit_panel {
        content.ceil().clamp(FITTED_MIN_HEIGHT, prefs.panel_height)
    } else {
        prefs.panel_height
    }
}

/// A point in the panel, in AppKit screen coordinates.
#[cfg(target_os = "macos")]
fn panel_screen_point(native: &NSWindow, position: Point<Pixels>, _: &Window) -> NSPoint {
    let content = native.contentRectForFrameRect(native.frame());
    NSPoint::new(
        content.origin.x + f64::from(position.x.as_f32()),
        content.origin.y + content.size.height - f64::from(position.y.as_f32()),
    )
}

/// Keep the top edge where it is and the panel on its screen.
#[cfg(target_os = "macos")]
fn resize_panel(native: Retained<NSWindow>, target: Size<Pixels>, _: &mut Window, cx: &App) {
    let frame = native.frame();
    let mut next = native.frameRectForContentRect(NSRect::new(
        NSPoint::new(0., 0.),
        NSSize::new(target.width.as_f32().into(), target.height.as_f32().into()),
    ));
    let top = frame.origin.y + frame.size.height;
    next.origin.x = frame.origin.x;
    if let Some(screen) = native.screen() {
        let visible = screen.visibleFrame();
        next.size.width = next.size.width.min(visible.size.width);
        next.size.height = next.size.height.min((top - visible.origin.y).max(1.));
        next.origin.x = next.origin.x.clamp(
            visible.origin.x,
            visible.origin.x + visible.size.width - next.size.width,
        );
    }
    next.origin.y = top - next.size.height;

    if (next.size.width - frame.size.width).abs() < FRAME_TOLERANCE
        && (next.size.height - frame.size.height).abs() < FRAME_TOLERANCE
    {
        return;
    }
    // AppKit delivers resize callbacks synchronously. Apply after GPUI
    // releases its window/app borrow so those callbacks can update layout.
    cx.foreground_executor()
        .spawn(async move {
            if native.isVisible() {
                native.setFrame_display(next, true);
            }
        })
        .detach();
}

#[cfg(windows)]
fn panel_screen_point(_: &Native, position: Point<Pixels>, window: &Window) -> ScreenPoint {
    let point = window.bounds().origin + position;
    gpui::point(f64::from(point.x.as_f32()), -f64::from(point.y.as_f32()))
}

#[cfg(windows)]
fn resize_panel(_: Native, target: Size<Pixels>, window: &mut Window, _: &App) {
    if window.viewport_size() != target {
        window.on_next_frame(move |window, _| {
            if window.viewport_size() != target {
                window.resize(target);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fitted_panels_shrink_to_content_and_stop_at_the_height_limit() {
        let prefs = Preferences {
            panel_height: 200.,
            ..Preferences::default()
        };
        assert_eq!(panel_height(prefs, 70.), 80.);
        assert_eq!(panel_height(prefs, 118.5), 119.);
        assert_eq!(panel_height(prefs, 500.), 200.);
    }

    #[test]
    fn the_coach_shows_whole_past_the_saved_height() {
        assert_eq!(coach_height(472.2), 473.);
        assert_eq!(coach_height(2000.), PANEL_HEIGHT_RANGE.1);
    }

    #[test]
    fn fixed_panels_keep_the_resized_height_even_with_short_lists() {
        let prefs = Preferences {
            fit_panel: false,
            panel_height: 140.,
            ..Preferences::default()
        };
        assert_eq!(panel_height(prefs, 100.), 140.);
        assert_eq!(panel_height(prefs, 500.), 140.);
    }
}

//! Settings' colours: the panel's semantic roles on an opaque window, with a
//! tinted material under the sidebar, as System Settings draws them.

use gpui::{Rgba, Window};

use crate::panel::theme::{is_dark, opaque_required, system_accent, with_alpha};

/// How much of the window's ground lies over the sidebar's material, so the
/// desktop shows only faintly and both columns read as one window.
const SIDEBAR_TINT: [f32; 2] = [0.7, 0.78];

#[derive(Clone, Copy)]
pub(super) struct Theme {
    pub(super) window: Rgba,
    pub(super) sidebar: Rgba,
    pub(super) card: Rgba,
    pub(super) separator: Rgba,
    pub(super) text: Rgba,
    pub(super) secondary: Rgba,
    pub(super) tertiary: Rgba,
    /// A push button's and a pop-up's fill.
    pub(super) control: Rgba,
    /// That fill while the mouse holds it down.
    pub(super) pressed: Rgba,
    /// The chosen sidebar row.
    pub(super) selection: Rgba,
    /// A menu's ground: opaque, over anything.
    pub(super) menu: Rgba,
    pub(super) accent: Rgba,
    pub(super) danger: Rgba,
    pub(super) warning: Rgba,
    pub(super) success: Rgba,
    /// A switch that is off.
    pub(super) track: Rgba,
}

impl Theme {
    pub(super) fn for_window(window: &Window) -> Self {
        Self::new(is_dark(window.appearance()), opaque_required())
    }

    fn new(dark: bool, opaque: bool) -> Self {
        let ink = |alpha: f32| with_alpha(if dark { 0xffffff } else { 0x000000 }, alpha);
        let pick =
            |light: u32, dark_value: u32| with_alpha(if dark { dark_value } else { light }, 1.);
        let ground = if dark { 0x1e1e1e } else { 0xf2f2f7 };
        Self {
            window: with_alpha(ground, 1.),
            sidebar: with_alpha(
                ground,
                if opaque {
                    1.
                } else {
                    SIDEBAR_TINT[usize::from(dark)]
                },
            ),
            card: pick(0xffffff, 0x282828),
            separator: pick(0xdcdcde, 0x3a3a3a),
            text: ink(if dark { 0.88 } else { 0.85 }),
            secondary: ink(if dark { 0.55 } else { 0.5 }),
            tertiary: ink(if dark { 0.3 } else { 0.26 }),
            control: pick(0xe7e7e9, 0x3a3a3a),
            pressed: pick(0xd1d1d6, 0x4a4a4a),
            selection: ink(if dark { 0.12 } else { 0.08 }),
            menu: pick(0xffffff, 0x323232),
            accent: system_accent(dark),
            danger: pick(0xff3b30, 0xff453a),
            warning: pick(0xff9500, 0xff9f0a),
            success: pick(0x28cd41, 0x32d74b),
            track: ink(0.18),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::panel::theme::contrast;

    #[test]
    fn settings_text_reads_on_its_cards_and_a_press_shows() {
        for dark in [false, true] {
            let theme = Theme::new(dark, true);
            assert!(contrast(theme.text, theme.card) >= 7.);
            assert!(contrast(theme.secondary, theme.card) >= 3.);
            // The pressed fill is a visible step from the resting control.
            assert!(contrast(theme.pressed, theme.control) >= 1.15);
        }
    }

    #[test]
    fn the_sidebar_is_solid_when_transparency_is_reduced() {
        assert!(Theme::new(true, false).sidebar.a < 1.);
        assert_eq!(Theme::new(true, true).sidebar.a, 1.);
        assert_eq!(Theme::new(false, false).window.a, 1.);
    }
}

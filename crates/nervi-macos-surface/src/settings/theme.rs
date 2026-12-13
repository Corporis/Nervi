//! Settings' colours: the panel's semantic roles on an opaque window, with a
//! tinted material under the sidebar, as System Settings draws them.

use gpui::{App, Rgba, Window};

use crate::panel::theme::{opaque_required, system_accent, window_dark, with_alpha};

/// How much of the window's ground lies over the sidebar's material, so the
/// desktop shows only faintly and both columns read as one window.
const SIDEBAR_TINT: [f32; 2] = [0.91, 0.88];

#[derive(Clone, Copy)]
pub(crate) struct Theme {
    pub(crate) window: Rgba,
    pub(crate) sidebar: Rgba,
    pub(crate) card: Rgba,
    pub(crate) separator: Rgba,
    pub(crate) text: Rgba,
    pub(crate) secondary: Rgba,
    pub(crate) tertiary: Rgba,
    /// A push button's and a pop-up's fill.
    pub(crate) control: Rgba,
    /// That fill while the mouse holds it down.
    pub(crate) pressed: Rgba,
    /// The chosen sidebar row.
    pub(crate) selection: Rgba,
    /// A menu's ground: opaque, over anything.
    pub(crate) menu: Rgba,
    pub(crate) accent: Rgba,
    pub(crate) danger: Rgba,
    pub(crate) warning: Rgba,
    pub(crate) success: Rgba,
    /// A switch that is off.
    pub(crate) track: Rgba,
}

impl Theme {
    pub(super) fn for_window(window: &Window, cx: &App) -> Self {
        Self::new(window_dark(window, cx), opaque_required())
    }

    pub(crate) fn new(dark: bool, opaque: bool) -> Self {
        let ink = |alpha: f32| with_alpha(if dark { 0xffffff } else { 0x000000 }, alpha);
        let pick =
            |light: u32, dark_value: u32| with_alpha(if dark { dark_value } else { light }, 1.);
        let ground = if dark { 0x191e27 } else { 0xf7f8fa };
        Self {
            window: with_alpha(ground, 1.),
            sidebar: with_alpha(
                if dark { 0x121720 } else { 0xe9edf3 },
                if opaque {
                    1.
                } else {
                    SIDEBAR_TINT[usize::from(dark)]
                },
            ),
            card: pick(0xffffff, 0x232a36),
            separator: pick(0xe0e5ec, 0x374151),
            text: ink(if dark { 0.88 } else { 0.85 }),
            secondary: ink(if dark { 0.68 } else { 0.62 }),
            tertiary: ink(if dark { 0.3 } else { 0.26 }),
            control: pick(0xeef1f5, 0x394251),
            pressed: pick(0xcbd3df, 0x505c6e),
            selection: ink(if dark { 0.12 } else { 0.08 }),
            menu: pick(0xffffff, 0x232a36),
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

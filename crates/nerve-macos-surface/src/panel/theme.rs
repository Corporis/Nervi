//! The panel's colours, and the one place that decides light or dark.
//!
//! Swift draws the panel on a system material with semantic label colours.
//! GPUI cannot ask AppKit for `NSColor.labelColor`, so these are the same
//! semantic roles at the values macOS documents for them: ink at an opacity
//! over a translucent, blurred window. Increase Contrast and Reduce
//! Transparency both turn the material opaque, and Increase Contrast also
//! strengthens the ink.

use gpui::{Rgba, Window, WindowAppearance, WindowBackgroundAppearance};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSString, NSUserDefaults};

/// The global default holding the user's accent colour; absent means blue.
const ACCENT_KEY: &str = "AppleAccentColor";

/// Whether an appearance draws on a dark background. The panel and the menu
/// bar ribbon both ask this.
pub(crate) fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

/// The accessibility display settings the panel follows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Display {
    pub(super) increase_contrast: bool,
    pub(super) reduce_transparency: bool,
}

impl Display {
    pub(super) fn current() -> Self {
        let workspace = NSWorkspace::sharedWorkspace();
        Self {
            increase_contrast: workspace.accessibilityDisplayShouldIncreaseContrast(),
            reduce_transparency: workspace.accessibilityDisplayShouldReduceTransparency(),
        }
    }

    /// Either setting asks for a solid background instead of a material.
    pub(super) fn opaque(self) -> bool {
        self.increase_contrast || self.reduce_transparency
    }

    pub(super) fn window_background(self) -> WindowBackgroundAppearance {
        if self.opaque() {
            WindowBackgroundAppearance::Opaque
        } else {
            WindowBackgroundAppearance::Blurred
        }
    }
}

/// Ink opacities for one contrast level: label, secondary, tertiary, separator.
struct Inks {
    label: f32,
    secondary: f32,
    tertiary: f32,
    separator: f32,
}

const STANDARD_INKS: [Inks; 2] = [
    Inks {
        label: 0.85,
        secondary: 0.50,
        tertiary: 0.26,
        separator: 0.10,
    },
    Inks {
        label: 0.85,
        secondary: 0.55,
        tertiary: 0.25,
        separator: 0.12,
    },
];
const HIGH_CONTRAST_INKS: Inks = Inks {
    label: 1.0,
    secondary: 0.75,
    tertiary: 0.55,
    separator: 0.35,
};
/// `[light, dark]` row hover fill, as Swift's `Color.primary.opacity`.
const HOVER: [f32; 2] = [0.055, 0.08];
/// `[light, dark]` keyboard-focus fill, as Swift's accent opacity.
const FOCUS: [f32; 2] = [0.14, 0.30];
/// `[light, dark]` fill behind an open group's members.
const GROUP_FILL: [f32; 2] = [0.03, 0.06];
/// `[light, dark]` translucent material tint and its opacity.
const MATERIAL: [(u32, f32); 2] = [(0xf5f5f7, 0.80), (0x2a2a2c, 0.78)];
/// `[light, dark]` `windowBackgroundColor`.
const SOLID: [u32; 2] = [0xececec, 0x323232];
/// `[light, dark]` `systemRed`.
const DANGER: [u32; 2] = [0xff3b30, 0xff453a];

#[derive(Clone, Copy)]
pub(super) struct Theme {
    pub(super) dark: bool,
    pub(super) background: Rgba,
    /// Always opaque: tooltips and anything floating over the material.
    pub(super) surface: Rgba,
    pub(super) foreground: Rgba,
    pub(super) secondary: Rgba,
    pub(super) tertiary: Rgba,
    pub(super) rule: Rgba,
    /// Under the pointer, or the open row.
    pub(super) hover: Rgba,
    /// The keyboard-focused row: the accent, distinct from hover.
    pub(super) focus: Rgba,
    pub(super) accent: Rgba,
    pub(super) group_fill: Rgba,
    pub(super) danger: Rgba,
}

impl Theme {
    pub(super) fn for_window(window: &Window) -> Self {
        Self::new(
            is_dark(window.appearance()),
            Display::current(),
            saved_accent(),
        )
    }

    fn new(dark: bool, display: Display, accent_code: Option<isize>) -> Self {
        let side = usize::from(dark);
        let inks = if display.increase_contrast {
            &HIGH_CONTRAST_INKS
        } else {
            &STANDARD_INKS[side]
        };
        let ink = |alpha: f32| with_alpha(if dark { 0xffffff } else { 0x000000 }, alpha);
        let accent = accent_color(accent_code, dark);
        let (tint, opacity) = MATERIAL[side];
        Self {
            dark,
            background: if display.opaque() {
                with_alpha(SOLID[side], 1.)
            } else {
                with_alpha(tint, opacity)
            },
            surface: with_alpha(SOLID[side], 1.),
            foreground: ink(inks.label),
            secondary: ink(inks.secondary),
            tertiary: ink(inks.tertiary),
            rule: ink(inks.separator),
            hover: ink(HOVER[side]),
            focus: Rgba {
                a: FOCUS[side],
                ..accent
            },
            accent,
            group_fill: ink(GROUP_FILL[side]),
            danger: with_alpha(DANGER[side], 1.),
        }
    }
}

/// The system accent on a light or dark background.
pub(crate) fn system_accent(dark: bool) -> Rgba {
    accent_color(saved_accent(), dark)
}

/// Whether the system asks for solid backgrounds instead of materials.
pub(crate) fn opaque_required() -> bool {
    Display::current().opaque()
}

/// The accent the user picked in System Settings, if not the default.
fn saved_accent() -> Option<isize> {
    let defaults = NSUserDefaults::standardUserDefaults();
    let key = NSString::from_str(ACCENT_KEY);
    defaults
        .objectForKey(&key)
        .map(|_| defaults.integerForKey(&key))
}

/// `AppleAccentColor` to the system colour it names: graphite is -1, then
/// red, orange, yellow, green, blue, purple, pink from 0. Absent or unknown
/// (multicolour) is blue.
fn accent_color(code: Option<isize>, dark: bool) -> Rgba {
    let [light, dark_value] = match code {
        Some(-1) => [0x8c8c8c, 0x989898],
        Some(0) => [0xff3b30, 0xff453a],
        Some(1) => [0xff9500, 0xff9f0a],
        Some(2) => [0xffcc00, 0xffd60a],
        Some(3) => [0x28cd41, 0x32d74b],
        Some(5) => [0xaf52de, 0xbf5af2],
        Some(6) => [0xff2d55, 0xff375f],
        _ => [0x007aff, 0x0a84ff],
    };
    with_alpha(if dark { dark_value } else { light }, 1.)
}

pub(crate) fn with_alpha(hex: u32, alpha: f32) -> Rgba {
    let channel = |shift: u32| ((hex >> shift) & 0xff) as f32 / 255.;
    Rgba {
        r: channel(16),
        g: channel(8),
        b: channel(0),
        a: alpha,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_accent_follows_the_saved_choice_and_defaults_to_blue() {
        let blue = accent_color(None, false);
        assert_eq!(accent_color(Some(4), false), blue);
        assert_eq!(accent_color(Some(42), false), blue);
        assert_eq!(accent_color(Some(-1), false), with_alpha(0x8c8c8c, 1.));
        assert_ne!(accent_color(Some(5), true), accent_color(Some(5), false));
    }

    #[test]
    fn contrast_and_transparency_settings_make_the_panel_solid_and_sharper() {
        let standard = Theme::new(false, Display::default(), None);
        assert!(standard.background.a < 1.);
        assert_eq!(
            Display::default().window_background(),
            WindowBackgroundAppearance::Blurred
        );

        let reduced = Display {
            reduce_transparency: true,
            ..Display::default()
        };
        assert_eq!(Theme::new(false, reduced, None).background.a, 1.);
        assert_eq!(
            reduced.window_background(),
            WindowBackgroundAppearance::Opaque
        );

        let contrast = Display {
            increase_contrast: true,
            ..Display::default()
        };
        let high = Theme::new(false, contrast, None);
        assert_eq!(high.background.a, 1.);
        assert!(high.secondary.a > standard.secondary.a);
        assert!(high.rule.a > standard.rule.a);
    }

    #[test]
    fn keyboard_focus_is_the_accent_and_not_the_hover_fill() {
        let theme = Theme::new(true, Display::default(), Some(3));
        assert_eq!(
            (theme.focus.r, theme.focus.g, theme.focus.b),
            (theme.accent.r, theme.accent.g, theme.accent.b)
        );
        assert_ne!(theme.focus, theme.hover);
    }
}

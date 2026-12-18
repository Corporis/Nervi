//! The panel's colours, and the one place that decides light or dark.
//!
//! The panel sits on a system material with semantic label colours. GPUI
//! cannot ask AppKit for `NSColor.labelColor`, so these are those
//! semantic roles at the values macOS documents for them: ink at an opacity
//! over a translucent, blurred window. Increase Contrast and Reduce
//! Transparency both turn the material opaque, and Increase Contrast also
//! strengthens the ink.

use gpui::{App, Global, Rgba, Window, WindowAppearance, WindowBackgroundAppearance};
#[cfg(target_os = "macos")]
use objc2_app_kit::NSWorkspace;
#[cfg(target_os = "macos")]
use objc2_foundation::{NSString, NSUserDefaults};

/// The global default holding the user's accent colour; absent means blue.
#[cfg(target_os = "macos")]
const ACCENT_KEY: &str = "AppleAccentColor";

/// Whether an appearance draws on a dark background. The panel and the menu
/// bar ribbon both ask this.
pub(crate) fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

/// Whether `window` draws dark. A snapshot run chooses for it.
#[cfg_attr(not(feature = "snapshot"), allow(unused_variables))]
pub(crate) fn window_dark(window: &Window, cx: &App) -> bool {
    #[cfg(feature = "snapshot")]
    if let Some(dark) = crate::snapshot::dark(cx) {
        return dark;
    }
    is_dark(window.appearance())
}

/// What the theme reads from the system besides light or dark, read once per
/// change rather than once per render.
#[derive(Clone, Copy)]
struct Environment {
    display: Display,
    accent: [Rgba; 2],
}

impl Global for Environment {}

impl Environment {
    fn read() -> Self {
        Self {
            display: Display::current(),
            accent: [system_accent(false), system_accent(true)],
        }
    }
}

/// The accessibility display options or the accent colour changed (or the
/// app is starting): read them again.
pub(crate) fn environment_changed(cx: &mut App) {
    cx.set_global(Environment::read());
}

/// The accessibility display settings the panel follows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Display {
    pub(crate) increase_contrast: bool,
    pub(crate) reduce_transparency: bool,
}

impl Display {
    #[cfg(target_os = "macos")]
    pub(super) fn current() -> Self {
        // A snapshot run draws on the defaults, whatever this Mac uses.
        #[cfg(feature = "snapshot")]
        if crate::snapshot::drawing() {
            return Self::default();
        }
        let workspace = NSWorkspace::sharedWorkspace();
        Self {
            increase_contrast: workspace.accessibilityDisplayShouldIncreaseContrast(),
            reduce_transparency: workspace.accessibilityDisplayShouldReduceTransparency(),
        }
    }

    #[cfg(windows)]
    pub(super) fn current() -> Self {
        #[cfg(feature = "snapshot")]
        if crate::snapshot::drawing() {
            return Self::default();
        }
        let user = windows_registry::CURRENT_USER;
        let increase_contrast = user
            .open(r"Control Panel\Accessibility\HighContrast")
            .and_then(|k| k.get_string("Flags"))
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .is_some_and(|flags| flags & 1 != 0);
        let reduce_transparency = user
            .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|k| k.get_u32("EnableTransparency"))
            .is_ok_and(|v| v == 0);
        Self {
            increase_contrast,
            reduce_transparency,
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

/// Ink opacities for one contrast level: label, secondary, small text that
/// must stay readable, tertiary, separator.
struct Inks {
    label: f32,
    secondary: f32,
    /// Small figures (timeline times) are read, not decoration: between
    /// secondary and tertiary.
    small: f32,
    tertiary: f32,
    separator: f32,
}

const STANDARD_INKS: [Inks; 2] = [
    Inks {
        label: 0.85,
        secondary: 0.62,
        small: 0.56,
        tertiary: 0.26,
        separator: 0.10,
    },
    Inks {
        label: 0.85,
        secondary: 0.68,
        small: 0.60,
        tertiary: 0.25,
        separator: 0.12,
    },
];
const HIGH_CONTRAST_INKS: Inks = Inks {
    label: 1.0,
    secondary: 0.75,
    small: 0.70,
    tertiary: 0.55,
    separator: 0.35,
};
/// `[light, dark]` fill of a chosen option: neutral, like hover, but
/// stronger, so pointing at another option never looks like choosing it.
const SELECTED: [f32; 2] = [0.11, 0.16];
/// White text on an accent needs at least this contrast (WCAG's floor for
/// large text and controls); below it the text turns dark.
const MIN_ON_ACCENT_CONTRAST: f32 = 3.0;
/// `[light, dark]` row hover fill, as an opacity of the primary ink.
const HOVER: [f32; 2] = [0.055, 0.08];
/// `[light, dark]` keyboard-focus fill, as an opacity of the accent.
const FOCUS: [f32; 2] = [0.14, 0.30];
/// `[light, dark]` fill behind an open group's members.
const GROUP_FILL: [f32; 2] = [0.03, 0.06];
/// `[light, dark]` translucent material tint and its opacity.
const MATERIAL: [(u32, f32); 2] = [(0xf9fafc, 0.92), (0x191e27, 0.92)];
/// `[light, dark]` `windowBackgroundColor`.
const SOLID: [u32; 2] = [0xf9fafc, 0x191e27];
/// `[light, dark]` `systemRed`.
const DANGER: [u32; 2] = [0xff3b30, 0xff453a];

#[derive(Clone, Copy)]
pub(crate) struct Theme {
    pub(crate) dark: bool,
    pub(crate) background: Rgba,
    /// Always opaque: tooltips and anything floating over the material.
    pub(crate) surface: Rgba,
    pub(crate) foreground: Rgba,
    pub(crate) secondary: Rgba,
    pub(crate) tertiary: Rgba,
    pub(crate) rule: Rgba,
    /// Under the pointer, or the open row.
    pub(crate) hover: Rgba,
    /// The keyboard-focused row: the accent, distinct from hover.
    pub(crate) focus: Rgba,
    /// The chosen option of a picker, distinct from hover and from focus.
    pub(crate) selected: Rgba,
    pub(crate) accent: Rgba,
    /// Text drawn on the accent: dark on a light accent (yellow), else white.
    pub(crate) on_accent: Rgba,
    /// Small figures that must stay readable, such as timeline times.
    pub(crate) timestamp: Rgba,
    pub(crate) group_fill: Rgba,
    pub(crate) danger: Rgba,
}

impl Theme {
    /// Keep the exact palette on dots and the ribbon. Tint small text toward
    /// the system label until it reads against the panel, even for custom colors.
    pub(super) fn status_ink(self, color: Rgba) -> Rgba {
        for alpha in [0., 0.15, 0.30, 0.45, 0.60, 0.75] {
            let ink = over(
                Rgba {
                    a: alpha,
                    ..self.foreground
                },
                color,
            );
            if contrast(ink, self.surface) >= 4.5 {
                return ink;
            }
        }
        self.foreground
    }

    /// Light or dark from the window; the rest as last read by
    /// [`environment_changed`].
    pub(crate) fn for_window(window: &Window, cx: &App) -> Self {
        let environment = cx
            .try_global::<Environment>()
            .copied()
            .unwrap_or_else(Environment::read);
        let dark = window_dark(window, cx);
        Self::with_accent(
            dark,
            environment.display,
            environment.accent[usize::from(dark)],
        )
    }

    #[cfg(any(test, feature = "snapshot"))]
    pub(crate) fn new(dark: bool, display: Display, accent_code: Option<isize>) -> Self {
        Self::with_accent(dark, display, accent_color(accent_code, dark))
    }

    fn with_accent(dark: bool, display: Display, accent: Rgba) -> Self {
        let side = usize::from(dark);
        let inks = if display.increase_contrast {
            &HIGH_CONTRAST_INKS
        } else {
            &STANDARD_INKS[side]
        };
        let ink = |alpha: f32| with_alpha(if dark { 0xffffff } else { 0x000000 }, alpha);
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
            selected: ink(SELECTED[side]),
            accent,
            on_accent: on(accent),
            timestamp: ink(inks.small),
            group_fill: ink(GROUP_FILL[side]),
            danger: with_alpha(DANGER[side], 1.),
        }
    }
}

/// The system accent on a light or dark background.
#[cfg(target_os = "macos")]
pub(crate) fn system_accent(dark: bool) -> Rgba {
    accent_color(saved_accent(), dark)
}

/// Whether the system asks for solid backgrounds instead of materials.
pub(crate) fn opaque_required() -> bool {
    Display::current().opaque()
}

#[cfg(windows)]
pub(crate) fn system_accent(dark: bool) -> Rgba {
    #[cfg(feature = "snapshot")]
    if crate::snapshot::drawing() {
        return accent_color(None, dark);
    }
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    UISettings::new()
        .and_then(|settings| settings.GetColorValue(UIColorType::Accent))
        .map(|color| with_alpha(u32::from_be_bytes([0, color.R, color.G, color.B]), 1.))
        .unwrap_or_else(|_| accent_color(None, dark))
}

/// The accent the user picked in System Settings, if not the default.
#[cfg(target_os = "macos")]
fn saved_accent() -> Option<isize> {
    #[cfg(feature = "snapshot")]
    if crate::snapshot::drawing() {
        return None;
    }
    let defaults = NSUserDefaults::standardUserDefaults();
    let key = NSString::from_str(ACCENT_KEY);
    defaults
        .objectForKey(&key)
        .map(|_| defaults.integerForKey(&key))
}

/// `AppleAccentColor` to the system colour it names: graphite is -1, then
/// red, orange, yellow, green, blue, purple, pink from 0. Absent or unknown
/// (multicolour) is blue.
pub(crate) fn accent_color(code: Option<isize>, dark: bool) -> Rgba {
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

/// Text that reads on `fill`: near-black on a light colour, white otherwise.
pub(crate) fn on(fill: Rgba) -> Rgba {
    let white = with_alpha(0xffffff, 1.);
    if contrast(white, fill) >= MIN_ON_ACCENT_CONTRAST {
        white
    } else {
        with_alpha(0x000000, 0.85)
    }
}

/// WCAG relative luminance of an opaque colour.
fn luminance(color: Rgba) -> f32 {
    let linear = |channel: f32| {
        if channel <= 0.040_45 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}

/// `ink` laid over the opaque `ground`.
fn over(ink: Rgba, ground: Rgba) -> Rgba {
    let mix = |top: f32, bottom: f32| top * ink.a + bottom * (1. - ink.a);
    Rgba {
        r: mix(ink.r, ground.r),
        g: mix(ink.g, ground.g),
        b: mix(ink.b, ground.b),
        a: 1.,
    }
}

/// WCAG contrast ratio of `ink` (with its alpha) on the opaque `ground`.
pub(crate) fn contrast(ink: Rgba, ground: Rgba) -> f32 {
    let (a, b) = (luminance(over(ink, ground)), luminance(ground));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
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
    fn status_text_stays_legible_even_when_the_swatch_matches_the_panel() {
        for dark in [false, true] {
            let theme = Theme::new(dark, Display::default(), None);
            for color in [
                theme.surface,
                theme.accent,
                theme.danger,
                with_alpha(0xff9f0a, 1.),
            ] {
                assert!(contrast(theme.status_ink(color), theme.surface) >= 4.5);
            }
        }
    }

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
    fn text_on_the_accent_stays_readable_on_yellow() {
        let white = with_alpha(0xffffff, 1.);
        assert_eq!(on(accent_color(None, false)), white, "blue takes white");
        assert_ne!(
            on(accent_color(Some(2), true)),
            white,
            "yellow takes dark text"
        );
        assert_eq!(
            Theme::new(true, Display::default(), Some(2)).on_accent,
            on(accent_color(Some(2), true))
        );
    }

    /// Every accent macOS offers, light and dark: the text on it is white
    /// where white reads, dark where it would not.
    #[test]
    fn text_on_every_accent_reaches_three_to_one() {
        for code in [
            None,
            Some(-1),
            Some(0),
            Some(1),
            Some(2),
            Some(3),
            Some(5),
            Some(6),
        ] {
            for dark in [false, true] {
                let accent = accent_color(code, dark);
                let ratio = contrast(on(accent), accent);
                assert!(ratio >= 3., "accent {code:?} dark={dark}: {ratio:.2}");
            }
        }
        assert_eq!(on(accent_color(None, false)), with_alpha(0xffffff, 1.));
    }

    /// Criterion 6 of goal.md, computed: on the solid ground (Reduce
    /// Transparency, and the material's own tint), text reads at WCAG AA,
    /// secondary text and timestamps at 3:1; Increase Contrast lifts them
    /// to 7:1 and 4.5:1.
    #[test]
    fn text_on_the_panel_meets_its_contrast_floor() {
        for dark in [false, true] {
            let standard = Theme::new(dark, Display::default(), None);
            let ground = standard.surface;
            assert!(contrast(standard.foreground, ground) >= 7.);
            assert!(contrast(standard.secondary, ground) >= 3.);
            assert!(contrast(standard.timestamp, ground) >= 3.);

            let high = Theme::new(
                dark,
                Display {
                    increase_contrast: true,
                    ..Display::default()
                },
                None,
            );
            assert!(contrast(high.foreground, high.surface) >= 7.);
            assert!(contrast(high.secondary, high.surface) >= 4.5);
            assert!(contrast(high.timestamp, high.surface) >= 4.5);
        }
    }

    #[test]
    fn small_figures_are_darker_than_tertiary_and_a_choice_is_not_a_hover() {
        for dark in [false, true] {
            let theme = Theme::new(dark, Display::default(), None);
            assert!(theme.timestamp.a > theme.tertiary.a);
            assert!(theme.timestamp.a < theme.secondary.a);
            assert!(theme.selected.a > theme.hover.a);
        }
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

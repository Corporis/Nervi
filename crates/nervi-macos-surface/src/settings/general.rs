//! General and Appearance: how the menu-bar ribbon and the panel look and
//! move.

use gpui::{AnyElement, Context, ElementId, Role, SharedString, div, prelude::*, px};
use nervi_surface_core::{
    hub::BASE_URL,
    palette::{Rgb, color_of},
    status::StatusClass,
};
use serde_json::{Value, json};

use super::{
    SettingsWindow,
    controls::{Group, Tone, button, dot, line, picker, stepper, toggle, value},
    stored::Stored,
    theme::Theme,
};

/// The menu bar the Appearance preview stands in for, in each scheme.
const MENU_BAR_DARK: u32 = 0x202c40;
const MENU_BAR_LIGHT: u32 = 0xe9edf3;
use crate::login_item::{Item, LoginItem};
use crate::panel::row::status_color;
use crate::preferences::{GroupMode, MemberVisibility, PANEL_COLUMNS, Preferences, RibbonMotion};

const LENGTH_RANGE: (f32, f32) = (0.5, 4.);
const LENGTH_STEP: f32 = 0.1;
const DEFAULT_LENGTH: f32 = 1.6;
const THICKNESS_RANGE: (f32, f32) = (3., 12.);
const THICKNESS_STEP: f32 = 0.5;
const DEFAULT_THICKNESS: f32 = 7.;

/// The colours a status can be given: the system's own hues, which also
/// hold every default.
const SWATCHES: [(u32, &str); 13] = [
    (0xff3b30, "Red"),
    (0xff9f0a, "Orange"),
    (0xffd60a, "Yellow"),
    (0x30d158, "Green"),
    (0x00c7be, "Mint"),
    (0x40c8e0, "Teal"),
    (0x64d2ff, "Cyan"),
    (0x0a84ff, "Blue"),
    (0x5e5ce6, "Indigo"),
    (0xbf5af2, "Purple"),
    (0xff375f, "Pink"),
    (0xac8e68, "Brown"),
    (0x8e8e93, "Gray"),
];

pub(super) fn general(
    view: &SettingsWindow,
    prefs: Preferences,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Vec<Group> {
    vec![
        menu_bar(view, prefs, theme, cx),
        super::sleep::sleep(view, prefs, theme, cx),
        status_panel(view, prefs, theme, cx),
        columns(prefs, theme, cx),
        Group::new("Local Endpoint")
            .row(value("Address", BASE_URL.trim_start_matches("http://").to_owned(), theme))
            .note("Fixed, and reachable only from this machine. Remote machines reach it through their tunnels."),
    ]
}

fn menu_bar(
    view: &SettingsWindow,
    prefs: Preferences,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Group {
    let login = crate::login_item::status(Item::App);
    let mut group = Group::new("Menu Bar")
        .row(toggle(
            "open-at-login",
            "Open at Login",
            login.wanted(),
            login != LoginItem::Unavailable,
            theme,
            cx,
            |this, on, cx| {
                this.login_error = crate::login_item::set(Item::App, on).err();
                if let Some(error) = &this.login_error {
                    tracing::error!(%error, on, "cannot change Open at Login");
                }
                cx.notify();
            },
        ))
        .row(toggle(
            "hide-idle",
            "Hide When Idle",
            prefs.hide_when_idle,
            true,
            theme,
            cx,
            |_, on, cx| {
                SettingsWindow::write(cx, [("hideWhenIdle", json!(on))]);
            },
        ));
    group = group.row(toggle(
        "roots-only",
        "Color Only by Top-Level Jobs",
        prefs.ribbon_roots_only,
        true,
        theme,
        cx,
        |_, on, cx| SettingsWindow::write(cx, [("ribbonRootsOnly", json!(on))]),
    ));
    group = match login {
        LoginItem::NeedsApproval => group
            .tone_note(
                if cfg!(windows) {
                    "Enable Nervi in Windows Settings → Apps → Startup."
                } else {
                    "Allow Nervi in System Settings → General → Login Items to open it at login."
                },
                Tone::Danger,
            )
            .button(button(
                "login-items",
                if cfg!(windows) {
                    "Open Startup Apps"
                } else {
                    "Open Login Items"
                },
                true,
                theme,
                cx,
                |_, _| crate::login_item::open_login_items(),
            )),
        LoginItem::Unavailable => group.note("Only Nervi.app, installed, can open at login."),
        LoginItem::Off | LoginItem::On => group,
    };
    if let Some(error) = &view.login_error {
        group = group.tone_note(
            format!("Could not change Open at Login: {error}"),
            Tone::Danger,
        );
    }
    if prefs.hide_when_idle {
        group = group.note(HIDDEN_WHEN_IDLE);
    }
    group.note("With top-level jobs only, a batch's members never color the ribbon themselves.")
}

/// How to get back to a ribbon that is hidden: `on_reopen` shows the panel.
const HIDDEN_WHEN_IDLE: &str = "With no jobs the ribbon leaves the menu bar. Open Nervi again from Applications or Spotlight to show the panel and Settings.";

/// The panel's global shortcut, and why it is unavailable if it is.
fn shortcut_row(
    group: Group,
    prefs: Preferences,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Group {
    let group = group.row(toggle(
        "panel-shortcut",
        format!("Open Panel with {}", crate::shortcut::TITLE),
        prefs.panel_shortcut_enabled,
        true,
        theme,
        cx,
        |_, on, cx| SettingsWindow::write(cx, [("panelShortcutEnabled", json!(on))]),
    ));
    match crate::shortcut::error(cx) {
        Some(error) => group.tone_note(
            format!(
                "{} is taken by another app: {error}",
                crate::shortcut::TITLE
            ),
            Tone::Danger,
        ),
        None => group,
    }
}

fn status_panel(
    view: &SettingsWindow,
    prefs: Preferences,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Group {
    let group_index = GroupMode::ALL
        .iter()
        .position(|mode| *mode == prefs.panel_group_mode)
        .unwrap_or_default();
    let member_index = MemberVisibility::ALL
        .iter()
        .position(|shown| *shown == prefs.panel_member_visibility)
        .unwrap_or_default();
    let group = Group::new("Status Panel")
        .row(picker(
            view,
            "group-by",
            "Group By",
            GroupMode::ALL
                .iter()
                .map(|mode| mode.title().into())
                .collect(),
            group_index,
            theme,
            cx,
            |_, index, cx| {
                SettingsWindow::write(cx, [("panelGroupMode", json!(GroupMode::ALL[index].key()))]);
            },
        ))
        .row(picker(
            view,
            "members",
            "Batch Members",
            MemberVisibility::ALL
                .iter()
                .map(|shown| shown.title().into())
                .collect(),
            member_index,
            theme,
            cx,
            |_, index, cx| {
                SettingsWindow::write(
                    cx,
                    [(
                        "panelMemberVisibility",
                        json!(MemberVisibility::ALL[index].key()),
                    )],
                );
            },
        ))
        .row(toggle(
            "fit",
            "Fit Panel to Its Rows",
            prefs.fit_panel,
            true,
            theme,
            cx,
            |_, on, cx| {
                SettingsWindow::write(cx, [("fitPanel", json!(on))]);
            },
        ));
    shortcut_row(group, prefs, theme, cx).note("Grouping also orders the ribbon.")
}

fn columns(prefs: Preferences, theme: Theme, cx: &mut Context<SettingsWindow>) -> Group {
    let shown = prefs.panel_columns;
    let last = shown.iter().filter(|on| **on).count() == 1;
    let rows: Vec<AnyElement> = PANEL_COLUMNS
        .iter()
        .enumerate()
        .map(|(index, (_, title))| {
            // The last column shown stays: a row needs something to say.
            let enabled = !(last && shown[index]);
            toggle(
                format!("column-{index}"),
                *title,
                shown[index],
                enabled,
                theme,
                cx,
                move |_, on, cx| {
                    let mut next = shown;
                    next[index] = on;
                    let names: Vec<Value> = PANEL_COLUMNS
                        .iter()
                        .zip(next)
                        .filter(|(_, on)| *on)
                        .map(|((key, _), _)| json!(key))
                        .collect();
                    SettingsWindow::write(cx, [("panelColumns", Value::Array(names))]);
                },
            )
        })
        .collect();
    Group::new("Panel Columns")
        .rows(rows)
        .note("Name and activity share two lines. Point at a field to read the full text.")
}

pub(super) fn appearance(
    view: &SettingsWindow,
    prefs: Preferences,
    stored: &Stored,
    dark: bool,
    reduce_motion: bool,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Vec<Group> {
    let snapshot = crate::app::snapshot(cx);
    let now = std::time::Instant::now();
    let mut ribbon = crate::ribbon::Ribbon::new(now, prefs);
    ribbon.replace(&snapshot, now, false);
    let total = snapshot.summary.total;
    let caption = match (snapshot.offline, total, prefs.hide_when_idle) {
        (true, _, _) => "Offline".to_owned(),
        (_, 0, true) => "Hidden when idle".to_owned(),
        (_, 0, _) => "Idle".to_owned(),
        (_, 1, _) => "1 job".to_owned(),
        _ => format!("{total} jobs"),
    };
    let preview = line()
        .h(px(66.))
        .px(px(16.))
        .rounded(px(11.))
        .bg(gpui::rgb(if dark { MENU_BAR_DARK } else { MENU_BAR_LIGHT }))
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_color(theme.text)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child("Menu bar preview"),
                )
                .child(
                    div()
                        .text_color(theme.secondary)
                        .text_size(px(12.))
                        .child(caption),
                ),
        )
        .when(total > 0 || !prefs.hide_when_idle, |card| {
            card.child(ribbon.frame(now, dark, false).preview())
        });
    let mut group = Group::new("Motion").row(toggle(
        "animate",
        "Animate Status Changes",
        prefs.animations_enabled,
        true,
        theme,
        cx,
        |_, on, cx| SettingsWindow::write(cx, [("animationsEnabled", json!(on))]),
    ));
    if prefs.animations_enabled {
        let selected = RibbonMotion::ALL
            .iter()
            .position(|motion| *motion == prefs.ribbon_motion_style)
            .unwrap_or_default();
        group = group.row(picker(
            view,
            "motion",
            "Ribbon Motion",
            RibbonMotion::ALL
                .iter()
                .map(|motion| motion.title().into())
                .collect(),
            selected,
            theme,
            cx,
            |_, index, cx| {
                SettingsWindow::write(
                    cx,
                    [("ribbonMotionStyle", json!(RibbonMotion::ALL[index].key()))],
                );
            },
        ));
    }
    if reduce_motion {
        group = group.row(toggle(
            "respect-reduce-motion",
            "Follow Reduce Motion",
            prefs.respect_system_reduce_motion,
            true,
            theme,
            cx,
            |_, on, cx| SettingsWindow::write(cx, [("respectSystemReduceMotion", json!(on))]),
        ));
    }
    if prefs.animations_enabled {
        group = group.note(prefs.ribbon_motion_style.help());
    }
    if reduce_motion && prefs.respect_system_reduce_motion {
        group = group.note("Reduce Motion is on in System Settings, so the ribbon stays still.");
    }
    vec![
        Group::default().row(preview.into_any_element()),
        ribbon_size(prefs, theme, cx),
        status_colors(view, prefs, stored, dark, theme, cx),
        group,
    ]
}

/// `value` moved one `step` toward `up`, inside `range`, on the step grid.
fn stepped(value: f32, step: f32, range: (f32, f32), up: bool) -> f32 {
    let steps = (value / step).round() + if up { 1. } else { -1. };
    (steps * step).clamp(range.0, range.1)
}

fn ribbon_size(prefs: Preferences, theme: Theme, cx: &mut Context<SettingsWindow>) -> Group {
    let length = prefs.ribbon_length_scale;
    let thickness = prefs.ribbon_thickness;
    let is_default = (length - DEFAULT_LENGTH).abs() < f32::EPSILON
        && (thickness - DEFAULT_THICKNESS).abs() < f32::EPSILON;
    Group::new("Ribbon Size")
        .row(toggle(
            "ribbon-icon",
            "Show Nervi Icon",
            prefs.ribbon_icon,
            true,
            theme,
            cx,
            |_, on, cx| SettingsWindow::write(cx, [("ribbonIcon", json!(on))]),
        ))
        .row(stepper(
            "length",
            "Length",
            format!("{}%", (length * 100.).round()),
            (length > LENGTH_RANGE.0, length < LENGTH_RANGE.1),
            theme,
            cx,
            move |_, up, cx| {
                let next = stepped(length, LENGTH_STEP, LENGTH_RANGE, up);
                SettingsWindow::write(cx, [("ribbonLengthScale", json!(round(next)))]);
            },
        ))
        .row(stepper(
            "thickness",
            "Thickness",
            points(thickness),
            (thickness > THICKNESS_RANGE.0, thickness < THICKNESS_RANGE.1),
            theme,
            cx,
            move |_, up, cx| {
                let next = stepped(thickness, THICKNESS_STEP, THICKNESS_RANGE, up);
                SettingsWindow::write(cx, [("ribbonThickness", json!(round(next)))]);
            },
        ))
        .button(button(
            "reset-size",
            "Reset Size",
            !is_default,
            theme,
            cx,
            |_, cx| {
                SettingsWindow::write(
                    cx,
                    [
                        ("ribbonLengthScale", json!(DEFAULT_LENGTH)),
                        ("ribbonThickness", json!(DEFAULT_THICKNESS)),
                    ],
                );
            },
        ))
        .note("Length grows with active work; thickness stays as set.")
}

/// Two decimals: what a step lands on, without float noise in the blob.
fn round(value: f32) -> f64 {
    (f64::from(value) * 100.).round() / 100.
}

fn points(value: f32) -> String {
    if value.fract() == 0. {
        format!("{value} pt")
    } else {
        format!("{value:.1} pt")
    }
}

/// What each status means, beside its colour.
fn hint(class: StatusClass) -> &'static str {
    match class {
        StatusClass::Problem => "Failed or cannot continue",
        StatusClass::Attention => "Needs your input, approval or review",
        StatusClass::Waiting => "Waiting on the system; nothing to do",
        StatusClass::Running => "Working",
        StatusClass::Monitor => "Watching a background stream",
        StatusClass::Success => "Turn complete, or finished",
        StatusClass::Inactive => "Ready, paused or unknown",
    }
}

fn status_colors(
    view: &SettingsWindow,
    prefs: Preferences,
    stored: &Stored,
    dark: bool,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> Group {
    let saved = stored.object("statusColors");
    let rows: Vec<AnyElement> = StatusClass::ALL
        .into_iter()
        .map(|class| {
            let color = status_color(prefs.status_colors, class, dark);
            let base = prefs.status_colors.color(class);
            let open = view.color == Some(class);
            let key = class.label();
            let row = line()
                .child(dot(color, 14.))
                .child(
                    div()
                        .w(px(96.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(capitalized(class.title())),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(theme.secondary)
                        .child(hint(class)),
                )
                .child(super::controls::icon("right.svg", 12., theme.secondary))
                .id(ElementId::Name(format!("color-{key}").into()))
                .debug_selector(move || format!("color-{key}"))
                .role(Role::Button)
                .aria_label(SharedString::from(format!("{} Color", class.title())))
                .tab_index(0)
                .cursor_pointer()
                .focus_visible(move |style| style.border_color(theme.accent))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.color = (!open).then_some(class);
                    cx.notify();
                }));
            let swatches = open.then(|| swatch_strip(class, base, theme, cx));
            div().child(row).children(swatches).into_any_element()
        })
        .collect();
    Group::new("Status Colors")
        .rows(rows)
        .button(button(
            "restore-colors",
            "Restore Defaults",
            !saved.is_empty(),
            theme,
            cx,
            |this, cx| {
                this.color = None;
                SettingsWindow::write(cx, [("statusColors", Value::Null)]);
            },
        ))
        .note("The ribbon and the panel share these. Light and dark follow the system appearance.")
}

fn capitalized(title: &str) -> String {
    title
        .split(' ')
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The colours one status can take, under its row.
fn swatch_strip(
    class: StatusClass,
    current: Rgb,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
) -> AnyElement {
    let key = class.label();
    let swatches = line()
        .pl(px(20.))
        .gap(px(6.))
        .flex_wrap()
        .child(button(
            "default-color",
            "Default",
            current != color_of(class),
            theme,
            cx,
            move |this, cx| {
                this.color = None;
                SettingsWindow::save_color(class, color_of(class), cx);
            },
        ))
        .children(SWATCHES.iter().map(|(hex, name)| {
            let hex = *hex;
            let [_, r, g, b] = hex.to_be_bytes();
            let rgb = Rgb::new(r, g, b);
            let chosen = rgb == current;
            div()
                .id(ElementId::Name(format!("swatch-{key}-{name}").into()))
                .role(Role::Button)
                .aria_label(SharedString::from(*name))
                .aria_selected(chosen)
                .tab_index(0)
                .cursor_pointer()
                .rounded(px(12.))
                .p(px(2.))
                .border_2()
                .border_color(gpui::transparent_black())
                .when(chosen, |swatch| swatch.border_color(theme.secondary))
                .when(!chosen, |swatch| {
                    swatch.hover(move |style| style.border_color(theme.separator))
                })
                .focus_visible(move |style| style.border_color(theme.accent))
                .child(dot(crate::panel::theme::with_alpha(hex, 1.), 16.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.color = None;
                    SettingsWindow::save_color(class, rgb, cx);
                }))
        }));
    let channels = [
        ("red", "Red", current.r),
        ("green", "Green", current.g),
        ("blue", "Blue", current.b),
    ];
    div()
        .flex()
        .flex_col()
        .child(swatches)
        .children(channels.into_iter().map(|(id, name, byte)| {
            stepper(
                id,
                name,
                byte.to_string(),
                (byte > 0, byte < 255),
                theme,
                cx,
                move |_, up, cx| {
                    let value = if up {
                        byte.saturating_add(1)
                    } else {
                        byte.saturating_sub(1)
                    };
                    let mut color = current;
                    match id {
                        "red" => color.r = value,
                        "green" => color.g = value,
                        _ => color.b = value,
                    }
                    SettingsWindow::save_color(class, color, cx);
                },
            )
        }))
        .into_any_element()
}

impl SettingsWindow {
    pub(super) fn save_color(class: StatusClass, color: Rgb, cx: &mut Context<Self>) {
        let mut colors = Stored::read().object("statusColors");
        let key = class.label();
        if color == color_of(class) {
            colors.remove(key);
        } else {
            let unit = |byte: u8| f64::from(byte) / 255.;
            colors.insert(
                key.into(),
                json!({"r": unit(color.r), "g": unit(color.g), "b": unit(color.b)}),
            );
        }
        Self::write(cx, [("statusColors", Value::Object(colors))]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_lands_on_the_grid_and_stays_in_range() {
        assert!((stepped(1.6, LENGTH_STEP, LENGTH_RANGE, true) - 1.7).abs() < 1e-5);
        assert!((stepped(1.63, LENGTH_STEP, LENGTH_RANGE, false) - 1.5).abs() < 1e-5);
        assert_eq!(stepped(4., LENGTH_STEP, LENGTH_RANGE, true), 4.);
        assert_eq!(stepped(3., THICKNESS_STEP, THICKNESS_RANGE, false), 3.);
        assert_eq!(points(7.), "7 pt");
        assert_eq!(points(7.5), "7.5 pt");
    }

    #[test]
    fn status_titles_read_as_titles() {
        assert_eq!(capitalized("Needs you"), "Needs You");
        assert_eq!(capitalized("Ready / idle"), "Ready / Idle");
    }
}

//! The form's pieces: a group of rows in a card, and the controls a row
//! ends in. Every control is a Tab stop; GPUI turns Return and Space on a
//! focused one into its click.

use std::rc::Rc;

use gpui::{
    AnyElement, Context, Div, ElementId, FontWeight, Rgba, Role, SharedString, Stateful, Toggled,
    deferred, div, prelude::*, px, svg,
};

use super::{SettingsWindow, theme::Theme};

pub(super) const BODY: f32 = 13.;
pub(super) const FOOTNOTE: f32 = 11.;
const HEADER: f32 = 12.;
const ROW: f32 = 34.;
const ROW_INSET: f32 = 12.;
const CARD_RADIUS: f32 = 10.;
const CONTROL: f32 = 22.;
const CONTROL_RADIUS: f32 = 6.;
const SWITCH: (f32, f32) = (32., 18.);
const KNOB_INSET: f32 = 2.;
const MENU_WIDTH: f32 = 180.;

/// How a note under a card reads.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tone {
    Secondary,
    Danger,
}

/// A titled card of rows, the notes under it, and the buttons that act on
/// all of it.
#[derive(Default)]
pub(super) struct Group {
    pub(super) header: Option<SharedString>,
    pub(super) rows: Vec<AnyElement>,
    pub(super) notes: Vec<(SharedString, Tone)>,
    pub(super) buttons: Vec<AnyElement>,
}

impl Group {
    pub(super) fn new(header: &'static str) -> Self {
        Self {
            header: Some(header.into()),
            ..Self::default()
        }
    }

    pub(super) fn row(mut self, row: AnyElement) -> Self {
        self.rows.push(row);
        self
    }

    pub(super) fn rows(mut self, rows: impl IntoIterator<Item = AnyElement>) -> Self {
        self.rows.extend(rows);
        self
    }

    pub(super) fn note(mut self, text: impl Into<SharedString>) -> Self {
        self.notes.push((text.into(), Tone::Secondary));
        self
    }

    pub(super) fn tone_note(mut self, text: impl Into<SharedString>, tone: Tone) -> Self {
        self.notes.push((text.into(), tone));
        self
    }

    pub(super) fn button(mut self, button: AnyElement) -> Self {
        self.buttons.push(button);
        self
    }

    pub(super) fn render(self, theme: Theme) -> AnyElement {
        let count = self.rows.len();
        let card = (count > 0).then(|| {
            div()
                .flex()
                .flex_col()
                .rounded(px(CARD_RADIUS))
                .bg(theme.card)
                .border_1()
                .border_color(fade(theme.separator, 0.6))
                .children(self.rows.into_iter().enumerate().map(|(index, row)| {
                    div().child(row).when(index + 1 < count, |line| {
                        line.child(div().mx(px(ROW_INSET)).h(px(1.)).bg(theme.separator))
                    })
                }))
        });
        div()
            .flex()
            .flex_col()
            .children(self.header.map(|header| {
                div()
                    .px(px(ROW_INSET))
                    .pb(px(6.))
                    .text_size(px(HEADER))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.secondary)
                    .child(header)
            }))
            .children(card)
            .when(!self.buttons.is_empty(), |group| {
                group.child(
                    div()
                        .pt(px(8.))
                        .flex()
                        .flex_row()
                        .justify_end()
                        .gap(px(8.))
                        .children(self.buttons),
                )
            })
            .children(self.notes.into_iter().map(|(text, tone)| {
                div()
                    .pt(px(6.))
                    .px(px(ROW_INSET))
                    .text_size(px(FOOTNOTE))
                    .text_color(match tone {
                        Tone::Secondary => theme.secondary,
                        Tone::Danger => theme.danger,
                    })
                    .child(text)
            }))
            .into_any_element()
    }
}

/// `color` at `alpha` of its own opacity.
pub(super) fn fade(color: Rgba, alpha: f32) -> Rgba {
    Rgba {
        a: color.a * alpha,
        ..color
    }
}

/// A row: its name at the leading edge, its control at the trailing one.
/// The transparent border is where the focus ring goes without moving
/// anything.
pub(super) fn line() -> Div {
    div()
        .min_h(px(ROW))
        .px(px(ROW_INSET - 2.))
        .py(px(4.))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.))
        .border_2()
        .border_color(gpui::transparent_black())
        .rounded(px(CARD_RADIUS - 2.))
}

fn label(text: impl Into<SharedString>) -> Div {
    div().flex_1().min_w(px(0.)).truncate().child(text.into())
}

fn ring(element: Stateful<Div>, theme: Theme) -> Stateful<Div> {
    element
        .tab_index(0)
        .cursor_pointer()
        .focus_visible(move |style| style.border_color(theme.accent))
}

/// A name and a value that is only read.
pub(super) fn value(name: &str, value: impl Into<SharedString>, theme: Theme) -> AnyElement {
    line()
        .child(label(name.to_owned()))
        .child(
            div()
                .min_w(px(0.))
                .truncate()
                .text_color(theme.secondary)
                .child(value.into()),
        )
        .into_any_element()
}

/// A name over a smaller line under it, and whatever ends the row.
pub(super) fn detail(
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    trailing: impl IntoIterator<Item = AnyElement>,
    theme: Theme,
) -> Div {
    line()
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .child(div().truncate().child(title.into()))
                .child(
                    div()
                        .truncate()
                        .text_size(px(FOOTNOTE))
                        .text_color(theme.secondary)
                        .child(detail.into()),
                ),
        )
        .children(trailing)
}

/// A switch drawn for `on`.
pub(super) fn switch(on: bool, theme: Theme) -> Div {
    let (width, height) = SWITCH;
    let knob = height - KNOB_INSET * 2.;
    div()
        .flex_none()
        .w(px(width))
        .h(px(height))
        .rounded(px(height))
        .p(px(KNOB_INSET))
        .flex()
        .when(on, |track| track.justify_end().bg(theme.accent))
        .when(!on, |track| track.bg(theme.track))
        .child(
            div()
                .size(px(knob))
                .rounded(px(knob))
                .bg(gpui::white())
                .shadow_sm(),
        )
}

/// A row that is a switch: a click anywhere on it flips it.
pub(super) fn toggle(
    id: impl Into<SharedString>,
    name: impl Into<SharedString>,
    on: bool,
    enabled: bool,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
    change: impl Fn(&mut SettingsWindow, bool, &mut Context<SettingsWindow>) + 'static,
) -> AnyElement {
    let id: SharedString = id.into();
    let name: SharedString = name.into();
    let row = line()
        .id(ElementId::Name(format!("toggle-{id}").into()))
        .debug_selector(move || format!("toggle-{id}"))
        .role(Role::Switch)
        .aria_label(name.clone())
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .child(label(name))
        .child(switch(on, theme));
    if enabled {
        ring(row, theme)
            .on_click(cx.listener(move |this, _, _, cx| change(this, !on, cx)))
            .into_any_element()
    } else {
        row.opacity(0.45).into_any_element()
    }
}

/// A push button.
pub(super) fn button(
    id: &'static str,
    title: impl Into<SharedString>,
    enabled: bool,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
    act: impl Fn(&mut SettingsWindow, &mut Context<SettingsWindow>) + 'static,
) -> AnyElement {
    let title: SharedString = title.into();
    let button = div()
        .id(ElementId::Name(format!("button-{id}").into()))
        .debug_selector(move || format!("button-{id}"))
        .role(Role::Button)
        .aria_label(title.clone())
        .flex_none()
        .h(px(CONTROL + 4.))
        .px(px(10.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(CONTROL_RADIUS + 1.))
        .border_2()
        .border_color(gpui::transparent_black())
        .bg(theme.control)
        .child(title);
    if enabled {
        ring(button, theme)
            .active(move |style| style.bg(theme.pressed))
            .on_click(cx.listener(move |this, _, _, cx| act(this, cx)))
            .into_any_element()
    } else {
        button.text_color(theme.tertiary).into_any_element()
    }
}

/// A row ending in a pop-up of `options`; `selected` is shown. Choosing one
/// calls `pick` with its index.
#[allow(clippy::too_many_arguments)]
pub(super) fn picker(
    view: &SettingsWindow,
    id: &'static str,
    name: &str,
    options: Vec<SharedString>,
    selected: usize,
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
    pick: impl Fn(&mut SettingsWindow, usize, &mut Context<SettingsWindow>) + 'static,
) -> AnyElement {
    let open = view.menu == Some(id);
    let shown = options.get(selected).cloned().unwrap_or_default();
    let chip = ring(
        div()
            .id(ElementId::Name(format!("picker-{id}").into()))
            .debug_selector(move || format!("picker-{id}"))
            .role(Role::Button)
            .aria_label(SharedString::from(format!("{name}: {shown}")))
            .flex_none()
            .h(px(CONTROL + 4.))
            .pl(px(10.))
            .pr(px(6.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded(px(CONTROL_RADIUS + 1.))
            .border_2()
            .border_color(gpui::transparent_black())
            .bg(theme.control)
            .child(shown)
            .child(icon("updown.svg", 10., theme.secondary)),
        theme,
    )
    .active(move |style| style.bg(theme.pressed))
    .on_click(cx.listener(move |this, _, _, cx| this.toggle_menu(id, cx)));
    let pick = Rc::new(pick);
    let menu = div()
        .id(ElementId::Name(format!("menu-{id}").into()))
        .role(Role::Menu)
        .min_w(px(MENU_WIDTH))
        .py(px(4.))
        .rounded(px(8.))
        .bg(theme.menu)
        .border_1()
        .border_color(theme.separator)
        .shadow_lg()
        .on_mouse_down_out(cx.listener(move |this, _, _, cx| this.dismiss_menu(id, cx)))
        .children(options.into_iter().enumerate().map(|(index, title)| {
            let pick = Rc::clone(&pick);
            let accent = theme.accent;
            let on_accent = crate::panel::theme::on(accent);
            div()
                .id(ElementId::Name(format!("menu-{id}-{index}").into()))
                .debug_selector(move || format!("menu-{id}-{index}"))
                .role(Role::MenuItem)
                .aria_label(title.clone())
                .tab_index(0)
                .cursor_pointer()
                .mx(px(4.))
                .h(px(24.))
                .px(px(6.))
                .rounded(px(5.))
                .flex()
                .items_center()
                .gap(px(6.))
                .hover(move |item| item.bg(accent).text_color(on_accent))
                .focus_visible(move |item| item.bg(accent).text_color(on_accent))
                .child(div().w(px(12.)).when(index == selected, |slot| {
                    slot.child(icon("check.svg", 10., theme.text))
                }))
                .child(title)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.menu = None;
                    pick(this, index, cx);
                    cx.notify();
                }))
        }));
    line()
        .child(label(name.to_owned()))
        .child(
            // Under the pop-up, right edges aligned; drawn after the page
            // so the rows below do not cover it.
            div().relative().child(chip).when(open, |anchor| {
                anchor.child(
                    deferred(div().absolute().top(px(CONTROL + 8.)).right_0().child(menu))
                        .with_priority(1),
                )
            }),
        )
        .into_any_element()
}

/// A row with a number and a step down and a step up beside it.
#[allow(clippy::too_many_arguments)]
pub(super) fn stepper(
    id: &'static str,
    name: &str,
    shown: impl Into<SharedString>,
    can: (bool, bool),
    theme: Theme,
    cx: &mut Context<SettingsWindow>,
    step: impl Fn(&mut SettingsWindow, bool, &mut Context<SettingsWindow>) + 'static,
) -> AnyElement {
    let step = Rc::new(step);
    let buttons: Vec<AnyElement> = [
        (false, "minus.svg", "Decrease", can.0),
        (true, "plus.svg", "Increase", can.1),
    ]
    .into_iter()
    .map(|(up, glyph, verb, enabled)| {
        let key = format!("step-{id}-{}", if up { "up" } else { "down" });
        let selector = key.clone();
        let button = div()
            .id(ElementId::Name(key.into()))
            .debug_selector(move || selector.clone())
            .role(Role::Button)
            .aria_label(SharedString::from(format!("{verb} {name}")))
            .size(px(CONTROL + 4.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(CONTROL_RADIUS + 1.))
            .border_2()
            .border_color(gpui::transparent_black())
            .child(icon(
                glyph,
                10.,
                if enabled { theme.text } else { theme.tertiary },
            ));
        if enabled {
            let step = Rc::clone(&step);
            ring(button, theme)
                .active(move |style| style.bg(theme.pressed))
                .on_click(cx.listener(move |this, _, _, cx| step(this, up, cx)))
                .into_any_element()
        } else {
            button.into_any_element()
        }
    })
    .collect();
    line()
        .child(label(name.to_owned()))
        .child(
            div()
                .min_w(px(48.))
                .flex()
                .justify_end()
                .child(shown.into()),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .rounded(px(CONTROL_RADIUS + 1.))
                .bg(theme.control)
                .children(buttons),
        )
        .into_any_element()
}

/// One of the bundled monochrome glyphs, tinted.
pub(super) fn icon(path: &'static str, size: f32, color: Rgba) -> impl IntoElement {
    svg()
        .path(path)
        .size(px(size))
        .flex_none()
        .text_color(color)
}

/// A filled circle of `color`.
pub(super) fn dot(color: Rgba, size: f32) -> Div {
    div().flex_none().size(px(size)).rounded(px(size)).bg(color)
}

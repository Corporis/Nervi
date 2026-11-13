//! Hover text: what Swift's `.help(...)` shows on every control and cell.

use gpui::{AnyView, App, Context, IntoElement, Render, SharedString, Window, div, prelude::*, px};

use super::theme::Theme;

/// The widest a tooltip grows before it wraps.
const MAX_WIDTH: f32 = 320.;

struct Tooltip {
    text: SharedString,
}

impl Render for Tooltip {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::for_window(window);
        div()
            .max_w(px(MAX_WIDTH))
            .px_2()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(theme.rule)
            .bg(theme.surface)
            .text_color(theme.foreground)
            .text_size(px(11.))
            .child(self.text.clone())
    }
}

/// A tooltip builder for `.tooltip(...)` that shows `text`.
pub(super) fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let text = text.into();
    move |_, cx| {
        let text = text.clone();
        cx.new(|_| Tooltip { text }).into()
    }
}

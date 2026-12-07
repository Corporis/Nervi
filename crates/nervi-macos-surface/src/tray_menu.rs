//! The menu shown by either desktop status item.
use crate::{
    keep_awake::{self, Pause},
    panel::theme::Theme,
};
use gpui::{Context, FocusHandle, KeyDownEvent, Role, Window, div, prelude::*, px};

#[derive(Clone, Copy)]
enum Item {
    Show,
    KeepAwake,
    Settings,
    About,
    Quit,
    Back,
    Pause(Pause),
}
impl Item {
    fn title(self) -> &'static str {
        match self {
            Self::Show => "Show Panel",
            Self::KeepAwake => "Keep Awake",
            Self::Settings => "Settings…",
            Self::About => "About Nervi",
            Self::Quit => "Quit Nervi",
            Self::Back => "Back",
            Self::Pause(p) => p.title(),
        }
    }
}
pub(crate) const SIZE: (f32, f32) = (220., 197.);
const MAIN: &[Item] = &[
    Item::Show,
    Item::KeepAwake,
    Item::Settings,
    Item::About,
    Item::Quit,
];
pub(crate) struct TrayMenu {
    headline: String,
    focus: FocusHandle,
    submenu: bool,
    selected: usize,
}

impl TrayMenu {
    pub(crate) fn new(headline: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        cx.observe_window_activation(window, |_, window, _| {
            if !window.is_window_active() {
                window.remove_window();
            }
        })
        .detach();
        Self {
            headline,
            focus,
            submenu: false,
            selected: 0,
        }
    }
    fn items(&self) -> Vec<Item> {
        if self.submenu {
            std::iter::once(Item::Back)
                .chain(Pause::ALL.map(Item::Pause))
                .collect()
        } else {
            MAIN.to_vec()
        }
    }
    fn choose(&mut self, item: Item, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(item, Item::KeepAwake | Item::Back) {
            self.submenu = matches!(item, Item::KeepAwake);
            self.selected = 1;
            cx.notify();
            return;
        }
        window.remove_window();
        cx.defer(move |cx| match item {
            Item::Show => {
                cx.activate(true);
                crate::app::show_panel(cx);
            }
            Item::Settings => crate::app::show_settings(cx),
            Item::About => crate::settings::show_section(cx, crate::settings::Section::About),
            Item::Quit => cx.quit(),
            Item::Pause(pause) => keep_awake::pause(cx, pause),
            Item::KeepAwake | Item::Back => {}
        });
    }
    pub(crate) fn update_headline(&mut self, title: String, cx: &mut Context<Self>) {
        self.headline = title;
        cx.notify();
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let items = self.items();
        match event.keystroke.key.as_str() {
            "up" => self.selected = (self.selected + items.len() - 1) % items.len(),
            "down" => self.selected = (self.selected + 1) % items.len(),
            "enter" | "space" => self.choose(items[self.selected], window, cx),
            "right" if matches!(items[self.selected], Item::KeepAwake) => {
                self.choose(Item::KeepAwake, window, cx)
            }
            "left" | "escape" if self.submenu => self.choose(Item::Back, window, cx),
            "escape" => window.remove_window(),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}
impl Render for TrayMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::for_window(window, cx);
        div()
            .id("tray-menu")
            .size_full()
            .flex()
            .flex_col()
            .p(px(6.))
            .bg(theme.surface)
            .text_color(theme.foreground)
            .text_size(px(13.))
            .role(Role::Menu)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(
                div()
                    .h(px(27.))
                    .px(px(7.))
                    .text_color(theme.secondary)
                    .child(if self.submenu {
                        "Keep Awake".to_owned()
                    } else {
                        self.headline.clone()
                    }),
            )
            .children(self.items().into_iter().enumerate().map(|(index, item)| {
                let label = item.title();
                div()
                    .id(label)
                    .role(Role::MenuItem)
                    .aria_label(label)
                    .h(px(30.))
                    .px(px(7.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .rounded(px(4.))
                    .cursor_pointer()
                    .when(self.selected == index, |d| d.bg(theme.selected))
                    .hover(move |d| d.bg(theme.hover))
                    .child(label)
                    .when(matches!(item, Item::KeepAwake), |d| d.child("›"))
                    .on_click(cx.listener(move |this, _, window, cx| this.choose(item, window, cx)))
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[gpui::test]
    fn submenu_and_escape_follow_the_focused_item(cx: &mut gpui::TestAppContext) {
        let (menu, cx) = cx.add_window_view(|window, cx| TrayMenu::new("Ready".into(), window, cx));
        cx.simulate_keystrokes("down right");
        cx.update(|_, cx| {
            let menu = menu.read(cx);
            assert!(menu.submenu);
            assert_eq!(menu.items()[menu.selected].title(), Pause::HalfHour.title());
        });
        cx.simulate_keystrokes("down escape");
        cx.update(|_, cx| {
            let menu = menu.read(cx);
            assert!(!menu.submenu);
            assert_eq!(menu.items()[menu.selected].title(), "Keep Awake");
        });
        cx.simulate_keystrokes("escape");
    }
}

use gpui::{App, Context, Window, div, prelude::*, rgb};
use nervi_surface_core::{
    action::{self, Clipboard, RowAction, ShellOpener},
    display::{activity_text, age_label},
    filter::StatusFilter,
    store::JobsStore,
};
use nervi_windows_surface::{
    flyout::sections, platform::theme, settings::Settings, tray::icon::Theme,
};
use std::path::Path;
use time::OffsetDateTime;

pub(super) struct Panel {
    pub(super) store: JobsStore,
    pub(super) settings: Settings,
    pub(super) message: String,
    pub(super) expanded: Option<String>,
    pub(super) panel_size: (f32, f32),
}

struct Desktop;
impl ShellOpener for Desktop {
    fn open_url(&self, url: &str) -> bool {
        opener::open(url).is_ok()
    }
    fn open_path(&self, path: &Path) -> bool {
        opener::open(path).is_ok()
    }
}

struct Pasteboard<'a>(&'a App);
impl Clipboard for Pasteboard<'_> {
    fn set_text(&mut self, text: &str) -> bool {
        self.0
            .write_to_clipboard(gpui::ClipboardItem::new_string(text.to_owned()));
        true
    }
}

impl Panel {
    pub(super) fn act(
        &mut self,
        id: &str,
        action: RowAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(job) = self.store.snapshot().jobs.iter().find(|job| job.id == id) {
            let outcome = action::perform(job, action, &Desktop, &mut Pasteboard(cx));
            self.message = outcome.message;
            if outcome.opened {
                window.remove_window();
            } else {
                cx.notify();
            }
        }
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.store.snapshot();
        let dark = theme::apps() == Theme::Dark;
        let (bg, fg, muted) = if dark {
            (0x202126, 0xf3f3f5, 0xbfc3c9)
        } else {
            (0xf9fafb, 0x17191b, 0x495563)
        };
        let mut list = div()
            .id("jobs")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2();
        let now = OffsetDateTime::now_utc();
        for section in sections::of(
            &snapshot.jobs,
            self.settings.group_mode,
            StatusFilter::All,
            now,
        ) {
            if !section.title.is_empty() {
                list = list.child(div().text_sm().text_color(rgb(muted)).child(section.title));
            }
            for index in section.jobs {
                let job = &snapshot.jobs[index];
                let id = job.id.clone();
                let mut row = div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .id(("details", index))
                            .cursor_pointer()
                            .child(job.name.clone())
                            .on_click(cx.listener(move |panel, _, _, cx| {
                                panel.expanded = if panel.expanded.as_ref() == Some(&id) {
                                    None
                                } else {
                                    Some(id.clone())
                                };
                                cx.notify();
                            })),
                    )
                    .child(div().text_sm().child(format!(
                        "{} · {}",
                        job.extensions.hub.status_label,
                        activity_text(job)
                    )));
                let age = age_label(now, job);
                if !age.is_empty() && age != "-" {
                    row = row.child(div().text_sm().text_color(rgb(muted)).child(age));
                }
                if self.expanded.as_ref() != Some(&job.id) {
                    list = list.child(row);
                    continue;
                }
                for detail in [
                    job.context.workspace.as_deref(),
                    Some(job.alias.as_str()),
                    job.location
                        .as_ref()
                        .and_then(|loc| loc.focus_hint.as_deref().or(loc.open_url.as_deref())),
                ]
                .into_iter()
                .flatten()
                .filter(|s| !s.is_empty())
                {
                    row = row.child(
                        div()
                            .text_sm()
                            .text_color(rgb(muted))
                            .child(detail.to_owned()),
                    );
                }
                if let Some(prompt) = &job.extensions.last_prompt {
                    row = row.child(div().text_sm().text_color(rgb(muted)).child(prompt.clone()));
                }
                let mut buttons = div().flex().gap_3();
                for (n, (label, action)) in [
                    ("Open", RowAction::Open),
                    ("Copy", RowAction::Copy),
                    ("Log", RowAction::Log),
                ]
                .into_iter()
                .enumerate()
                {
                    let id = job.id.clone();
                    buttons = buttons.child(
                        div()
                            .id(("action", index * 3 + n))
                            .text_sm()
                            .cursor_pointer()
                            .child(label)
                            .on_click(cx.listener(move |panel, _, win, cx| {
                                panel.act(&id, action, win, cx)
                            })),
                    );
                }
                row = row.child(buttons);
                for entry in job.timeline.iter().rev().take(5) {
                    row = row.child(
                        div()
                            .text_sm()
                            .text_color(rgb(muted))
                            .child(entry.title.clone()),
                    );
                }
                list = list.child(row);
            }
        }
        let title = if snapshot.offline {
            "Hub offline".to_string()
        } else if snapshot.jobs.is_empty() {
            "No active jobs".into()
        } else {
            let tally = snapshot.summary.tally();
            let running = tally.running + tally.monitor;
            let attention = tally.problem + tally.attention;
            if attention > 0 {
                format!("{running} running · {attention} need you")
            } else {
                format!("{running} running")
            }
        };
        let mut header = div().flex().justify_between().child(title);
        if snapshot.offline {
            header = header.child(
                div()
                    .id("retry")
                    .cursor_pointer()
                    .child("Retry")
                    .on_click(cx.listener(|panel, _, _, _| panel.store.retry_now())),
            );
        }
        div()
            .size_full()
            .p_3()
            .bg(rgb(bg))
            .text_color(rgb(fg))
            .flex()
            .flex_col()
            .gap_3()
            .child(header)
            .child(list)
            .child(self.message.clone())
    }
}

//! What an expanded row shows (Swift `ExpandableSubjectRow.detailBlock`),
//! and the "Subtasks N" label of an open group.
//!
//! GPUI has no selectable text, so every value copies itself on click.

use gpui::{
    AnyElement, ClipboardItem, Context, Div, FontWeight, SharedString, Stateful, div, prelude::*,
    px,
};
use nerve_surface_core::{
    action::RowAction,
    display::is_status_phrase,
    frame::{JobAction, JobView},
};

use super::{
    Panel, clock, hook,
    list::{is_member, row_id},
    row::icon_button,
    theme::Theme,
    tooltip::tip,
};
use crate::preferences::MemberVisibility;

/// Where details start: under the row's columns, past the dot.
const DETAILS_INSET: f32 = 40.;
/// A member's details sit one tree level further in.
const MEMBER_EXTRA_INSET: f32 = 14.;
const PROMPT_LINES: usize = 4;
const VALUE_LINES: usize = 2;
const RECENT_ENTRIES: usize = 5;
const LABEL_WIDTH: f32 = 56.;
const TIME_WIDTH: f32 = 52.;
const COPY_HINT: &str = "Click to copy";
const COPIED: &str = "Copied";

fn section_label(title: &str, theme: Theme) -> Div {
    div()
        .flex()
        .gap(px(6.))
        .pt(px(2.))
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.tertiary)
        .child(title.to_uppercase())
}

/// Swift's hint for a group with nothing to list under the current setting.
fn empty_subtasks_hint(visibility: MemberVisibility) -> &'static str {
    match visibility {
        MemberVisibility::Never => "Subtasks hidden (Settings → Batch members: Groups only)",
        MemberVisibility::Attention => "No problem/attention subtasks",
        MemberVisibility::All => "No subtasks reported",
    }
}

/// "Doing": the producer's own words for the current step, unless they only
/// name a status (Swift `detailBlock`). Not [`detail_activity`]: that reads
/// the hub's activity, which an ask title may have replaced, and Doing keeps
/// the step itself; both drop the same phrases through [`is_status_phrase`].
///
/// [`detail_activity`]: nerve_surface_core::display::detail_activity
fn doing(job: &JobView) -> Option<&str> {
    let current = job.current.as_ref()?;
    let text = current
        .summary
        .as_deref()
        .or(current.name.as_deref())?
        .trim();
    (!text.is_empty() && !is_status_phrase(text)).then_some(text)
}

/// The label/value rows under the prompt, in Swift's order.
fn meta_fields(job: &JobView) -> Vec<(&'static str, String)> {
    let project = job
        .context
        .project
        .as_deref()
        .filter(|project| !project.is_empty() && *project != job.name);
    let alias = Some(job.alias.as_str()).filter(|alias| !alias.is_empty());
    [
        ("Doing", doing(job).map(str::to_owned)),
        ("Project", project.map(str::to_owned)),
        ("Machine", alias.map(str::to_owned)),
        ("Updated", job.updated_at.map(clock::date_time)),
    ]
    .into_iter()
    .filter_map(|(label, value)| Some((label, value?)))
    .collect()
}

impl Panel {
    pub(super) fn subtasks(&self, count: usize, theme: Theme, cx: &Context<Self>) -> Div {
        let inset = div().pl(px(DETAILS_INSET)).pr_4().py_1();
        if count > 0 {
            return inset.child(
                section_label("Subtasks", theme)
                    .child(div().text_color(theme.tertiary).child(count.to_string())),
            );
        }
        let visibility = cx
            .global::<crate::preferences::Preferences>()
            .panel_member_visibility;
        inset
            .text_size(px(10.))
            .text_color(theme.tertiary)
            .child(empty_subtasks_hint(visibility))
    }

    pub(super) fn details(&self, job: &JobView, theme: Theme, cx: &Context<Self>) -> Div {
        let inset = DETAILS_INSET
            + if is_member(job) {
                MEMBER_EXTRA_INSET
            } else {
                0.
            };
        let id = row_id(job);
        div()
            .flex()
            .flex_col()
            .gap_1()
            .pl(px(inset))
            .pr(px(10.))
            .pb(px(9.))
            .text_size(px(11.))
            .child(section_label("Details", theme))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .rounded_md()
                    .bg(theme.group_fill)
                    .children(
                        job.extensions
                            .last_prompt
                            .as_deref()
                            .map(|prompt| prompt_block(&id, prompt, theme, cx).into_any_element()),
                    )
                    .children(meta_fields(job).into_iter().map(|(label, value)| {
                        meta_row(&id, label, value, theme, cx).into_any_element()
                    }))
                    .children(self.action_buttons(job, theme, cx))
                    .children(recent_block(job, theme)),
            )
    }

    /// One button per declared action core maps to a row action.
    fn action_buttons(
        &self,
        job: &JobView,
        theme: Theme,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let buttons: Vec<Stateful<Div>> = job
            .actions
            .iter()
            .filter_map(|action| Some((action, RowAction::from_kind(&action.kind)?)))
            .map(|(action, kind)| self.action_button(job, action, kind, theme, cx))
            .collect();
        (!buttons.is_empty()).then(|| div().flex().pt_1().children(buttons).into_any_element())
    }

    fn action_button(
        &self,
        job: &JobView,
        action: &JobAction,
        kind: RowAction,
        theme: Theme,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let (icon, help): (&'static str, SharedString) = match kind {
            RowAction::Open => ("open.svg", hook::open_title(job, cx)),
            RowAction::Copy => ("copy.svg", action.title.clone().into()),
            RowAction::Log => ("log.svg", action.title.clone().into()),
        };
        let id = format!("{}#action-{}", row_id(job), action.id);
        icon_button(id, icon, help.clone(), theme)
            .tooltip(tip(help))
            .on_click(self.row_action(job, kind, cx))
    }

    pub(super) fn copied(&mut self, cx: &mut Context<Self>) {
        self.message = Some((COPIED.into(), std::time::Instant::now()));
        cx.notify();
    }
}

/// A value that copies itself: GPUI text cannot be selected.
fn copyable(
    id: String,
    value: String,
    lines: usize,
    theme: Theme,
    cx: &Context<Panel>,
) -> Stateful<Div> {
    let copy = value.clone();
    div()
        .id(SharedString::from(id))
        .flex_1()
        .min_w_0()
        .line_clamp(lines)
        .text_color(theme.secondary)
        .cursor_pointer()
        .tooltip(tip(COPY_HINT))
        .on_click(cx.listener(move |panel, _, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
            panel.copied(cx);
        }))
        .child(value)
}

fn prompt_block(row: &SharedString, prompt: &str, theme: Theme, cx: &Context<Panel>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .pb(px(2.))
        .child(
            div()
                .text_size(px(10.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.tertiary)
                .child("Prompt"),
        )
        .child(copyable(
            format!("{row}#prompt"),
            prompt.to_owned(),
            PROMPT_LINES,
            theme,
            cx,
        ))
}

fn meta_row(
    row: &SharedString,
    label: &'static str,
    value: String,
    theme: Theme,
    cx: &Context<Panel>,
) -> Div {
    div()
        .flex()
        .gap_2()
        .child(
            div()
                .w(px(LABEL_WIDTH))
                .flex_none()
                .text_color(theme.tertiary)
                .child(label),
        )
        .child(copyable(
            format!("{row}#{label}"),
            value,
            VALUE_LINES,
            theme,
            cx,
        ))
}

/// The newest timeline entries, each with its time of day.
fn recent_block(job: &JobView, theme: Theme) -> Option<AnyElement> {
    let entries = clock::recent(&job.timeline, RECENT_ENTRIES);
    if entries.is_empty() {
        return None;
    }
    let rows = entries.into_iter().map(|entry| {
        div()
            .flex()
            .gap_2()
            .child(
                div()
                    .w(px(TIME_WIDTH))
                    .flex_none()
                    .text_size(px(10.))
                    .text_color(theme.tertiary)
                    .child(entry.at.map(clock::time_of_day).unwrap_or_default()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .line_clamp(VALUE_LINES)
                    .text_color(theme.secondary)
                    .child(entry.title.clone()),
            )
    });
    Some(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .mt_1()
            .pt_1()
            .border_t_1()
            .border_color(theme.rule)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(10.))
                    .text_color(theme.tertiary)
                    .child("Recent"),
            )
            .children(rows)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use nerve_surface_core::testkit;
    use serde_json::json;

    fn labels(job: &JobView) -> Vec<&'static str> {
        meta_fields(job)
            .into_iter()
            .map(|(label, _)| label)
            .collect()
    }

    #[test]
    fn project_shows_only_when_it_differs_from_the_name() {
        let same = testkit::job(
            json!({"id": "a", "name": "nerve", "context": {"project": "nerve"}, "updatedAt": "2026-07-19T12:00:00Z"}),
        );
        assert_eq!(labels(&same), ["Updated"]);
        let other = testkit::job(json!({
            "id": "a", "name": "fix bug", "alias": "studio", "context": {"project": "nerve"},
            "updatedAt": "2026-07-19T12:00:00Z"
        }));
        assert_eq!(labels(&other), ["Project", "Machine", "Updated"]);
    }

    #[test]
    fn doing_skips_a_summary_that_only_names_the_status() {
        let busy = testkit::job(
            json!({"id": "a", "current": {"type": "tool", "summary": "Edit main.rs"}}),
        );
        assert_eq!(doing(&busy), Some("Edit main.rs"));
        let phrase =
            testkit::job(json!({"id": "a", "current": {"type": "tool", "summary": "Running"}}));
        assert_eq!(doing(&phrase), None);
        let named = testkit::job(json!({"id": "a", "current": {"type": "tool", "name": "Bash"}}));
        assert_eq!(doing(&named), Some("Bash"));
    }

    #[test]
    fn an_empty_group_says_why_for_each_member_setting() {
        assert!(empty_subtasks_hint(MemberVisibility::Never).contains("hidden"));
        assert_eq!(
            empty_subtasks_hint(MemberVisibility::Attention),
            "No problem/attention subtasks"
        );
        assert_eq!(
            empty_subtasks_hint(MemberVisibility::All),
            "No subtasks reported"
        );
    }
}

//! What an expanded row shows, and the "Subtasks N" label of an open group.
//!
//! GPUI has no selectable text, so every value copies itself on click.

use gpui::{
    AnyElement, ClipboardItem, Context, Div, FontWeight, SharedString, Stateful, div, prelude::*,
    px,
};
use nervi_surface_core::{
    action::RowAction,
    display::is_status_phrase,
    frame::{JobAction, JobView},
};

use super::{
    Panel, clock, hook,
    list::{is_member, row_id},
    row::{icon_button, text_inset},
    theme::Theme,
    tooltip::tip,
};
use crate::preferences::MemberVisibility;

const PROMPT_LINES: usize = 4;
const VALUE_LINES: usize = 2;
const RECENT_ENTRIES: usize = 5;
const LABEL_WIDTH: f32 = 56.;
const TIME_WIDTH: f32 = 52.;
const COPY_HINT: &str = "Click to copy";
const COPIED: &str = "Copied";

/// A details label, in the case every details label uses.
fn section_label(title: &str, theme: Theme) -> Div {
    div()
        .flex()
        .gap(px(6.))
        .pt(px(2.))
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.tertiary)
        .child(title.to_owned())
}

/// A value's label, or "Copied" in the accent right after a click copied it.
fn value_label(label: &'static str, copied: bool, theme: Theme) -> Div {
    let text = if copied { COPIED } else { label };
    div()
        .text_color(if copied { theme.accent } else { theme.tertiary })
        .child(text)
}

/// A value's hover text: all of it, since the row shows only a few lines.
fn copy_hint(value: &str) -> String {
    format!("{value}\n\n{COPY_HINT}")
}

/// The hint for a group with nothing to list under the current setting.
fn empty_subtasks_hint(visibility: MemberVisibility) -> &'static str {
    match visibility {
        MemberVisibility::Never => "Subtasks hidden (Settings → Batch members: Groups only)",
        MemberVisibility::Attention => "No problem/attention subtasks",
        MemberVisibility::All => "No subtasks reported",
    }
}

/// "Doing": the producer's own words for the current step, unless they only
/// name a status. Not [`detail_activity`]: that reads
/// the hub's activity, which an ask title may have replaced, and Doing keeps
/// the step itself; both drop the same phrases through [`is_status_phrase`].
///
/// [`detail_activity`]: nervi_surface_core::display::detail_activity
fn doing(job: &JobView) -> Option<&str> {
    let current = job.current.as_ref()?;
    let text = current
        .summary
        .as_deref()
        .or(current.name.as_deref())?
        .trim();
    (!text.is_empty() && !is_status_phrase(text)).then_some(text)
}

/// The label/value rows under the prompt, in the order they are shown.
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
    /// `group` is the open group the label counts the members of.
    pub(super) fn subtasks(
        &self,
        group: &JobView,
        count: usize,
        theme: Theme,
        cx: &Context<Self>,
    ) -> Div {
        let inset = div().pl(px(text_inset(group, false))).pr_4().py_1();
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
        let inset = text_inset(job, is_member(job));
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
                    .children(job.extensions.last_prompt.as_deref().map(|prompt| {
                        let copied = self.just_copied(&value_id(&id, PROMPT));
                        prompt_block(&id, prompt, copied, theme, cx).into_any_element()
                    }))
                    .children(meta_fields(job).into_iter().map(|(label, value)| {
                        let copied = self.just_copied(&value_id(&id, label));
                        meta_row(&id, label, value, copied, theme, cx).into_any_element()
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
        let (icon, help, key): (&'static str, SharedString, &str) = match kind {
            RowAction::Open => ("open.svg", hook::open_title(job, cx), "⏎"),
            RowAction::Copy => (
                "copy.svg",
                action.title.clone().into(),
                if cfg!(windows) { "Ctrl+C" } else { "⌘C" },
            ),
            RowAction::Log => (
                "log.svg",
                action.title.clone().into(),
                if cfg!(windows) { "Ctrl+L" } else { "⌘L" },
            ),
        };
        let id = format!("{}#action-{}", row_id(job), action.id);
        icon_button(id, icon, help.clone(), theme)
            .tooltip(tip(format!("{help} ({key})")))
            .on_click(self.row_action(job, kind, cx))
    }
}

const PROMPT: &str = "Prompt";

/// The element id of a details value, which is also what "Copied" tracks.
fn value_id(row: &SharedString, label: &str) -> String {
    format!("{row}#{label}")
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
    let id = SharedString::from(id);
    let copied = id.clone();
    div()
        .id(id)
        .flex_1()
        .min_w_0()
        .line_clamp(lines)
        .text_color(theme.secondary)
        .cursor_pointer()
        .tooltip(tip(copy_hint(&value)))
        .on_click(cx.listener(move |panel, _, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
            panel.copied(copied.clone(), cx);
        }))
        .child(value)
}

fn prompt_block(
    row: &SharedString,
    prompt: &str,
    copied: bool,
    theme: Theme,
    cx: &Context<Panel>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .pb(px(2.))
        .child(
            value_label(PROMPT, copied, theme)
                .text_size(px(10.))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(copyable(
            value_id(row, PROMPT),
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
    copied: bool,
    theme: Theme,
    cx: &Context<Panel>,
) -> Div {
    div()
        .flex()
        .gap_2()
        .child(
            value_label(label, copied, theme)
                .w(px(LABEL_WIDTH))
                .flex_none(),
        )
        .child(copyable(
            value_id(row, label),
            value,
            VALUE_LINES,
            theme,
            cx,
        ))
}

/// The newest timeline entries, each with its time of day — or its date,
/// when it is not from today — and all of it on hover.
fn recent_block(job: &JobView, theme: Theme) -> Option<AnyElement> {
    let entries = clock::recent(&job.timeline, RECENT_ENTRIES);
    if entries.is_empty() {
        return None;
    }
    let row = row_id(job);
    let today = clock::Today::now();
    let rows = entries.into_iter().enumerate().map(|(index, entry)| {
        let hint = match entry.at {
            Some(at) => format!("{}\n{}", clock::date_time(at), entry.title),
            None => entry.title.clone(),
        };
        div()
            .id(SharedString::from(format!("{row}#recent-{index}")))
            .flex()
            .gap_2()
            .tooltip(tip(hint))
            .child(
                div()
                    .w(px(TIME_WIDTH))
                    .flex_none()
                    .text_size(px(10.))
                    .text_color(theme.timestamp)
                    .child(entry.at.map(|at| today.stamp(at)).unwrap_or_default()),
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
            .child(section_label("Recent", theme).pt(px(0.)))
            .children(rows)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use nervi_surface_core::testkit;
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
            json!({"id": "a", "name": "nervi", "context": {"project": "nervi"}, "updatedAt": "2026-07-19T12:00:00Z"}),
        );
        assert_eq!(labels(&same), ["Updated"]);
        let other = testkit::job(json!({
            "id": "a", "name": "fix bug", "alias": "studio", "context": {"project": "nervi"},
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

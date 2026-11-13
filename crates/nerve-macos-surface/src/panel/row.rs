//! One job row: tree marker, status dot, the columns that open the job, the
//! details toggle, and an attention row's quick Open.

use gpui::{
    App, ClickEvent, Context, Div, FontWeight, Rgba, Role, SharedString, Stateful, Window, div,
    prelude::*, px, rgb, svg,
};
use nerve_surface_core::{
    action::RowAction,
    display::{MISSING, detail_activity, elapsed_label, elapsed_since, status_label},
    frame::JobView,
    status::StatusClass,
};
use time::OffsetDateTime;

use super::{
    Panel, hook,
    list::{group_open, is_group, row_id},
    theme::Theme,
    tooltip::tip,
};
use crate::preferences::{Palette, Preferences};

const ROW_HEIGHT: f32 = 30.;
pub(super) const SLOT_SIZE: f32 = 28.;
pub(super) const ICON_SIZE: f32 = 14.;
const DOT_SIZE: f32 = 14.;
const CHEVRON_SIZE: f32 = 12.;
const ROOT_INDENT: f32 = 12.;
/// Swift indents a subtask 14 points per level.
const MEMBER_INDENT: f32 = 26.;
/// Where the separator starts: past the dot slot.
const RULE_INSET: f32 = 36.;
const MONOSPACE: &str = "Menlo";
/// Swift draws the tree marker on a child row as `arrow.turn.down.right`.
const CHILD_MARKER: &str = "↳";

/// The colour of a status dot or count on this background.
pub(super) fn status_color(palette: Palette, class: StatusClass, dark: bool) -> Rgba {
    let color = palette.shown(class, dark);
    rgb(u32::from_be_bytes([0, color.r, color.g, color.b]))
}

/// A row column, in the order Settings lists them.
#[derive(Clone, Copy)]
enum Column {
    Name,
    Activity,
    Machine,
    Updated,
}

impl Column {
    const ALL: [Self; 4] = [Self::Name, Self::Activity, Self::Machine, Self::Updated];

    fn title(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Activity => "Activity",
            Self::Machine => "Machine",
            Self::Updated => "Updated",
        }
    }

    fn text(self, job: &JobView, now: OffsetDateTime) -> String {
        match self {
            Self::Name if job.name.is_empty() => job.id.clone(),
            Self::Name => job.name.clone(),
            Self::Activity => detail_activity(job).to_owned(),
            Self::Machine => job.alias.clone(),
            Self::Updated => elapsed_since(job)
                .map_or_else(|| MISSING.to_string(), |since| elapsed_label(now, since)),
        }
    }

    /// `(ideal, min)` width; `None` for the column that takes what is left.
    fn width(self) -> Option<(f32, f32)> {
        match self {
            Self::Name => Some((108., 72.)),
            Self::Activity => None,
            Self::Machine => Some((72., 72.)),
            Self::Updated => Some((72., 56.)),
        }
    }
}

/// The columns Settings shows, with what each says for `job`.
fn visible_cells(job: &JobView, now: OffsetDateTime, cx: &App) -> Vec<(Column, String)> {
    let shown = cx.global::<Preferences>().panel_columns;
    Column::ALL
        .into_iter()
        .zip(shown)
        .filter(|(_, shown)| *shown)
        .map(|(column, _)| (column, column.text(job, now)))
        .collect()
}

/// What VoiceOver reads: the status, then every visible column.
fn accessibility_label(job: &JobView, cells: &[(Column, String)]) -> String {
    std::iter::once(status_label(job))
        .chain(cells.iter().map(|(_, text)| text.as_str()))
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

fn expand_hint(group: bool, open: bool) -> &'static str {
    match (group, open) {
        (true, true) => "Collapse subtasks and details",
        (true, false) => "Expand subtasks and details",
        (false, true) => "Collapse details",
        (false, false) => "Expand details",
    }
}

impl Panel {
    pub(super) fn row(
        &self,
        job: &JobView,
        member: bool,
        now: OffsetDateTime,
        theme: Theme,
        cx: &Context<Self>,
    ) -> Div {
        div()
            .when(member, |row| row.bg(theme.group_fill))
            .child(self.row_line(job, member, now, theme, cx))
            .child(div().ml(px(RULE_INSET)).h(px(0.5)).bg(theme.rule))
    }

    fn row_line(
        &self,
        job: &JobView,
        member: bool,
        now: OffsetDateTime,
        theme: Theme,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = row_id(job);
        let open = self.expanded.as_ref() == Some(&id)
            || group_open(&self.snapshot.jobs, job, self.expanded.as_ref());
        let focused = self.focused.as_ref() == Some(&id);
        let cells = visible_cells(job, now, cx);
        let color = status_color(self.palette, StatusClass::of(job), theme.dark);

        div()
            .id(id.clone())
            .role(Role::Row)
            .aria_label(accessibility_label(job, &cells))
            .aria_expanded(open)
            .aria_selected(focused)
            .when(focused, |row| row.aria_active_descendant())
            .when(focused, |row| row.bg(theme.focus))
            .when(open && !focused, |row| row.bg(theme.hover))
            .when(!focused, |row| row.hover(move |row| row.bg(theme.hover)))
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(ROW_HEIGHT))
            .pl(px(if member { MEMBER_INDENT } else { ROOT_INDENT }))
            .pr(px(12.))
            .children(tree_marker(job, member, open, theme))
            .child(status_dot(&id, StatusClass::of(job), color, theme))
            .child(self.columns(job, cells, theme, cx))
            .child(self.details_toggle(job, open, theme, cx))
            .children(self.quick_open(job, theme, cx))
    }

    /// The columns are one button: clicking them opens the job (Swift `onJump`).
    fn columns(
        &self,
        job: &JobView,
        cells: Vec<(Column, String)>,
        theme: Theme,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = row_id(job);
        let title = hook::open_title(job, cx);
        div()
            .id(SharedString::from(format!("{id}#open")))
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .tooltip(tip(title))
            .on_click(self.row_action(job, RowAction::Open, cx))
            .children(cells.into_iter().filter_map(|(column, text)| {
                let skip = matches!(column, Column::Activity) && text.is_empty();
                (!skip).then(|| cell(&id, column, text, theme))
            }))
    }

    fn details_toggle(
        &self,
        job: &JobView,
        open: bool,
        theme: Theme,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = row_id(job);
        let toggled = id.clone();
        icon_button(
            format!("{id}#details"),
            if open { "down.svg" } else { "right.svg" },
            "Details",
            theme,
        )
        .tooltip(tip(expand_hint(is_group(job), open)))
        .aria_expanded(open)
        .on_click(cx.listener(move |panel, _, _, cx| panel.toggle_details(toggled.clone(), cx)))
    }

    /// Only a job that needs attention spends a column on Open, and only
    /// when it declares one (Swift `openAction`).
    fn quick_open(&self, job: &JobView, theme: Theme, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let declares_open = job
            .actions
            .iter()
            .any(|action| RowAction::from_kind(&action.kind) == Some(RowAction::Open));
        if StatusClass::of(job) != StatusClass::Attention || !declares_open {
            return None;
        }
        let title = hook::open_title(job, cx);
        Some(
            icon_button(
                format!("{}#quick-open", row_id(job)),
                "open.svg",
                title.clone(),
                theme,
            )
            .tooltip(tip(title))
            .on_click(self.row_action(job, RowAction::Open, cx)),
        )
    }

    /// A click that runs `action` for `job` through the installed hook.
    pub(super) fn row_action(
        &self,
        job: &JobView,
        action: RowAction,
        cx: &Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let job = job.clone();
        cx.listener(move |panel, _, window, cx| panel.run_row_action(&job, action, window, cx))
    }
}

/// The disclosure chevron on a group, `↳` on a child, nothing on a leaf.
fn tree_marker(job: &JobView, member: bool, open: bool, theme: Theme) -> Option<Div> {
    let marker = if member {
        slot()
            .text_color(theme.tertiary)
            .text_size(px(ICON_SIZE))
            .child(CHILD_MARKER)
    } else if is_group(job) {
        slot().child(
            svg()
                .path(if open { "down.svg" } else { "right.svg" })
                .size(px(CHEVRON_SIZE))
                .text_color(theme.tertiary),
        )
    } else {
        return None;
    };
    Some(marker)
}

fn slot() -> Div {
    div()
        .size(px(SLOT_SIZE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
}

fn status_dot(row: &SharedString, status: StatusClass, color: Rgba, theme: Theme) -> Stateful<Div> {
    div()
        .id(SharedString::from(format!("{row}#status")))
        .size(px(SLOT_SIZE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .aria_label(status.title())
        .tooltip(tip(status.title()))
        .child(
            div()
                .size(px(DOT_SIZE))
                .rounded_full()
                .bg(color)
                .border(px(0.5))
                .border_color(theme.rule),
        )
}

/// A borderless 28-point icon control, Swift's `PanelIconButton`.
pub(super) fn icon_button(
    id: impl Into<SharedString>,
    icon: &'static str,
    label: impl Into<SharedString>,
    theme: Theme,
) -> Stateful<Div> {
    div()
        .id(id.into())
        .role(Role::Button)
        .aria_label(label)
        .size(px(SLOT_SIZE))
        .flex_none()
        .rounded_md()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |button| button.bg(theme.hover))
        .child(
            svg()
                .path(icon)
                .size(px(ICON_SIZE))
                .text_color(theme.secondary),
        )
}

/// One column's text, with its full value (or its title) on hover.
fn cell(row: &SharedString, column: Column, text: String, theme: Theme) -> Stateful<Div> {
    let help = if text.is_empty() {
        column.title().to_owned()
    } else {
        text.clone()
    };
    let base = div()
        .id(SharedString::from(format!("{row}#{}", column.title())))
        .truncate()
        .tooltip(tip(help))
        .when(text.is_empty(), |cell| cell.opacity(0.35));
    let sized = match column.width() {
        Some((ideal, min)) => base.w(px(ideal)).min_w(px(min)),
        None => base.flex_1().min_w_0(),
    };
    match column {
        Column::Name => sized.font_weight(FontWeight::MEDIUM),
        Column::Activity => sized.text_color(theme.secondary).text_size(px(11.)),
        Column::Machine | Column::Updated => sized
            .text_color(theme.secondary)
            .text_size(px(10.))
            .font_family(MONOSPACE),
    }
    .child(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nerve_surface_core::testkit;
    use serde_json::json;

    #[test]
    fn the_row_label_reads_the_status_then_every_visible_column() {
        let job = testkit::job(json!({"id": "a", "name": "nerve", "current": {"type": "tool"}}));
        let cells = vec![
            (Column::Name, "nerve".to_owned()),
            (Column::Activity, String::new()),
            (Column::Updated, "5m".to_owned()),
        ];
        assert_eq!(accessibility_label(&job, &cells), "Running, nerve, 5m");
    }

    #[test]
    fn the_details_hint_names_subtasks_only_on_a_group() {
        assert_eq!(expand_hint(true, false), "Expand subtasks and details");
        assert_eq!(expand_hint(false, true), "Collapse details");
    }
}

//! One job row: tree marker, status dot, the columns that open the job, the
//! details toggle, and an attention row's quick Open.

use gpui::{
    App, ClickEvent, Context, Div, FontWeight, Rgba, Role, SharedString, Stateful, Window, div,
    prelude::*, px, rgb, svg,
};
use nervi_surface_core::{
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

pub(crate) const ROW_HEIGHT: f32 = 52.;
pub(super) const SLOT_SIZE: f32 = 28.;
pub(super) const ICON_SIZE: f32 = 14.;
const DOT_SIZE: f32 = 10.;
const GROUP_MARK_SIZE: f32 = 12.;
const ROOT_INDENT: f32 = 12.;
/// A subtask sits 14 points further in than a root.
const MEMBER_INDENT: f32 = 26.;
/// The space between a row's slots and columns.
const ROW_GAP: f32 = 8.;
use super::MONOSPACE;
/// The tree marker on a child row.
const CHILD_MARKER: &str = "↳";

/// The colour of a status dot or count on this background.
pub(crate) fn status_color(palette: Palette, class: StatusClass, dark: bool) -> Rgba {
    let color = palette.shown(class, dark);
    rgb(u32::from_be_bytes([0, color.r, color.g, color.b]))
}

/// A row field, in the order Settings lists them.
#[derive(Clone, Copy)]
pub(crate) enum Column {
    Name,
    Activity,
    Machine,
    Updated,
}

impl Column {
    pub(crate) const ALL: [Self; 4] = [Self::Name, Self::Activity, Self::Machine, Self::Updated];

    pub(crate) fn title(self) -> &'static str {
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

    /// `(ideal, min)` width. Name and activity share the remaining space.
    pub(crate) fn width(self) -> Option<(f32, f32)> {
        match self {
            Self::Name | Self::Activity => None,
            Self::Machine => Some((72., 0.)),
            Self::Updated => Some((34., 28.)),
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
    /// `open_column`: some visible row has a quick Open, so every row keeps
    /// its slot and the columns before it line up.
    pub(super) fn row(
        &self,
        job: &JobView,
        member: bool,
        open_column: bool,
        now: OffsetDateTime,
        theme: Theme,
        cx: &Context<Self>,
    ) -> Div {
        div()
            .when(member, |row| row.bg(theme.group_fill))
            .child(self.row_line(job, member, open_column, now, theme, cx))
            .child(
                div()
                    .ml(px(text_inset(job, member)))
                    .h(px(0.5))
                    .bg(theme.rule),
            )
    }

    fn row_line(
        &self,
        job: &JobView,
        member: bool,
        open_column: bool,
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
            .mx(px(8.))
            .rounded(px(9.))
            .when(StatusClass::of(job) == StatusClass::Attention, |row| {
                row.bg(Rgba { a: 0.11, ..color })
            })
            .when(focused, |row| row.bg(theme.focus))
            .when(open && !focused, |row| row.bg(theme.hover))
            .when(!focused, |row| row.hover(move |row| row.bg(theme.hover)))
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .h(px(ROW_HEIGHT))
            .pl(px(if member { MEMBER_INDENT } else { ROOT_INDENT }) - px(8.))
            .pr(px(4.))
            .children(tree_marker(job, member, open, theme))
            .child(status_dot(&id, job, color, theme))
            .child(
                self.columns(job, cells, theme, cx)
                    .when(job.extensions.hub.source_offline(), |columns| {
                        columns.opacity(OFFLINE_OPACITY)
                    }),
            )
            .child(self.details_toggle(job, open, theme, cx))
            .children(
                self.quick_open(job, theme, cx)
                    .map(IntoElement::into_any_element)
                    .or_else(|| open_column.then(|| slot().into_any_element())),
            )
    }

    /// The columns are one button: clicking them opens the job.
    fn columns(
        &self,
        job: &JobView,
        cells: Vec<(Column, String)>,
        theme: Theme,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = row_id(job);
        let title = hook::open_title(job, cx);
        let class = StatusClass::of(job);
        let ink = theme.status_ink(status_color(self.palette, class, theme.dark));
        let (primary, metadata): (Vec<_>, Vec<_>) = cells
            .into_iter()
            .partition(|(column, _)| matches!(column, Column::Name | Column::Activity));
        let has_primary = primary.iter().any(|(_, text)| !text.is_empty());
        div()
            .id(SharedString::from(format!("{id}#open")))
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .cursor_pointer()
            .tooltip(tip(format!("{title} (⏎)")))
            .on_click(self.row_action(job, RowAction::Open, cx))
            .when(has_primary, |row| {
                row.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .children(
                            primary
                                .into_iter()
                                .filter(|(_, text)| !text.is_empty())
                                .map(|(column, text)| cell(&id, column, text, theme)),
                        ),
                )
            })
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .when(has_primary, |meta| {
                        meta.max_w(gpui::relative(0.48)).items_end()
                    })
                    .when(!has_primary, |meta| meta.flex_1())
                    .child(
                        div()
                            .max_w_full()
                            .truncate()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ink)
                            .child(class.title()),
                    )
                    .when(!metadata.is_empty(), |meta| {
                        meta.child(
                            div().flex().max_w_full().min_w_0().gap(px(4.)).children(
                                metadata
                                    .into_iter()
                                    .map(|(column, text)| cell(&id, column, text, theme)),
                            ),
                        )
                    }),
            )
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
        .tooltip(tip(format!("{} (Space)", expand_hint(is_group(job), open))))
        .aria_expanded(open)
        .on_click(cx.listener(move |panel, _, _, cx| panel.toggle_details(toggled.clone(), cx)))
    }

    /// Only a job that needs attention spends a column on Open, and only
    /// when it declares one.
    fn quick_open(&self, job: &JobView, theme: Theme, cx: &Context<Self>) -> Option<Stateful<Div>> {
        if !has_quick_open(job) {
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
            .tooltip(tip(format!("{title} (⏎)")))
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

/// Whether `job`'s row carries a quick Open: it needs attention and declares
/// Open.
pub(super) fn has_quick_open(job: &JobView) -> bool {
    StatusClass::of(job) == StatusClass::Attention
        && job
            .actions
            .iter()
            .any(|action| RowAction::from_kind(&action.kind) == Some(RowAction::Open))
}

/// How strongly a row whose machine dropped off is drawn: its status is the
/// last one received, not live.
const OFFLINE_OPACITY: f32 = 0.55;

/// Where a row's first column starts: past its indent, tree marker and dot.
/// The separator under it and its details start there too.
pub(super) fn text_inset(job: &JobView, member: bool) -> f32 {
    let indent = if member { MEMBER_INDENT } else { ROOT_INDENT };
    let marker = if member || is_group(job) {
        SLOT_SIZE + ROW_GAP
    } else {
        0.
    };
    indent + marker + SLOT_SIZE + ROW_GAP
}

/// A stack mark on a group, `↳` on a child, nothing on a leaf. The group's
/// one chevron is its details toggle.
fn tree_marker(job: &JobView, member: bool, open: bool, theme: Theme) -> Option<Div> {
    let marker = if member {
        slot()
            .text_color(theme.tertiary)
            .text_size(px(ICON_SIZE))
            .child(CHILD_MARKER)
    } else if is_group(job) {
        slot().child(
            svg()
                .path("group.svg")
                .size(px(GROUP_MARK_SIZE))
                .text_color(if open {
                    theme.secondary
                } else {
                    theme.tertiary
                }),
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

/// The status dot. A job whose machine dropped off keeps its colour, faded,
/// and says why in its hover text (the hub's label: "Running · Offline").
fn status_dot(row: &SharedString, job: &JobView, color: Rgba, theme: Theme) -> Stateful<Div> {
    let offline = job.extensions.hub.source_offline();
    let title: SharedString = if offline && !status_label(job).is_empty() {
        status_label(job).to_owned().into()
    } else {
        StatusClass::of(job).title().into()
    };
    div()
        .id(SharedString::from(format!("{row}#status")))
        .size(px(SLOT_SIZE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .aria_label(title.clone())
        .tooltip(tip(title))
        .child(
            div()
                .size(px(DOT_SIZE))
                .rounded_full()
                .bg(color)
                .border(px(0.5))
                .border_color(theme.rule)
                .when(offline, |dot| dot.opacity(OFFLINE_OPACITY)),
        )
}

/// A borderless 28-point icon control.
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
        .tab_index(0)
        .cursor_pointer()
        .hover(move |button| button.bg(theme.hover))
        .focus_visible(move |button| button.bg(theme.focus))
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
        None => base.w_full().min_w_0(),
    };
    match column {
        Column::Name => sized.text_size(px(14.)).font_weight(FontWeight::SEMIBOLD),
        Column::Activity => sized.text_color(theme.secondary).text_size(px(12.)),
        Column::Machine | Column::Updated => sized
            .text_color(theme.secondary)
            .text_size(px(11.))
            .text_right()
            .font_family(MONOSPACE),
    }
    .child(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nervi_surface_core::testkit;
    use serde_json::json;

    #[test]
    fn the_row_label_reads_the_status_then_every_visible_column() {
        let job = testkit::job(json!({"id": "a", "name": "nervi", "current": {"type": "tool"}}));
        let cells = vec![
            (Column::Name, "nervi".to_owned()),
            (Column::Activity, String::new()),
            (Column::Updated, "5m".to_owned()),
        ];
        assert_eq!(accessibility_label(&job, &cells), "Running, nervi, 5m");
    }

    #[test]
    fn rules_and_details_start_where_the_row_s_text_starts() {
        let leaf = testkit::job(json!({"id": "a"}));
        let group = testkit::job(json!({"id": "g", "extensions": {"role": "group"}}));
        let member =
            testkit::job(json!({"id": "m", "extensions": {"role": "member", "groupId": "g"}}));
        assert_eq!(text_inset(&leaf, false), 48.);
        assert_eq!(text_inset(&group, false), 84.);
        assert_eq!(text_inset(&member, true), 98.);
    }

    #[test]
    fn only_an_attention_row_that_declares_open_has_a_quick_open() {
        let open = json!([{"id": "open", "title": "Open", "kind": "open", "state": "available"}]);
        let asking = testkit::job(json!({
            "id": "a", "attention": {"level": "urgent", "reason": "input"}, "actions": open
        }));
        let running = testkit::job(json!({"id": "r", "actions": open}));
        let silent =
            testkit::job(json!({"id": "s", "attention": {"level": "urgent", "reason": "input"}}));
        assert!(has_quick_open(&asking));
        assert!(!has_quick_open(&running));
        assert!(!has_quick_open(&silent));
    }

    #[test]
    fn the_details_hint_names_subtasks_only_on_a_group() {
        assert_eq!(expand_hint(true, false), "Expand subtasks and details");
        assert_eq!(expand_hint(false, true), "Collapse details");
    }
}

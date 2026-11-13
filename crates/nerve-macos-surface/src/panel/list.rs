//! What the panel lists, in which order, and how the keyboard moves through it.
//!
//! Pure: no window, no `Context`. The hub supplies the order, the status and
//! the section of every job (CLAUDE.md invariant 7); grouping here only adds
//! headings and regroups the hub's order. [`sections`] is the panel's one
//! definition of that order, so anything that must match the list — the
//! ribbon, say — reads it from here rather than re-deriving it.

use gpui::SharedString;
use nerve_surface_core::{
    filter::StatusFilter, frame::JobView, group::group_by_machine, status::StatusClass,
};
use time::OffsetDateTime;

use crate::preferences::{GroupMode, MemberVisibility};

const MEMBER: &str = "member";
const GROUP: &str = "group";
/// The hub's priority sections (`extensions.hub.section`), in panel order.
/// Swift titles them "Needs you", "Active" and "Turn complete" and hides
/// all three headings: each only repeats what the row dots say.
const PRIORITY_SECTIONS: [&str; 3] = ["attention", "active", "recent"];

/// One line of the panel.
pub(super) enum PanelItem<'a> {
    Heading(String),
    /// A job, and whether it is a member drawn under its open group.
    Job(&'a JobView, bool),
    /// The "Subtasks N" label of an open group: how many members it shows.
    Subtasks(usize),
    /// The details of an expanded row, or of an open group after its members.
    Details(&'a JobView),
}

/// One heading's worth of root rows (members excluded), in panel order.
pub(crate) struct Section {
    pub(crate) title: Option<String>,
    pub(crate) roots: Vec<usize>,
}

/// The panel's order of root rows, by heading, as indices into `jobs`.
pub(crate) fn sections(jobs: &[JobView], grouping: GroupMode, now: OffsetDateTime) -> Vec<Section> {
    let roots = |indices: Vec<usize>| -> Vec<usize> {
        indices
            .into_iter()
            .filter(|&index| !is_member(&jobs[index]))
            .collect()
    };
    let untitled = |indices: Vec<usize>| Section {
        title: None,
        roots: roots(indices),
    };
    match grouping {
        GroupMode::Machine => group_by_machine(jobs, now, StatusFilter::All)
            .into_iter()
            .map(|section| Section {
                title: Some(section.title),
                roots: roots(section.jobs),
            })
            .filter(|section| !section.roots.is_empty())
            .collect(),
        GroupMode::Status => vec![untitled(bucketed(jobs, &StatusClass::ALL, |job, class| {
            StatusClass::of(job) == *class
        }))],
        GroupMode::Priority => vec![untitled(priority_order(jobs))],
    }
}

/// Attention, then active, then recent, each in hub order. A section this
/// build does not know goes last rather than out of the list.
fn priority_order(jobs: &[JobView]) -> Vec<usize> {
    let known = |job: &JobView| PRIORITY_SECTIONS.contains(&job.extensions.hub.section.as_str());
    let mut order = bucketed(jobs, &PRIORITY_SECTIONS, |job, section| {
        job.extensions.hub.section == *section
    });
    order.extend((0..jobs.len()).filter(|&index| !known(&jobs[index])));
    order
}

/// Indices of `jobs`, bucket by bucket, hub order within each bucket.
fn bucketed<B>(
    jobs: &[JobView],
    buckets: &[B],
    admits: impl Fn(&JobView, &B) -> bool,
) -> Vec<usize> {
    buckets
        .iter()
        .flat_map(|bucket| {
            jobs.iter()
                .enumerate()
                .filter(|(_, job)| admits(job, bucket))
                .map(|(index, _)| index)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Every line of the panel: headings, roots, open groups' members, details.
pub(super) fn items<'a>(
    jobs: &'a [JobView],
    sections: Vec<Section>,
    members: MemberVisibility,
    expanded: Option<&SharedString>,
) -> Vec<PanelItem<'a>> {
    let mut result = Vec::new();
    for section in sections {
        result.extend(section.title.map(PanelItem::Heading));
        for root in section.roots.into_iter().map(|index| &jobs[index]) {
            result.push(PanelItem::Job(root, false));
            if group_open(jobs, root, expanded) {
                push_group(&mut result, jobs, root, members, expanded);
            } else if expanded == Some(&row_id(root)) {
                result.push(PanelItem::Details(root));
            }
        }
    }
    result
}

/// An open group: its subtasks label, its visible members, its own details.
fn push_group<'a>(
    result: &mut Vec<PanelItem<'a>>,
    jobs: &'a [JobView],
    group: &'a JobView,
    visibility: MemberVisibility,
    expanded: Option<&SharedString>,
) {
    let members: Vec<&JobView> = jobs
        .iter()
        .filter(|member| member_of(member, group))
        .filter(|member| visibility.shows(StatusClass::of(member)))
        .collect();
    result.push(PanelItem::Subtasks(members.len()));
    for member in members {
        result.push(PanelItem::Job(member, true));
        if expanded == Some(&row_id(member)) {
            result.push(PanelItem::Details(member));
        }
    }
    result.push(PanelItem::Details(group));
}

/// A group whose own row or one of whose members is the expanded row.
pub(super) fn group_open(jobs: &[JobView], job: &JobView, expanded: Option<&SharedString>) -> bool {
    let Some(expanded) = expanded else {
        return false;
    };
    is_group(job)
        && (*expanded == row_id(job)
            || jobs
                .iter()
                .any(|member| member_of(member, job) && row_id(member) == *expanded))
}

pub(super) fn is_group(job: &JobView) -> bool {
    job.extensions.hub.role == GROUP
}

pub(crate) fn is_member(job: &JobView) -> bool {
    job.extensions.hub.role == MEMBER
}

pub(super) fn member_of(member: &JobView, group: &JobView) -> bool {
    is_member(member)
        && member.extensions.hub.machine_group == group.extensions.hub.machine_group
        && member.extensions.hub.group_id.as_deref() == Some(group.id.as_str())
}

/// A row's identity across frames: the same id on two machines is two rows.
pub(super) fn row_id(job: &JobView) -> SharedString {
    format!("{}/{}", job.extensions.hub.machine_group, job.id).into()
}

/// A focusable row: its position among all items, and its id.
pub(super) type JobRow = (usize, SharedString);

/// The job rows of `items`, in order; nothing else takes focus.
pub(super) fn job_rows(items: &[PanelItem<'_>]) -> Vec<JobRow> {
    items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| match item {
            PanelItem::Job(job, _) => Some((index, row_id(job))),
            _ => None,
        })
        .collect()
}

/// Where the row `id` sits among all items, to scroll it into view.
pub(super) fn row_index(items: &[PanelItem<'_>], id: &SharedString) -> Option<usize> {
    job_rows(items)
        .into_iter()
        .find_map(|(index, row)| (row == *id).then_some(index))
}

#[derive(Clone, Copy)]
pub(super) enum Step {
    Up,
    Down,
}

/// Where an arrow key moves focus. With nothing focused, up starts at the
/// bottom and down at the top; both stop at the ends.
pub(super) fn step<'r>(
    rows: &'r [JobRow],
    focused: Option<&SharedString>,
    step: Step,
) -> Option<&'r JobRow> {
    let last = rows.len().checked_sub(1)?;
    let current = position(rows, focused);
    let next = match step {
        Step::Up => current.map_or(last, |index| index.saturating_sub(1)),
        Step::Down => current.map_or(0, |index| (index + 1).min(last)),
    };
    rows.get(next)
}

/// The row Enter or Space acts on: the focused one, else the first.
pub(super) fn activated<'r>(
    rows: &'r [JobRow],
    focused: Option<&SharedString>,
) -> Option<&'r JobRow> {
    rows.get(position(rows, focused).unwrap_or(0))
}

fn position(rows: &[JobRow], focused: Option<&SharedString>) -> Option<usize> {
    let focused = focused?;
    rows.iter().position(|(_, id)| id == focused)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nerve_surface_core::testkit;
    use serde_json::json;

    fn jobs() -> Vec<JobView> {
        testkit::jobs(json!([
            {"id": "batch", "machineId": "m", "extensions": {"role": "group"}},
            {"id": "one", "machineId": "m", "extensions": {"role": "member", "groupId": "batch"},
             "outcome": "failure", "lifecycle": "ended"},
            {"id": "solo", "machineId": "m"}
        ]))
    }

    fn ids(items: &[PanelItem<'_>]) -> Vec<String> {
        items
            .iter()
            .map(|item| match item {
                PanelItem::Heading(title) => format!("# {title}"),
                PanelItem::Job(job, true) => format!("  {}", job.id),
                PanelItem::Job(job, false) => job.id.clone(),
                PanelItem::Subtasks(count) => format!("subtasks {count}"),
                PanelItem::Details(job) => format!("details {}", job.id),
            })
            .collect()
    }

    fn priority(jobs: &[JobView]) -> Vec<&str> {
        let sections = sections(jobs, GroupMode::Priority, OffsetDateTime::now_utc());
        sections[0]
            .roots
            .iter()
            .map(|&index| jobs[index].id.as_str())
            .collect()
    }

    #[test]
    fn members_and_details_appear_only_under_their_open_group() {
        let jobs = jobs();
        let now = OffsetDateTime::now_utc();
        let order = || sections(&jobs, GroupMode::Priority, now);
        let closed = items(&jobs, order(), MemberVisibility::All, None);
        assert_eq!(ids(&closed), ["batch", "solo"]);

        let group = row_id(&jobs[0]);
        let open = items(&jobs, order(), MemberVisibility::All, Some(&group));
        assert_eq!(
            ids(&open),
            ["batch", "subtasks 1", "  one", "details batch", "solo"]
        );

        let member = row_id(&jobs[1]);
        let child = items(&jobs, order(), MemberVisibility::All, Some(&member));
        assert_eq!(
            ids(&child),
            [
                "batch",
                "subtasks 1",
                "  one",
                "details one",
                "details batch",
                "solo"
            ]
        );

        let hidden = items(&jobs, order(), MemberVisibility::Never, Some(&group));
        assert_eq!(
            ids(&hidden),
            ["batch", "subtasks 0", "details batch", "solo"]
        );

        let solo = row_id(&jobs[2]);
        let leaf = items(&jobs, order(), MemberVisibility::All, Some(&solo));
        assert_eq!(ids(&leaf), ["batch", "solo", "details solo"]);
    }

    #[test]
    fn a_revealed_member_is_found_under_its_opened_group() {
        let jobs = jobs();
        let order = sections(&jobs, GroupMode::Priority, OffsetDateTime::now_utc());
        let member = row_id(&jobs[1]);
        let open = items(&jobs, order, MemberVisibility::All, Some(&member));
        assert_eq!(row_index(&open, &member), Some(2));
        assert_eq!(row_index(&open, &"m/missing".into()), None);
    }

    #[test]
    fn priority_follows_the_hub_section_then_hub_order_within_it() {
        let jobs = testkit::jobs(json!([
            {"id": "done", "lifecycle": "ended", "outcome": "success"},
            {"id": "busy", "current": {"type": "tool"}},
            {"id": "failed", "outcome": "failure", "lifecycle": "ended"},
            {"id": "busy-too", "current": {"type": "thinking"}}
        ]));
        let sections: Vec<&str> = jobs
            .iter()
            .map(|job| job.extensions.hub.section.as_str())
            .collect();
        assert_eq!(sections, ["recent", "active", "attention", "active"]);
        assert_eq!(priority(&jobs), ["failed", "busy", "busy-too", "done"]);
    }

    #[test]
    fn a_section_this_build_does_not_know_stays_in_the_list_last() {
        let mut jobs = testkit::jobs(json!([{"id": "odd"}, {"id": "busy"}]));
        jobs[0].extensions.hub.section = "someday".into();
        assert_eq!(priority(&jobs), ["busy", "odd"]);
    }

    #[test]
    fn arrows_stop_at_the_ends_and_start_from_either_end() {
        let rows: Vec<JobRow> = vec![(0, "a".into()), (2, "b".into()), (3, "c".into())];
        let id = |row: Option<&JobRow>| row.map(|(_, id)| id.to_string());

        assert_eq!(id(step(&rows, None, Step::Up)).as_deref(), Some("c"));
        assert_eq!(id(step(&rows, None, Step::Down)).as_deref(), Some("a"));
        assert_eq!(
            id(step(&rows, Some(&"a".into()), Step::Up)).as_deref(),
            Some("a")
        );
        assert_eq!(
            id(step(&rows, Some(&"c".into()), Step::Down)).as_deref(),
            Some("c")
        );
        assert_eq!(
            id(step(&rows, Some(&"a".into()), Step::Down)).as_deref(),
            Some("b")
        );
        assert!(step(&[], None, Step::Down).is_none());

        assert_eq!(id(activated(&rows, None)).as_deref(), Some("a"));
        assert_eq!(
            id(activated(&rows, Some(&"c".into()))).as_deref(),
            Some("c")
        );
    }
}

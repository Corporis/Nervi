//! Row words: a busy turn keeps its own summary; the status word follows the reason.

use nervi_surface_core::display::{
    activity_text, detail_activity, elapsed_label, elapsed_since, is_status_phrase,
    seconds_until_label_changes,
};
use nervi_surface_core::frame::{JobView, WireTime};
use serde_json::json;
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

fn job(value: serde_json::Value) -> JobView {
    nervi_surface_core::testkit::job(value)
}

#[test]
fn a_busy_turn_shows_its_summary_not_the_ask_title() {
    let row = job(json!({
        "id": "j",
        "current": { "type": " tool ", "summary": "cargo test" },
        "attention": { "level": "required", "title": "Approve", "reason": "approval" }
    }));
    assert_eq!(activity_text(&row), "cargo test");
}

#[test]
fn a_row_with_a_status_label_does_not_repeat_it_as_activity() {
    let finished = job(json!({
        "id": "done",
        "current": { "type": "completed", "summary": "Turn complete" }
    }));
    assert_eq!(activity_text(&finished), "Turn complete");
    assert_eq!(detail_activity(&finished), "");

    let asking = job(json!({
        "id": "ask",
        "attention": { "level": "required", "title": " approval NEEDED ", "reason": "approval" }
    }));
    assert_eq!(detail_activity(&asking), "");

    let busy = job(json!({
        "id": "busy",
        "current": { "type": "tool", "summary": "cargo test" }
    }));
    assert_eq!(detail_activity(&busy), "cargo test");
}

#[test]
fn a_status_phrase_is_recognised_whatever_its_case_or_padding() {
    assert!(is_status_phrase(" Turn Complete "));
    assert!(is_status_phrase("running"));
    assert!(!is_status_phrase("Edit main.rs"));
    assert!(!is_status_phrase(""));
}

fn at(raw: &str) -> OffsetDateTime {
    OffsetDateTime::parse(raw, &Rfc3339).unwrap()
}

#[test]
fn the_frame_carries_a_jobs_start_and_end() {
    let ended = job(json!({
        "id": "e", "lifecycle": "ended",
        "startedAt": "2026-07-19T11:00:00Z", "endedAt": "2026-07-19T12:00:00.750Z"
    }));
    assert_eq!(
        ended.started_at.map(WireTime::instant),
        Some(at("2026-07-19T11:00:00Z"))
    );
    assert_eq!(
        ended.ended_at.map(WireTime::instant),
        Some(at("2026-07-19T12:00:00Z"))
    );
}

#[test]
fn elapsed_time_counts_from_the_end_of_an_ended_job_else_from_its_start() {
    let fields = |lifecycle: &str| {
        job(json!({
            "id": "j", "lifecycle": lifecycle,
            "createdAt": "2026-07-19T10:00:00Z", "startedAt": "2026-07-19T11:00:00Z",
            "endedAt": "2026-07-19T12:00:00Z", "updatedAt": "2026-07-19T12:30:00Z"
        }))
    };
    let since = |job: &JobView| elapsed_since(job).map(WireTime::instant);
    assert_eq!(since(&fields("ended")), Some(at("2026-07-19T12:00:00Z")));
    assert_eq!(since(&fields("active")), Some(at("2026-07-19T11:00:00Z")));

    // An ended job with no end, and a job with no start, fall back to the
    // start, then to the last update.
    let no_end = job(json!({
        "id": "j", "lifecycle": "ended",
        "startedAt": "2026-07-19T11:00:00Z", "updatedAt": "2026-07-19T12:30:00Z"
    }));
    assert_eq!(since(&no_end), Some(at("2026-07-19T11:00:00Z")));
    let bare = job(json!({"id": "j", "updatedAt": "2026-07-19T12:30:00Z"}));
    assert_eq!(since(&bare), Some(at("2026-07-19T12:30:00Z")));
    assert_eq!(since(&job(json!({"id": "j"}))), None);
}

#[test]
fn elapsed_labels_climb_one_ladder_and_never_go_negative() {
    let since = job(json!({"id": "j", "updatedAt": "2026-07-19T12:00:00Z"}))
        .updated_at
        .unwrap();
    let now = at("2026-07-19T12:00:00Z");
    assert_eq!(elapsed_label(now - Duration::seconds(5), since), "0s");
    assert_eq!(elapsed_label(now + Duration::seconds(59), since), "59s");
    assert_eq!(elapsed_label(now + Duration::minutes(10), since), "10m");
    assert_eq!(elapsed_label(now + Duration::hours(3), since), "3h");
    assert_eq!(elapsed_label(now + Duration::days(2), since), "2d");
}

#[test]
fn a_label_next_changes_on_its_own_unit() {
    let since = job(json!({"id": "j", "updatedAt": "2026-07-19T12:00:00Z"}))
        .updated_at
        .unwrap();
    let now = at("2026-07-19T12:00:00Z");
    let wait = |after: Duration| seconds_until_label_changes(now + after, since);
    assert_eq!(wait(Duration::seconds(-5)), 1);
    assert_eq!(wait(Duration::seconds(30)), 1);
    assert_eq!(wait(Duration::seconds(90)), 30, "2m at 120s");
    assert_eq!(wait(Duration::minutes(90)), 1_800, "2h at 120m");
    assert_eq!(wait(Duration::days(2)), 86_400);
}

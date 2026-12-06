use nervi_hub::{
    lifecycle::SurfaceRoster, lifecycle::roster::ClientPreferences, notification::Notifications,
    projection::project_json, sse::ChangeSignal,
};
use serde_json::json;
fn preferences(enabled: bool) -> ClientPreferences {
    serde_json::from_value(json!({"enabled":enabled})).unwrap()
}
fn ask(level: &str) -> serde_json::Value {
    json!([project_json(
        json!({"id":"codex:s","attention":{"level":level,"reason":"approval"}})
    )])
}
#[test]
fn every_enabled_instance_is_told_and_reconnect_does_not_replay() {
    let roster = SurfaceRoster::new(ChangeSignal::new());
    roster.configure_client("mac".into(), preferences(true));
    roster.configure_client("cordis".into(), preferences(true));
    roster.configure_client("code".into(), preferences(true));
    let mac = roster.subscribe_client("macos", "mac", true);
    let _cordis = roster.subscribe_client("cordis", "cordis", true);
    let _code = roster.subscribe_client("vscode", "code", true);
    let mut policy = Notifications::default();
    let events = policy.evaluate(&ask("suggested"), &roster);
    let targets: Vec<_> = events.iter().map(|event| event["target"].clone()).collect();
    assert_eq!(targets, [json!("code"), json!("cordis"), json!("mac")]);
    assert!(policy.evaluate(&ask("suggested"), &roster).is_empty());
    drop(mac);
    let _mac = roster.subscribe_client("macos", "mac", true);
    assert!(policy.evaluate(&ask("suggested"), &roster).is_empty());
    assert_eq!(policy.evaluate(&ask("required"), &roster).len(), 3);
    assert!(policy.evaluate(&ask("suggested"), &roster).is_empty());
    assert!(policy.evaluate(&ask("required"), &roster).is_empty());
}
#[test]
fn all_targets_capable_enabled_instances_only_and_wait_is_silent() {
    let roster = SurfaceRoster::new(ChangeSignal::new());
    roster.configure_client("a".into(), preferences(true));
    roster.configure_client("b".into(), preferences(false));
    roster.configure_client("c".into(), preferences(true));
    let _a = roster.subscribe_client("cordis", "a", true);
    let _b = roster.subscribe_client("macos", "b", true);
    let _c = roster.subscribe_client("vscode", "c", false);
    let mut policy = Notifications::default();
    assert_eq!(policy.evaluate(&ask("required"), &roster).len(), 1);
    let wait = json!([project_json(
        json!({"id":"codex:wait","attention":{"level":"required","reason":"resource"}})
    )]);
    assert!(policy.evaluate(&wait, &roster).is_empty());
}

#[test]
fn repeated_connections_share_one_executor_and_dedupe_expires_only_after_a_new_transition() {
    let roster = SurfaceRoster::new(ChangeSignal::new());
    roster.configure_client("same".into(), preferences(true));
    let first = roster.subscribe_client("vscode", "same", true);
    let _overlap = roster.subscribe_client("vscode", "same", true);
    let mut policy = Notifications::default();
    let now = std::time::Instant::now();
    let events = policy.evaluate_frame_at(&ask("required"), &json!([]), &roster, now);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["connectionId"], first.connection_id());
    policy.evaluate_frame_at(&json!([]), &json!([]), &roster, now);
    assert!(
        policy
            .evaluate_frame_at(
                &ask("required"),
                &json!([]),
                &roster,
                now + std::time::Duration::from_secs(119)
            )
            .is_empty()
    );
    policy.evaluate_frame_at(
        &json!([]),
        &json!([]),
        &roster,
        now + std::time::Duration::from_secs(120),
    );
    assert_eq!(
        policy
            .evaluate_frame_at(
                &ask("required"),
                &json!([]),
                &roster,
                now + std::time::Duration::from_secs(121)
            )
            .len(),
        1
    );
}
#[test]
fn all_delivers_to_distinct_enabled_instances_and_terminal_success_is_hub_filtered() {
    let roster = SurfaceRoster::new(ChangeSignal::new());
    for id in ["a", "b"] {
        roster.configure_client(id.into(), preferences(true));
    }
    let _a = roster.subscribe_client("macos", "a", true);
    let _b = roster.subscribe_client("macos", "b", true);
    let mut policy = Notifications::default();
    assert_eq!(policy.evaluate(&ask("suggested"), &roster).len(), 2);
    roster.configure_client(
        "a".into(),
        serde_json::from_value(json!({"enabled":true,"longSuccess":true,"longSuccessSeconds":300}))
            .unwrap(),
    );
    let ended = json!([project_json(
        json!({"id":"codex:end","lifecycle":"ended","outcome":"success","createdAt":"2026-01-01T00:00:00Z","endedAt":"2026-01-01T00:06:00Z"})
    )]);
    let events = policy.evaluate_frame(&json!([]), &ended, &roster);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["kind"], "longSuccess");
    assert_eq!(events[0]["target"], "a");
}

#[test]
fn resuming_notifications_does_not_deliver_an_ask_suppressed_while_connected() {
    let roster = SurfaceRoster::new(ChangeSignal::new());
    roster.configure_client("cordis".into(), preferences(false));
    let stream = roster.subscribe_client("cordis", "cordis", true);
    let mut policy = Notifications::default();
    assert!(policy.evaluate(&ask("suggested"), &roster).is_empty());

    drop(stream);
    roster.configure_client("cordis".into(), preferences(true));
    let _stream = roster.subscribe_client("cordis", "cordis", true);
    assert!(policy.evaluate(&ask("suggested"), &roster).is_empty());
    assert_eq!(policy.evaluate(&ask("required"), &roster).len(), 1);
}

#[test]
fn undelivered_ask_is_retried_when_a_client_becomes_eligible() {
    let roster = SurfaceRoster::new(ChangeSignal::new());
    let mut policy = Notifications::default();
    assert!(policy.evaluate(&ask("required"), &roster).is_empty());
    roster.configure_client("mac".into(), preferences(true));
    let _mac = roster.subscribe_client("macos", "mac", true);
    let events = policy.evaluate(&ask("required"), &roster);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["target"], "mac");
    assert!(policy.evaluate(&ask("required"), &roster).is_empty());
}

#[test]
fn cordis_notifies_without_a_preference_put_and_alongside_macos() {
    let roster = SurfaceRoster::new(ChangeSignal::new());
    let _cordis = roster.subscribe_client("cordis", "cordis", true);
    let mut policy = Notifications::default();
    let events = policy.evaluate(&ask("required"), &roster);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["target"], "cordis");

    let roster = SurfaceRoster::new(ChangeSignal::new());
    roster.configure_client("mac".into(), preferences(true));
    let _cordis = roster.subscribe_client("cordis", "cordis", true);
    let _mac = roster.subscribe_client("macos", "mac", true);
    let mut policy = Notifications::default();
    let events = policy.evaluate(&ask("required"), &roster);
    let targets: Vec<_> = events.iter().map(|event| event["target"].clone()).collect();
    assert_eq!(targets, [json!("cordis"), json!("mac")]);
}

fn turn(current: &str, started: &str) -> serde_json::Value {
    json!([project_json(json!({
        "id":"claude-code:t","name":"Cordis","lifecycle":"active",
        "current":{"type":current,"summary":"Turn complete","startedAt":started}
    }))])
}

#[test]
fn turn_complete_fires_once_per_turn_only_for_surfaces_that_ask() {
    let roster = SurfaceRoster::new(ChangeSignal::new());
    roster.configure_client(
        "asks".into(),
        serde_json::from_value(json!({"enabled":true,"turnComplete":true})).unwrap(),
    );
    roster.configure_client("older".into(), preferences(true));
    let _asks = roster.subscribe_client("cordis", "asks", true);
    let _older = roster.subscribe_client("macos", "older", true);
    let mut policy = Notifications::default();
    let now = std::time::Instant::now();
    let first = policy.evaluate_frame_at(
        &turn("completed", "2026-01-01T00:00:00Z"),
        &json!([]),
        &roster,
        now,
    );
    assert_eq!(first.len(), 1);
    assert_eq!(first[0]["target"], "asks");
    assert_eq!(first[0]["kind"], "turnComplete");
    assert_eq!(first[0]["title"], "Turn complete: Cordis");
    assert_eq!(first[0]["body"], "");
    assert!(
        policy
            .evaluate_frame_at(
                &turn("completed", "2026-01-01T00:00:00Z"),
                &json!([]),
                &roster,
                now
            )
            .is_empty()
    );
    // The next turn ends well inside the 120-second window and still counts.
    policy.evaluate_frame_at(
        &turn("tool", "2026-01-01T00:00:10Z"),
        &json!([]),
        &roster,
        now,
    );
    let next = policy.evaluate_frame_at(
        &turn("completed", "2026-01-01T00:00:20Z"),
        &json!([]),
        &roster,
        now,
    );
    assert_eq!(next.len(), 1);
}

#[test]
fn executors_name_only_connections_that_deliver() {
    let roster = SurfaceRoster::new(ChangeSignal::new());
    let _preview = roster.subscribe_client("macos", "preview", false);
    let _sidebar = roster.subscribe_client("tmux", "sidebar", false);
    assert_eq!(roster.watchers(), 2);
    assert!(roster.executors().is_empty());

    let _editor = roster.subscribe_client("vscode", "editor", true);
    let _cordis = roster.subscribe_client("Cordis", "cordis", true);
    assert_eq!(roster.watchers(), 4);
    assert_eq!(roster.executors(), ["cordis", "vscode"]);
}

#[test]
fn old_launches_preferences_are_let_go_but_live_and_new_ones_stay() {
    let roster = SurfaceRoster::new(ChangeSignal::new());
    roster.configure_client("live".into(), preferences(false));
    let _live = roster.subscribe_client("macos", "live", true);
    for launch in 0..80 {
        roster.configure_client(format!("old-{launch}"), preferences(true));
    }
    // Written past the cap, before its stream connects.
    roster.configure_client("late".into(), preferences(false));
    let _late = roster.subscribe_client("cordis", "late", true);
    let mut policy = Notifications::default();
    assert!(
        policy.evaluate(&ask("required"), &roster).is_empty(),
        "both kept their own switch off rather than falling back to on"
    );
}

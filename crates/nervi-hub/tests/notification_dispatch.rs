use nervi_hub::{
    lifecycle::ActivityReport,
    lifecycle::SurfaceRoster,
    lifecycle::roster::ClientPreferences,
    notification::{self, SETTLE},
    projection::project_json,
    sse::ChangeSignal,
};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// The hub's notifications, each frame shown until what it says has settled:
/// these tests are about who hears of a state, not how long it must stand.
#[derive(Default)]
struct Notifications(notification::Notifications);
impl Notifications {
    fn evaluate(&mut self, jobs: &Value, roster: &SurfaceRoster) -> Vec<Value> {
        self.evaluate_frame(jobs, &json!([]), roster)
    }
    fn evaluate_frame(
        &mut self,
        jobs: &Value,
        departed: &Value,
        roster: &SurfaceRoster,
    ) -> Vec<Value> {
        self.evaluate_frame_at(jobs, departed, roster, Instant::now())
    }
    fn evaluate_frame_at(
        &mut self,
        jobs: &Value,
        departed: &Value,
        roster: &SurfaceRoster,
        now: Instant,
    ) -> Vec<Value> {
        let mut events = self.0.evaluate_frame_at(jobs, departed, roster, now);
        events.extend(
            self.0
                .evaluate_frame_at(jobs, departed, roster, now + SETTLE),
        );
        events
    }
}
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

fn away_only() -> ClientPreferences {
    serde_json::from_value(json!({"enabled":true,"deliverWhen":"away","awayAfterSeconds":180}))
        .unwrap()
}
fn activity(locked: bool, idle_seconds: f64) -> ActivityReport {
    serde_json::from_value(json!({"locked":locked,"idleSeconds":idle_seconds})).unwrap()
}
fn targets_of(events: &[serde_json::Value]) -> Vec<serde_json::Value> {
    events.iter().map(|event| event["target"].clone()).collect()
}
/// A Mac banner instance and a phone relay that hears only while away.
fn mac_and_phone() -> (SurfaceRoster, Vec<nervi_hub::lifecycle::RosterGuard>) {
    let roster = SurfaceRoster::new(ChangeSignal::new());
    roster.configure_client("mac".into(), preferences(true));
    roster.configure_client("phone".into(), away_only());
    let guards = vec![
        roster.subscribe_client("macos", "mac", true),
        roster.subscribe_client("cordis", "phone", true),
    ];
    (roster, guards)
}

#[test]
fn an_away_instance_is_silent_while_the_person_is_at_the_machine() {
    let (roster, _guards) = mac_and_phone();
    let now = std::time::Instant::now();
    roster.report_activity(activity(false, 3.0), now);
    let events =
        Notifications::default().evaluate_frame_at(&ask("required"), &json!([]), &roster, now);
    assert_eq!(targets_of(&events), [json!("mac")]);
}

#[test]
fn an_away_instance_hears_once_the_screen_locks_or_input_stops() {
    let now = std::time::Instant::now();
    for report in [activity(true, 0.0), activity(false, 200.0)] {
        let (roster, _guards) = mac_and_phone();
        roster.report_activity(report, now);
        let events =
            Notifications::default().evaluate_frame_at(&ask("required"), &json!([]), &roster, now);
        assert_eq!(
            targets_of(&events),
            [json!("mac"), json!("phone")],
            "{report:?}"
        );
    }
}

#[test]
fn with_no_fresh_activity_report_an_away_instance_hears() {
    let now = std::time::Instant::now();
    let (roster, _guards) = mac_and_phone();
    let events =
        Notifications::default().evaluate_frame_at(&ask("required"), &json!([]), &roster, now);
    assert_eq!(
        targets_of(&events),
        [json!("mac"), json!("phone")],
        "never reported"
    );

    let (roster, _guards) = mac_and_phone();
    roster.report_activity(activity(false, 0.0), now);
    let later = now + std::time::Duration::from_secs(120);
    let events =
        Notifications::default().evaluate_frame_at(&ask("required"), &json!([]), &roster, later);
    assert_eq!(
        targets_of(&events),
        [json!("mac"), json!("phone")],
        "stale report"
    );
}

#[test]
fn a_relay_instance_rides_its_connection_and_leaves_with_it() {
    let roster = SurfaceRoster::new(ChangeSignal::new());
    roster.configure_client("cordis".into(), preferences(false));
    roster.configure_client("cordis-phone".into(), away_only());
    let mut guard = roster.subscribe_client("cordis", "cordis", true);
    guard.add_relay("cordis-phone");
    let connection = guard.connection_id();
    assert_eq!(
        roster.watchers(),
        1,
        "one connection, however many instances"
    );

    let now = std::time::Instant::now();
    roster.report_activity(activity(true, 0.0), now);
    let events =
        Notifications::default().evaluate_frame_at(&ask("required"), &json!([]), &roster, now);
    assert_eq!(targets_of(&events), [json!("cordis-phone")]);
    assert_eq!(
        events[0]["connectionId"], connection,
        "delivered on the connection that carries it"
    );

    drop(guard);
    let events =
        Notifications::default().evaluate_frame_at(&ask("required"), &json!([]), &roster, now);
    assert!(events.is_empty(), "the relay left with its connection");
}

#[test]
fn an_ask_still_waiting_reaches_an_away_instance_once_the_person_leaves() {
    let (roster, _guards) = mac_and_phone();
    let mut notifications = Notifications::default();
    let now = std::time::Instant::now();
    roster.report_activity(activity(false, 3.0), now);
    let events = notifications.evaluate_frame_at(&ask("required"), &json!([]), &roster, now);
    assert_eq!(targets_of(&events), [json!("mac")]);

    // Ten minutes on, past the 120-second window, the screen locks.
    let later = now + std::time::Duration::from_secs(600);
    roster.report_activity(activity(false, 3.0), later);
    let here = notifications.evaluate_frame_at(&ask("required"), &json!([]), &roster, later);
    assert!(here.is_empty(), "still here: nobody is told again");
    roster.report_activity(activity(true, 0.0), later);
    let gone = notifications.evaluate_frame_at(&ask("required"), &json!([]), &roster, later);
    assert_eq!(targets_of(&gone), [json!("phone")], "only the phone, once");
    let again = notifications.evaluate_frame_at(&ask("required"), &json!([]), &roster, later);
    assert!(again.is_empty());

    // Answered, then asked again while away: a new ask for both.
    notifications.evaluate_frame_at(&json!([]), &json!([]), &roster, later);
    let past = later + std::time::Duration::from_secs(200);
    roster.report_activity(activity(true, 0.0), past);
    let asked = notifications.evaluate_frame_at(&ask("required"), &json!([]), &roster, past);
    assert_eq!(targets_of(&asked), [json!("mac"), json!("phone")]);
}

#[test]
fn a_state_gone_before_it_settles_is_never_told() {
    let roster = SurfaceRoster::new(ChangeSignal::new());
    let _cordis = roster.subscribe_client("cordis", "cordis", true);
    let mut policy = notification::Notifications::default();
    let start = Instant::now();
    let mut at = |jobs: &Value, seconds: u64| {
        let now = start + Duration::from_secs(seconds);
        let told = policy
            .evaluate_frame_at(jobs, &json!([]), &roster, now)
            .len();
        (told, policy.due_in(now))
    };
    let running = turn("tool", "2026-01-01T00:00:00Z");
    assert_eq!(at(&ask("required"), 0), (0, Some(SETTLE)));
    assert_eq!(at(&ask("required"), 9), (0, Some(Duration::from_secs(1))));
    assert_eq!(at(&running, 9), (0, None), "answered: nothing is due");
    // Back again: it stands from now, not from the first time.
    assert_eq!(at(&ask("required"), 11), (0, Some(SETTLE)));
    assert_eq!(at(&ask("required"), 20).0, 0);
    assert_eq!(at(&ask("required"), 21), (1, None), "told once it stood");
    assert_eq!(at(&ask("required"), 40), (0, None));
}

/// Claude Code's events in one session, `(seconds, payload)`, evaluated every
/// second up to `until`: when somebody was told, and of what.
fn told(events: &[(u64, Value)], until: u64) -> Vec<(u64, String)> {
    let clock = std::sync::Arc::new(nervi_hub::clock::SystemClock);
    let probe = std::sync::Arc::new(nervi_hub::state::SignalProbe);
    let mut store = nervi_hub::state::JobStore::new(clock, "mac".into(), probe);
    let mut slots = nervi_hub::hook::SlotMap::new();
    let roster = SurfaceRoster::new(ChangeSignal::new());
    let _cordis = roster.subscribe_client("cordis", "cordis", true);
    let mut policy = notification::Notifications::default();
    let start = Instant::now();
    let mut told = Vec::new();
    for second in 0..=until {
        for (_, event) in events.iter().filter(|(at, _)| *at == second) {
            let mut event = event.clone();
            event["session_id"] = json!("s");
            nervi_hub::hook::apply(
                &mut store,
                &mut slots,
                nervi_hub::hook::Producer::Claude,
                &event,
            );
        }
        let now = start + Duration::from_secs(second);
        let jobs = store.jobs_json();
        for event in policy.evaluate_frame_at(&jobs, &json!([]), &roster, now) {
            told.push((second, event["body"].as_str().unwrap().to_owned()));
        }
    }
    told
}
fn request(tool: &str, mode: &str) -> Value {
    json!({"hook_event_name":"PermissionRequest","tool_name":tool,"permission_mode":mode,"tool_input":{"a":1}})
}
fn still_waits() -> Value {
    json!({"hook_event_name":"Notification","notification_type":"permission_prompt","message":"Claude needs your permission"})
}
fn after(event: &str, tool: &str) -> Value {
    json!({"hook_event_name":event,"tool_name":tool})
}

#[test]
fn a_failed_command_is_never_told() {
    let failed = after("PostToolUseFailure", "Bash");
    assert!(told(&[(0, failed)], 60).is_empty());
    let stopped = json!({"hook_event_name":"StopFailure","error":"overloaded"});
    assert_eq!(told(&[(0, stopped)], 60), [(10, "overloaded".to_owned())]);
}

#[test]
fn a_prompt_nobody_answers_is_told_with_its_command() {
    let events = [(0, request("Bash", "default")), (6, still_waits())];
    assert_eq!(told(&events, 400), [(10, "Bash: {\"a\":1}".to_owned())]);
}

#[test]
fn a_command_allowed_at_once_is_not_told_while_it_runs() {
    let events = [
        (0, request("Bash", "default")),
        (200, after("PostToolUse", "Bash")),
    ];
    assert!(told(&events, 400).is_empty());
}

#[test]
fn a_prompt_that_refuses_by_itself_is_not_told() {
    let bypass = "bypassPermissions";
    // Another tool of the same turn ends in between.
    let events = [
        (0, request("Bash", bypass)),
        (3, after("PostToolUse", "Read")),
        (6, still_waits()),
        (120, after("PostToolUseFailure", "Bash")),
    ];
    assert!(told(&events, 400).is_empty());
    for question in ["AskUserQuestion", "ExitPlanMode"] {
        let events = [(0, request(question, bypass)), (6, still_waits())];
        assert_eq!(told(&events, 400).len(), 1, "{question}");
        assert_eq!(told(&events, 400)[0].0, 10, "{question}");
    }
}

#[test]
fn an_ask_that_should_have_gone_by_is_told_after_all() {
    let events = [(0, request("Bash", "default"))];
    assert_eq!(told(&events, 400).len(), 1);
    assert_eq!(told(&events, 400)[0].0, 300);
}

#[test]
fn an_ended_job_is_told_at_once() {
    let roster = SurfaceRoster::new(ChangeSignal::new());
    let _mac = roster.subscribe_client("macos", "mac", true);
    let ended = json!([project_json(
        json!({"id":"codex:end","lifecycle":"ended","outcome":"failure"})
    )]);
    let events = notification::Notifications::default().evaluate_frame(&json!([]), &ended, &roster);
    assert_eq!(events.len(), 1, "a departed job is in one frame only");
}

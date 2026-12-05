//! `NotificationPreferences` against the hub's own reader: the field names and
//! defaults a surface sends must be the ones `PUT /v1/clients/{id}` applies.

use nerve_hub::lifecycle::roster::ClientPreferences;
use nerve_surface_core::frame::AttentionLevel;
use nerve_surface_core::notify::NotificationPreferences;
use serde_json::json;

fn as_hub_reads_it(preferences: &NotificationPreferences) -> ClientPreferences {
    serde_json::from_value(serde_json::to_value(preferences).unwrap()).unwrap()
}

#[test]
fn the_defaults_are_the_hubs_defaults() {
    let omitted: ClientPreferences = serde_json::from_value(json!({})).unwrap();
    assert_eq!(
        as_hub_reads_it(&NotificationPreferences::default()),
        omitted
    );
}

#[test]
fn every_field_reaches_the_hub_under_its_wire_name() {
    let sent = NotificationPreferences {
        enabled: true,
        failure: true,
        unresponsive: true,
        long_success: true,
        long_success_seconds: 90.0,
        turn_complete: true,
        ask: false,
        urgent: false,
        sound: true,
        dnd_enabled: true,
        dnd_start: 1320,
        dnd_end: 480,
        utc_offset_minutes: -300,
        muted_producers: vec!["codex".into()],
        muted_projects: vec!["/work/demo".into()],
        ..NotificationPreferences::default()
    }
    .with_floor(AttentionLevel::Urgent);
    let read = as_hub_reads_it(&sent);

    assert!(read.enabled && read.failure && read.unresponsive && read.long_success);
    assert!(read.turn_complete && read.sound && read.dnd_enabled);
    assert!(!read.ask && !read.urgent);
    assert_eq!(read.long_success_seconds, 90.0);
    assert_eq!(read.floor, 4);
    assert_eq!((read.dnd_start, read.dnd_end), (1320, 480));
    assert_eq!(read.utc_offset_minutes, -300);
    assert_eq!(read.muted_producers, ["codex"]);
    assert_eq!(read.muted_projects, ["/work/demo"]);
}

#[test]
fn a_floor_below_an_ask_is_raised_to_suggested() {
    for (level, rank) in [
        (AttentionLevel::None, 2),
        (AttentionLevel::Informational, 2),
        (AttentionLevel::Suggested, 2),
        (AttentionLevel::Required, 3),
        (AttentionLevel::Urgent, 4),
    ] {
        assert_eq!(
            NotificationPreferences::default().with_floor(level).floor,
            rank
        );
    }
}

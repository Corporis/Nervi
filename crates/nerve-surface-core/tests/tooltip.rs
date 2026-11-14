//! Tooltip text, and the budget it fits in.

use nerve_surface_core::frame::JobView;
use nerve_surface_core::tooltip::{MAX_UTF16_UNITS, Offline, render};
use serde_json::json;

fn job(value: serde_json::Value) -> JobView {
    nerve_surface_core::testkit::job(value)
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

// ── The budget ──────────────────────────────────────────────────────────────

/// The reason the budget is counted in UTF-16 units and not in `chars()`:
/// every one of these costs two units, so a char-counted budget would let
/// nearly twice the text through.
#[test]
fn wide_characters_are_counted_in_utf16_units() {
    for name in [
        "项目".repeat(200),
        "😀".repeat(200),
        "日本語テスト".repeat(60),
    ] {
        let text = render(
            3,
            Some(&job(json!({ "id": "j", "name": name }))),
            Offline::No,
        );
        assert!(
            units(&text) <= MAX_UTF16_UNITS,
            "{} units for {}",
            units(&text),
            &name[..12]
        );
    }
}

#[test]
fn the_headline_survives_even_when_the_detail_cannot() {
    // A machine with enough going on that the counts alone fill the budget.
    let text = render(
        usize::MAX,
        Some(&job(json!({ "id": "j", "name": "x".repeat(200) }))),
        Offline::No,
    );
    assert!(text.starts_with("Nerve — "), "{text}");
    assert!(units(&text) <= MAX_UTF16_UNITS);
}

// ── The words ───────────────────────────────────────────────────────────────

/// Swift's menu bar label says how many jobs are active, and nothing else.
#[test]
fn the_mac_menu_bar_counts_active_jobs() {
    assert_eq!(render(3, None, Offline::No), "Nerve — 3 active jobs");
    assert_eq!(render(1, None, Offline::No), "Nerve — 1 active job");
    assert_eq!(render(0, None, Offline::No), "Nerve — 0 active jobs");
}

#[test]
fn offline_says_so_and_what_was_last_seen() {
    assert_eq!(
        render(2, None, Offline::HubDown),
        "Nerve — offline (hub not running)\nlast seen 2 active jobs"
    );
    assert_eq!(
        render(0, None, Offline::HubDown),
        "Nerve — offline (hub not running)"
    );
    assert_eq!(
        render(2, None, Offline::NotInstalled),
        "Nerve — nerve-hub not installed"
    );
}

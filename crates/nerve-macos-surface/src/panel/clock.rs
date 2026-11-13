//! Dates in the user's locale, and the newest timeline entries.
//!
//! The Updated column's elapsed time is core's
//! (`nerve_surface_core::display::elapsed_label`).

use nerve_surface_core::frame::{TimelineEntry, WireTime};
use objc2_foundation::{NSDate, NSDateFormatter, NSDateFormatterStyle};

/// "Nov 11, 2026 at 3:04 PM", in the user's locale and time zone.
pub(super) fn date_time(at: WireTime) -> String {
    localized(
        at,
        NSDateFormatterStyle::MediumStyle,
        NSDateFormatterStyle::ShortStyle,
    )
}

/// "3:04 PM", in the user's locale and time zone.
pub(super) fn time_of_day(at: WireTime) -> String {
    localized(
        at,
        NSDateFormatterStyle::NoStyle,
        NSDateFormatterStyle::ShortStyle,
    )
}

fn localized(at: WireTime, date: NSDateFormatterStyle, time: NSDateFormatterStyle) -> String {
    let seconds = at.instant().unix_timestamp() as f64;
    let date_value = NSDate::dateWithTimeIntervalSince1970(seconds);
    NSDateFormatter::localizedStringFromDate_dateStyle_timeStyle(&date_value, date, time)
        .to_string()
}

/// The newest `count` timeline entries, newest first.
pub(super) fn recent(timeline: &[TimelineEntry], count: usize) -> Vec<&TimelineEntry> {
    let mut entries: Vec<&TimelineEntry> = timeline.iter().collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.at.map(WireTime::instant)));
    entries.truncate(count);
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use nerve_surface_core::testkit;
    use serde_json::json;

    #[test]
    fn recent_activity_is_the_newest_entries_first() {
        let job = testkit::job(json!({"id": "a", "timeline": [
            {"title": "old", "at": "2026-07-19T12:00:00Z"},
            {"title": "new", "at": "2026-07-19T12:02:00Z"},
            {"title": "mid", "at": "2026-07-19T12:01:00Z"}
        ]}));
        let titles: Vec<&str> = recent(&job.timeline, 2)
            .into_iter()
            .map(|entry| entry.title.as_str())
            .collect();
        assert_eq!(titles, ["new", "mid"]);
    }
}

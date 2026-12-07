//! Dates in the user's locale, and the newest timeline entries.
//!
//! The Updated column's elapsed time is core's
//! (`nervi_surface_core::display::elapsed_label`).

use nervi_surface_core::frame::{TimelineEntry, WireTime};
#[cfg(target_os = "macos")]
use objc2_foundation::{NSDate, NSDateFormatter, NSDateFormatterStyle, NSTimeZone};
use time::{Date, OffsetDateTime, UtcOffset};

/// Today in the user's time zone: what decides whether a timeline entry
/// shows its time or its date.
pub(super) struct Today {
    date: Date,
    offset: UtcOffset,
}

impl Today {
    #[cfg(target_os = "macos")]
    pub(super) fn now() -> Self {
        let seconds = NSTimeZone::localTimeZone().secondsFromGMT();
        let offset = i32::try_from(seconds)
            .ok()
            .and_then(|seconds| UtcOffset::from_whole_seconds(seconds).ok())
            .unwrap_or(UtcOffset::UTC);
        Self::at(OffsetDateTime::now_utc(), offset)
    }

    fn at(now: OffsetDateTime, offset: UtcOffset) -> Self {
        Self {
            date: now.to_offset(offset).date(),
            offset,
        }
    }

    fn is_today(&self, at: OffsetDateTime) -> bool {
        at.to_offset(self.offset).date() == self.date
    }

    /// "3:04 PM" today, "11/10/26" on any other day.
    pub(super) fn stamp(&self, at: WireTime) -> String {
        if self.is_today(at.instant()) {
            time_of_day(at)
        } else {
            short_date(at)
        }
    }
}

/// "Nov 11, 2026 at 3:04 PM", in the user's locale and time zone.
#[cfg(target_os = "macos")]
pub(super) fn date_time(at: WireTime) -> String {
    localized(
        at,
        NSDateFormatterStyle::MediumStyle,
        NSDateFormatterStyle::ShortStyle,
    )
}

/// "3:04 PM", in the user's locale and time zone.
#[cfg(target_os = "macos")]
pub(super) fn time_of_day(at: WireTime) -> String {
    localized(
        at,
        NSDateFormatterStyle::NoStyle,
        NSDateFormatterStyle::ShortStyle,
    )
}

/// "11/10/26", in the user's locale and time zone.
#[cfg(target_os = "macos")]
fn short_date(at: WireTime) -> String {
    localized(
        at,
        NSDateFormatterStyle::ShortStyle,
        NSDateFormatterStyle::NoStyle,
    )
}

#[cfg(target_os = "macos")]
fn localized(at: WireTime, date: NSDateFormatterStyle, time: NSDateFormatterStyle) -> String {
    let seconds = at.instant().unix_timestamp() as f64;
    let date_value = NSDate::dateWithTimeIntervalSince1970(seconds);
    NSDateFormatter::localizedStringFromDate_dateStyle_timeStyle(&date_value, date, time)
        .to_string()
}

#[cfg(windows)]
impl Today {
    pub(super) fn now() -> Self {
        let now = OffsetDateTime::now_utc();
        Self::at(
            now,
            UtcOffset::local_offset_at(now).unwrap_or(UtcOffset::UTC),
        )
    }
}

#[cfg(windows)]
pub(super) fn date_time(at: WireTime) -> String {
    crate::clock::localized(at.instant(), crate::clock::Format::DateTime)
}

#[cfg(windows)]
pub(super) fn time_of_day(at: WireTime) -> String {
    crate::clock::localized(at.instant(), crate::clock::Format::Time)
}

#[cfg(windows)]
fn short_date(at: WireTime) -> String {
    crate::clock::localized(at.instant(), crate::clock::Format::Date)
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
    use nervi_surface_core::testkit;
    use serde_json::json;

    #[test]
    fn today_is_decided_in_the_user_s_time_zone() {
        let utc = |day: u8, hour: u8| {
            Date::from_calendar_date(2026, time::Month::December, day)
                .unwrap()
                .with_hms(hour, 0, 0)
                .unwrap()
                .assume_utc()
        };
        let today = Today::at(utc(5, 3), UtcOffset::from_hms(8, 0, 0).unwrap());
        assert!(today.is_today(utc(4, 17)), "01:00 on the 5th, local");
        assert!(!today.is_today(utc(4, 15)), "23:00 on the 4th, local");
    }

    #[test]
    fn recent_activity_is_the_newest_entries_first() {
        let job = testkit::job(json!({"id": "a", "timeline": [
            {"title": "old", "timestamp": "2026-07-19T12:00:00Z"},
            {"title": "new", "timestamp": "2026-07-19T12:02:00Z"},
            {"title": "mid", "timestamp": "2026-07-19T12:01:00Z"}
        ]}));
        let titles: Vec<&str> = recent(&job.timeline, 2)
            .into_iter()
            .map(|entry| entry.title.as_str())
            .collect();
        assert_eq!(titles, ["new", "mid"]);
    }
}

use time::{OffsetDateTime, UtcOffset};
use windows::{
    Foundation::DateTime, Globalization::DateTimeFormatting::DateTimeFormatter, core::HSTRING,
};

pub(crate) enum Format {
    Time,
    Date,
    DateTime,
}
pub(crate) fn localized(at: OffsetDateTime, format: Format) -> String {
    // WinRT ticks are 100 ns from 1601-01-01. The wire clock has second precision.
    let ticks = at
        .unix_timestamp()
        .checked_add(11_644_473_600)
        .and_then(|seconds| seconds.checked_mul(10_000_000));
    let formatter = match format {
        Format::Time => DateTimeFormatter::ShortTime(),
        Format::Date => DateTimeFormatter::ShortDate(),
        Format::DateTime => DateTimeFormatter::CreateDateTimeFormatter(&HSTRING::from(
            "year month.abbreviated day hour minute",
        )),
    };
    if let (Ok(formatter), Some(ticks)) = (formatter, ticks)
        && let Ok(text) = formatter.Format(DateTime {
            UniversalTime: ticks,
        })
    {
        return text.to_string_lossy();
    }
    let local = at.to_offset(UtcOffset::local_offset_at(at).unwrap_or(UtcOffset::UTC));
    match format {
        Format::Time => format!("{:02}:{:02}", local.hour(), local.minute()),
        Format::Date => local.date().to_string(),
        Format::DateTime => format!("{} {:02}:{:02}", local.date(), local.hour(), local.minute()),
    }
}

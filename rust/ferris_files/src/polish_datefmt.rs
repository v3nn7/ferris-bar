//! Polish Windows 11 Explorer date formatting and age-group bucketing helpers.
//!
//! Zero external dependencies; edition 2021. Provides relative Polish labels
//! (`"Dzisiaj 22:11"`, `"Wczoraj 15:04"`, `"19.12.2026 22:11"`), exact Gregorian
//! calendar arithmetic, and Win11 Explorer age-group buckets (`Today`,
//! `Yesterday`, `EarlierThisWeek`, `Older`).

/// Calendar date in the proleptic Gregorian calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateParts {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl DateParts {
    /// Constructs a validated calendar date, returning `None` if month or day
    /// is out of range for the given year.
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        let max_day = days_in_month(year, month)?;
        if (1..=max_day).contains(&day) {
            Some(Self { year, month, day })
        } else {
            None
        }
    }

    /// Converts this date to days since the Unix epoch (`1970-01-01` -> `0`).
    ///
    /// Uses Howard Hinnant's civil-to-days algorithm for exact proleptic
    /// Gregorian conversion across positive and negative years.
    pub fn to_days_since_epoch(self) -> i64 {
        let y = self.year as i64 - i64::from(self.month <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400; // [0, 399]
        let m = self.month as i64;
        let d = self.day as i64;
        let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1; // [0, 365]
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
        era * 146_097 + doe - 719_468
    }

    /// Converts days since the Unix epoch (`0` -> `1970-01-01`) back to a date.
    pub fn from_days_since_epoch(days: i64) -> Self {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097; // [0, 146096]
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
        let mp = (5 * doy + 2) / 153; // [0, 11]
        let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
        let m = mp + if mp < 10 { 3 } else { -9 }; // [1, 12]
        let year = y + i64::from(m <= 2);
        Self {
            year: year as i32,
            month: m as u8,
            day: d as u8,
        }
    }

    /// Returns the weekday index with Monday = `0` through Sunday = `6`.
    pub fn weekday_mon0(self) -> u8 {
        // 1970-01-01 (day 0) was a Thursday (index 3 in Mon=0..Sun=6).
        (self.to_days_since_epoch() + 3).rem_euclid(7) as u8
    }

    /// Returns a new date shifted by `delta` days.
    pub fn add_days(self, delta: i64) -> Self {
        Self::from_days_since_epoch(self.to_days_since_epoch() + delta)
    }

    /// Parses the leading `YYYY-MM-DD` portion of an ISO-8601 string.
    pub fn parse_iso(s: &str) -> Option<Self> {
        let s = s.trim();
        let b = s.as_bytes();
        if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let year = parse_ascii_u32(&b[0..4])? as i32;
        let month = parse_ascii_u32(&b[5..7])? as u8;
        let day = parse_ascii_u32(&b[8..10])? as u8;
        Self::new(year, month, day)
    }

    /// Formats this date in Polish numeric form (`DD.MM.YYYY`).
    pub fn format_pl(self) -> String {
        format!("{:02}.{:02}.{:04}", self.day, self.month, self.year)
    }
}

/// Calendar date paired with wall-clock hour and minute (24-hour format).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateTimeParts {
    pub date: DateParts,
    pub hour: u8,
    pub minute: u8,
}

impl DateTimeParts {
    /// Constructs a validated date-time value.
    pub fn new(year: i32, month: u8, day: u8, hour: u8, minute: u8) -> Option<Self> {
        let date = DateParts::new(year, month, day)?;
        if hour < 24 && minute < 60 {
            Some(Self { date, hour, minute })
        } else {
            None
        }
    }

    /// Parses `YYYY-MM-DD HH:MM` or `YYYY-MM-DDTHH:MM` (trailing seconds,
    /// fractional seconds, or timezone designators are ignored).
    pub fn parse_iso(s: &str) -> Option<Self> {
        let s = s.trim();
        let date = DateParts::parse_iso(s)?;
        let (hour, minute) = parse_iso_time(s.as_bytes())?;
        Some(Self { date, hour, minute })
    }

    /// Converts a Unix timestamp in seconds and timezone offset in minutes
    /// (east of UTC, e.g. `+60` for CET, `+120` for CEST) to local date-time.
    pub fn from_unix_secs(unix_secs: i64, tz_offset_mins: i32) -> Self {
        let local_secs = unix_secs + i64::from(tz_offset_mins) * 60;
        let days = local_secs.div_euclid(86_400);
        let secs_of_day = local_secs.rem_euclid(86_400);
        let hour = (secs_of_day / 3_600) as u8;
        let minute = ((secs_of_day % 3_600) / 60) as u8;
        Self {
            date: DateParts::from_days_since_epoch(days),
            hour,
            minute,
        }
    }
}

/// Returns `true` if `year` is a leap year in the proleptic Gregorian calendar.
pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

/// Returns the number of days in `month` (`1..=12`) for the given `year`.
pub fn days_in_month(year: i32, month: u8) -> Option<u8> {
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => return None,
    };
    Some(days)
}

/// Windows 11 Explorer age-group bucket for grouping items by modification date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AgeBucket {
    Today,
    Yesterday,
    EarlierThisWeek,
    Older,
}

impl AgeBucket {
    /// Returns the Polish Explorer group header label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Today => "Dzisiaj",
            Self::Yesterday => "Wczoraj",
            Self::EarlierThisWeek => "Wcześniej w tym tygodniu",
            Self::Older => "Wcześniej",
        }
    }

    /// Returns the compact Polish label matching minimal Win11 list headers.
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Today => "Dzisiaj",
            Self::Yesterday => "Wczoraj",
            Self::EarlierThisWeek | Self::Older => "Wcześniej",
        }
    }

    /// Returns the display sort rank (most recent bucket first).
    pub fn sort_order(self) -> u8 {
        match self {
            Self::Today => 0,
            Self::Yesterday => 1,
            Self::EarlierThisWeek => 2,
            Self::Older => 3,
        }
    }
}

/// Classifies `date` relative to `today` using Monday–Sunday calendar weeks.
///
/// - Same calendar day -> [`AgeBucket::Today`]
/// - Previous calendar day -> [`AgeBucket::Yesterday`]
/// - Earlier in the same ISO week (Monday through two days ago) -> [`AgeBucket::EarlierThisWeek`]
/// - Prior weeks or future dates -> [`AgeBucket::Older`]
pub fn classify_age_bucket(date: DateParts, today: DateParts) -> AgeBucket {
    let diff = today.to_days_since_epoch() - date.to_days_since_epoch();
    if diff == 0 {
        AgeBucket::Today
    } else if diff == 1 {
        AgeBucket::Yesterday
    } else if diff >= 2 && diff <= i64::from(today.weekday_mon0()) {
        AgeBucket::EarlierThisWeek
    } else {
        AgeBucket::Older
    }
}

/// Parses ISO date strings and classifies them into an [`AgeBucket`].
///
/// Returns [`AgeBucket::Older`] if either string cannot be parsed as a valid date.
pub fn classify_iso_bucket(date_iso: &str, today_iso: &str) -> AgeBucket {
    match (DateParts::parse_iso(date_iso), DateParts::parse_iso(today_iso)) {
        (Some(date), Some(today)) => classify_age_bucket(date, today),
        _ => AgeBucket::Older,
    }
}

/// Formats an ISO-8601 date or date-time string into Polish Win11 Explorer format
/// relative to `today`:
/// - Today: `"Dzisiaj 22:11"` (or `"Dzisiaj"` if date-only)
/// - Yesterday: `"Wczoraj 15:04"` (or `"Wczoraj"` if date-only)
/// - Other dates: `"19.12.2026 22:11"` (or `"19.12.2026"` if date-only)
///
/// Non-ISO strings are returned trimmed as-is.
pub fn format_polish_date(iso: &str, today: DateParts) -> String {
    let s = iso.trim();
    let Some(date) = DateParts::parse_iso(s) else {
        return s.to_string();
    };
    let time = parse_iso_time(s.as_bytes());
    format_relative_parts(date, time, today)
}

/// Convenience wrapper around [`format_polish_date`] that parses `today_iso`.
///
/// If `today_iso` cannot be parsed, valid ISO timestamps are formatted in
/// absolute Polish form (`"19.12.2026 22:11"`).
pub fn format_polish_date_iso(iso: &str, today_iso: &str) -> String {
    match DateParts::parse_iso(today_iso) {
        Some(today) => format_polish_date(iso, today),
        None => {
            let s = iso.trim();
            let Some(date) = DateParts::parse_iso(s) else {
                return s.to_string();
            };
            match parse_iso_time(s.as_bytes()) {
                Some((h, m)) => format!("{} {:02}:{:02}", date.format_pl(), h, m),
                None => date.format_pl(),
            }
        }
    }
}

/// Formats a structured [`DateTimeParts`] in Polish Win11 Explorer format.
pub fn format_polish_datetime(dt: DateTimeParts, today: DateParts) -> String {
    format_relative_parts(dt.date, Some((dt.hour, dt.minute)), today)
}

/// Formats a date without a time component (`"Dzisiaj"`, `"Wczoraj"`, or `"DD.MM.YYYY"`).
pub fn format_polish_date_only(date: DateParts, today: DateParts) -> String {
    format_relative_parts(date, None, today)
}

/// Formats a Unix timestamp in seconds using `tz_offset_mins` (minutes east of UTC)
/// relative to `today`.
pub fn format_polish_unix_secs(unix_secs: i64, tz_offset_mins: i32, today: DateParts) -> String {
    format_polish_datetime(DateTimeParts::from_unix_secs(unix_secs, tz_offset_mins), today)
}

fn format_relative_parts(date: DateParts, time: Option<(u8, u8)>, today: DateParts) -> String {
    let diff = today.to_days_since_epoch() - date.to_days_since_epoch();
    let date_label = match diff {
        0 => "Dzisiaj",
        1 => "Wczoraj",
        _ => {
            return match time {
                Some((h, m)) => format!("{} {:02}:{:02}", date.format_pl(), h, m),
                None => date.format_pl(),
            };
        }
    };

    match time {
        Some((h, m)) => format!("{date_label} {h:02}:{m:02}"),
        None => date_label.to_string(),
    }
}

fn parse_iso_time(b: &[u8]) -> Option<(u8, u8)> {
    if b.len() < 16 || (b[10] != b' ' && b[10] != b'T') || b[13] != b':' {
        return None;
    }
    let hour = parse_ascii_u32(&b[11..13])? as u8;
    let minute = parse_ascii_u32(&b[14..16])? as u8;
    if hour < 24 && minute < 60 {
        Some((hour, minute))
    } else {
        None
    }
}

fn parse_ascii_u32(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() {
        return None;
    }
    let mut val = 0u32;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        val = val * 10 + u32::from(b - b'0');
    }
    Some(val)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u8, day: u8) -> DateParts {
        DateParts::new(y, m, day).expect("valid test date")
    }

    #[test]
    fn leap_years_and_month_lengths() {
        assert!(is_leap_year(2000));
        assert!(is_leap_year(2024));
        assert!(!is_leap_year(1900));
        assert!(!is_leap_year(2026));
        assert_eq!(days_in_month(2024, 2), Some(29));
        assert_eq!(days_in_month(2026, 2), Some(28));
        assert_eq!(days_in_month(2026, 4), Some(30));
        assert_eq!(days_in_month(2026, 12), Some(31));
        assert_eq!(days_in_month(2026, 13), None);
        assert_eq!(DateParts::new(2026, 2, 29), None);
        assert!(DateParts::new(2024, 2, 29).is_some());
    }

    #[test]
    fn epoch_round_trip() {
        let cases = [
            (1969, 12, 31, -1),
            (1970, 1, 1, 0),
            (2000, 2, 29, 11_016),
            (2026, 12, 19, 20_806),
            (2099, 12, 31, 47_481),
        ];
        for (y, m, day, expected_days) in cases {
            let date = d(y, m, day);
            assert_eq!(date.to_days_since_epoch(), expected_days);
            assert_eq!(DateParts::from_days_since_epoch(expected_days), date);
        }
    }

    #[test]
    fn format_relative_today_yesterday_and_older() {
        let today = d(2026, 12, 19);
        assert_eq!(format_polish_date("2026-12-19 22:11", today), "Dzisiaj 22:11");
        assert_eq!(format_polish_date("2026-12-18 15:04", today), "Wczoraj 15:04");
        assert_eq!(format_polish_date("2026-12-10 08:30", today), "10.12.2026 08:30");
        assert_eq!(format_polish_date("2026-12-19T07:05:59Z", today), "Dzisiaj 07:05");
        assert_eq!(format_polish_date("2026-12-25 09:00", today), "25.12.2026 09:00");
    }

    #[test]
    fn format_date_only_and_cross_boundaries() {
        assert_eq!(format_polish_date("2026-12-19", d(2026, 12, 19)), "Dzisiaj");
        assert_eq!(format_polish_date("2026-12-18", d(2026, 12, 19)), "Wczoraj");
        assert_eq!(format_polish_date("2026-12-31 23:59", d(2027, 1, 1)), "Wczoraj 23:59");
        assert_eq!(format_polish_date("2024-02-29 12:00", d(2024, 3, 1)), "Wczoraj 12:00");
        assert_eq!(format_polish_date_only(d(2026, 12, 1), d(2026, 12, 19)), "01.12.2026");
    }

    #[test]
    fn format_non_iso_and_invalid_time() {
        let today = d(2026, 12, 19);
        assert_eq!(format_polish_date("  not-a-date  ", today), "not-a-date");
        assert_eq!(format_polish_date("", today), "");
        assert_eq!(format_polish_date("2026-12-19 25:99", today), "Dzisiaj");
        assert_eq!(format_polish_date("2026-02-30 12:00", today), "2026-02-30 12:00");
    }

    #[test]
    fn format_iso_wrapper_and_fallback() {
        assert_eq!(
            format_polish_date_iso("2026-12-19 22:11", "2026-12-19"),
            "Dzisiaj 22:11"
        );
        assert_eq!(
            format_polish_date_iso("2026-12-19 22:11", "invalid"),
            "19.12.2026 22:11"
        );
        assert_eq!(
            format_polish_date_iso("2026-12-19", "invalid"),
            "19.12.2026"
        );
    }

    #[test]
    fn age_bucket_iso_week_boundaries() {
        // 2026-12-19 is a Saturday (weekday_mon0 == 5).
        let saturday = d(2026, 12, 19);
        assert_eq!(saturday.weekday_mon0(), 5);
        assert_eq!(classify_age_bucket(saturday, saturday), AgeBucket::Today);
        assert_eq!(classify_age_bucket(d(2026, 12, 18), saturday), AgeBucket::Yesterday);
        assert_eq!(classify_age_bucket(d(2026, 12, 17), saturday), AgeBucket::EarlierThisWeek);
        assert_eq!(classify_age_bucket(d(2026, 12, 14), saturday), AgeBucket::EarlierThisWeek); // Mon
        assert_eq!(classify_age_bucket(d(2026, 12, 13), saturday), AgeBucket::Older); // prev Sun
        assert_eq!(classify_age_bucket(d(2026, 12, 20), saturday), AgeBucket::Older); // future

        // On Monday, only Today and Yesterday (Sunday of prev week) exist before Older.
        let monday = d(2026, 12, 14);
        assert_eq!(monday.weekday_mon0(), 0);
        assert_eq!(classify_age_bucket(monday, monday), AgeBucket::Today);
        assert_eq!(classify_age_bucket(d(2026, 12, 13), monday), AgeBucket::Yesterday);
        assert_eq!(classify_age_bucket(d(2026, 12, 12), monday), AgeBucket::Older);

        // On Wednesday, Monday is EarlierThisWeek, Sunday is Older.
        let wed = d(2026, 12, 16);
        assert_eq!(classify_age_bucket(d(2026, 12, 14), wed), AgeBucket::EarlierThisWeek);
        assert_eq!(classify_age_bucket(d(2026, 12, 13), wed), AgeBucket::Older);
    }

    #[test]
    fn age_bucket_labels_and_iso_helper() {
        assert_eq!(AgeBucket::Today.label(), "Dzisiaj");
        assert_eq!(AgeBucket::Yesterday.label(), "Wczoraj");
        assert_eq!(AgeBucket::EarlierThisWeek.label(), "Wcześniej w tym tygodniu");
        assert_eq!(AgeBucket::Older.label(), "Wcześniej");

        assert_eq!(AgeBucket::EarlierThisWeek.short_label(), "Wcześniej");
        assert!(AgeBucket::Today.sort_order() < AgeBucket::Yesterday.sort_order());
        assert!(AgeBucket::Yesterday.sort_order() < AgeBucket::EarlierThisWeek.sort_order());
        assert!(AgeBucket::EarlierThisWeek.sort_order() < AgeBucket::Older.sort_order());

        assert_eq!(
            classify_iso_bucket("2026-12-16 10:00", "2026-12-19"),
            AgeBucket::EarlierThisWeek
        );
        assert_eq!(classify_iso_bucket("bad", "2026-12-19"), AgeBucket::Older);
    }

    #[test]
    fn unix_timestamp_with_timezone_offset() {
        // 2026-12-19 21:11:00 UTC == 2026-12-19 22:11:00 CET (+60 min)
        let utc_secs = d(2026, 12, 19).to_days_since_epoch() * 86_400 + 21 * 3_600 + 11 * 60;
        let today = d(2026, 12, 19);
        assert_eq!(format_polish_unix_secs(utc_secs, 60, today), "Dzisiaj 22:11");
        // Pre-epoch timestamp: 1969-12-31 23:30:00 UTC
        assert_eq!(format_polish_unix_secs(-1_800, 0, today), "31.12.1969 23:30");
    }

    #[test]
    fn structured_datetime_parsing() {
        let dt = DateTimeParts::parse_iso(" 2026-12-18T15:04:12.345Z ").unwrap();
        assert_eq!(dt.date, d(2026, 12, 18));
        assert_eq!((dt.hour, dt.minute), (15, 4));
        assert_eq!(
            format_polish_datetime(dt, d(2026, 12, 19)),
            "Wczoraj 15:04"
        );
        assert_eq!(DateTimeParts::parse_iso("2026-12-18"), None);
    }
}

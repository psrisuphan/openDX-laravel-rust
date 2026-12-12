use laravel::time::{Timestamp, ToSpan, Weekday, ZonedDateTime, civil::Date, tz::TimeZone};
use serde::Serialize;

const DEFAULT_TIMEZONE: &str = "Asia/Bangkok";
const MIN_YEAR: i16 = 1900;
const MAX_YEAR: i16 = 2200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeriodKind {
    Day,
    Week,
    Month,
    Custom,
}

impl PeriodKind {
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.map(str::trim).unwrap_or_default().to_ascii_lowercase().as_str() {
            "day" => Self::Day,
            "week" => Self::Week,
            "custom" => Self::Custom,
            _ => Self::Month,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Custom => "custom",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PeriodQueryInput<'a> {
    pub period: Option<&'a str>,
    pub date: Option<&'a str>,
    pub from: Option<&'a str>,
    pub to: Option<&'a str>,
}

/// Inclusive local-date bounds paired with exact half-open UTC timestamps `[start_utc, end_utc)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateRange {
    pub start_date: Date,
    pub end_date: Date,
    pub start_utc: Timestamp,
    pub end_utc: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PeriodFilters {
    pub period: String,
    pub date: String,
    pub start_date: String,
    pub end_date: String,
    pub prev_date: Option<String>,
    pub next_date: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ResolvedPeriod {
    pub range: DateRange,
    pub filters: PeriodFilters,
    pub error: Option<String>,
}

/// Validates an IANA timezone name so both `jiff` and PostgreSQL `AT TIME ZONE` agree on the same zone.
pub fn resolve_timezone_name(timezone: &str) -> (&str, TimeZone) {
    if let Ok(tz) = TimeZone::get(timezone) {
        (timezone, tz)
    } else if let Ok(tz) = TimeZone::get(DEFAULT_TIMEZONE) {
        (DEFAULT_TIMEZONE, tz)
    } else {
        ("UTC", TimeZone::UTC)
    }
}

pub fn normalize_timezone(timezone: &str) -> &str {
    resolve_timezone_name(timezone).0
}

pub fn resolve_timezone(timezone: &str) -> TimeZone {
    resolve_timezone_name(timezone).1
}

/// Converts inclusive local calendar dates `[start_date, end_date]` in `tz` into a half-open
/// UTC window `[start_utc, end_utc)` suitable for indexed `effective_at` comparisons.
pub fn date_window_utc(start_date: Date, end_date: Date, tz: &TimeZone) -> laravel::Result<(Timestamp, Timestamp)> {
    let next_day = end_date.tomorrow()?;
    let start_utc = start_date.to_zoned_datetime(tz.clone())?.timestamp();
    let end_utc = next_day.to_zoned_datetime(tz.clone())?.timestamp();
    Ok((start_utc, end_utc))
}

pub fn resolve(input: PeriodQueryInput<'_>, timezone: &str) -> laravel::Result<ResolvedPeriod> {
    resolve_at(input, timezone, laravel::now())
}

pub fn resolve_at(input: PeriodQueryInput<'_>, timezone: &str, now: ZonedDateTime) -> laravel::Result<ResolvedPeriod> {
    let tz = resolve_timezone(timezone);
    let today = now.with_time_zone(tz.clone()).date();
    let kind = PeriodKind::parse(input.period);

    match kind {
        PeriodKind::Custom => resolve_custom(input.from, input.to, today, &tz),
        PeriodKind::Day | PeriodKind::Week | PeriodKind::Month => {
            let anchor = parse_date(input.date).unwrap_or(today);
            build_standard_period(kind, anchor, &tz, None)
        }
    }
}

fn resolve_custom(
    raw_from: Option<&str>,
    raw_to: Option<&str>,
    today: Date,
    tz: &TimeZone,
) -> laravel::Result<ResolvedPeriod> {
    let from_trimmed = raw_from.map(str::trim).filter(|s| !s.is_empty());
    let to_trimmed = raw_to.map(str::trim).filter(|s| !s.is_empty());

    let (Some(from_str), Some(to_str)) = (from_trimmed, to_trimmed) else {
        return build_standard_period(
            PeriodKind::Month,
            today,
            tz,
            Some("Choose both start and end dates for a custom range.".to_owned()),
        );
    };

    let (Some(start_date), Some(end_date)) = (parse_date(Some(from_str)), parse_date(Some(to_str))) else {
        return build_standard_period(
            PeriodKind::Month,
            today,
            tz,
            Some("Enter valid YYYY-MM-DD dates for the custom range.".to_owned()),
        );
    };

    if start_date > end_date {
        return build_standard_period(
            PeriodKind::Month,
            today,
            tz,
            Some("Start date must be on or before end date.".to_owned()),
        );
    }

    let (start_utc, end_utc) = date_window_utc(start_date, end_date, tz)?;
    Ok(ResolvedPeriod {
        range: DateRange {
            start_date,
            end_date,
            start_utc,
            end_utc,
        },
        filters: PeriodFilters {
            period: PeriodKind::Custom.as_str().to_owned(),
            date: start_date.to_string(),
            start_date: start_date.to_string(),
            end_date: end_date.to_string(),
            prev_date: None,
            next_date: None,
        },
        error: None,
    })
}

fn build_standard_period(
    kind: PeriodKind,
    anchor: Date,
    tz: &TimeZone,
    error: Option<String>,
) -> laravel::Result<ResolvedPeriod> {
    let (start_date, end_date, prev_date, next_date) = match kind {
        PeriodKind::Day => {
            let prev = anchor.yesterday().ok().map(|d| d.to_string());
            let next = anchor.tomorrow().ok().map(|d| d.to_string());
            (anchor, anchor, prev, next)
        }
        PeriodKind::Week => {
            // FR-RP-01: weeks begin on Sunday and end on Saturday.
            let offset = days_since_sunday(anchor.weekday());
            let start = anchor.checked_sub(offset.days())?;
            let end = start.checked_add(6.days())?;
            let prev = start.checked_sub(7.days()).ok().map(|d| d.to_string());
            let next = start.checked_add(7.days()).ok().map(|d| d.to_string());
            (start, end, prev, next)
        }
        PeriodKind::Month | PeriodKind::Custom => {
            let start = anchor.first_of_month();
            let end = anchor.last_of_month();
            let prev = start.yesterday().ok().map(|d| d.first_of_month().to_string());
            let next = end.tomorrow().ok().map(|d| d.first_of_month().to_string());
            (start, end, prev, next)
        }
    };

    let (start_utc, end_utc) = date_window_utc(start_date, end_date, tz)?;
    Ok(ResolvedPeriod {
        range: DateRange {
            start_date,
            end_date,
            start_utc,
            end_utc,
        },
        filters: PeriodFilters {
            period: kind.as_str().to_owned(),
            date: start_date.to_string(),
            start_date: start_date.to_string(),
            end_date: end_date.to_string(),
            prev_date,
            next_date,
        },
        error,
    })
}

fn days_since_sunday(weekday: Weekday) -> i64 {
    match weekday {
        Weekday::Sunday => 0,
        Weekday::Monday => 1,
        Weekday::Tuesday => 2,
        Weekday::Wednesday => 3,
        Weekday::Thursday => 4,
        Weekday::Friday => 5,
        Weekday::Saturday => 6,
    }
}

pub fn parse_date(raw: Option<&str>) -> Option<Date> {
    let trimmed = raw?.trim();
    if trimmed.len() != 10 {
        return None;
    }
    let date = trimmed.parse::<Date>().ok()?;
    (MIN_YEAR..=MAX_YEAR).contains(&date.year()).then_some(date)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc_now(iso: &str) -> ZonedDateTime {
        iso.parse::<Timestamp>().unwrap().to_zoned_datetime(TimeZone::UTC)
    }

    #[test]
    fn day_period_uses_user_timezone_midnight_boundaries() {
        // 2026-12-11T17:30:00Z is 2026-12-12 00:30:00 in Asia/Bangkok (+07:00)
        let resolved = resolve_at(
            PeriodQueryInput {
                period: Some("day"),
                ..Default::default()
            },
            "Asia/Bangkok",
            utc_now("2026-12-11T17:30:00Z"),
        )
        .unwrap();

        assert_eq!(resolved.filters.period, "day");
        assert_eq!(resolved.filters.start_date, "2026-12-12");
        assert_eq!(resolved.filters.end_date, "2026-12-12");
        assert_eq!(resolved.filters.prev_date.as_deref(), Some("2026-12-11"));
        assert_eq!(resolved.filters.next_date.as_deref(), Some("2026-12-13"));
        assert_eq!(resolved.range.start_utc.to_string(), "2026-12-11T17:00:00Z");
        assert_eq!(resolved.range.end_utc.to_string(), "2026-12-12T17:00:00Z");
        assert!(resolved.error.is_none());
    }

    #[test]
    fn week_period_starts_on_sunday_for_any_anchor_day() {
        // 2026-12-06 is Sunday, 2026-12-09 is Wednesday, 2026-12-12 is Saturday
        for anchor in ["2026-12-06", "2026-12-09", "2026-12-12"] {
            let resolved = resolve_at(
                PeriodQueryInput {
                    period: Some("week"),
                    date: Some(anchor),
                    ..Default::default()
                },
                "Asia/Bangkok",
                utc_now("2026-12-12T05:00:00Z"),
            )
            .unwrap();

            assert_eq!(resolved.filters.start_date, "2026-12-06", "anchor={anchor}");
            assert_eq!(resolved.filters.end_date, "2026-12-12", "anchor={anchor}");
            assert_eq!(resolved.filters.prev_date.as_deref(), Some("2026-11-29"));
            assert_eq!(resolved.filters.next_date.as_deref(), Some("2026-12-13"));
            assert_eq!(resolved.range.start_utc.to_string(), "2026-12-05T17:00:00Z");
            assert_eq!(resolved.range.end_utc.to_string(), "2026-12-12T17:00:00Z");
        }
    }

    #[test]
    fn month_period_handles_leap_year_and_month_navigation() {
        let resolved = resolve_at(
            PeriodQueryInput {
                period: Some("month"),
                date: Some("2028-02-15"),
                ..Default::default()
            },
            "Asia/Bangkok",
            utc_now("2026-12-12T05:00:00Z"),
        )
        .unwrap();

        assert_eq!(resolved.filters.start_date, "2028-02-01");
        assert_eq!(resolved.filters.end_date, "2028-02-29");
        assert_eq!(resolved.filters.prev_date.as_deref(), Some("2028-01-01"));
        assert_eq!(resolved.filters.next_date.as_deref(), Some("2028-03-01"));
    }

    #[test]
    fn dst_days_produce_exact_23_and_25_hour_utc_windows() {
        // America/New_York spring forward: 2026-03-08 (23h day: EST -05:00 -> EDT -04:00)
        let spring = resolve_at(
            PeriodQueryInput {
                period: Some("day"),
                date: Some("2026-03-08"),
                ..Default::default()
            },
            "America/New_York",
            utc_now("2026-03-08T12:00:00Z"),
        )
        .unwrap();
        assert_eq!(spring.range.start_utc.to_string(), "2026-03-08T05:00:00Z");
        assert_eq!(spring.range.end_utc.to_string(), "2026-03-09T04:00:00Z");

        // America/New_York fall back: 2026-11-01 (25h day: EDT -04:00 -> EST -05:00)
        let fall = resolve_at(
            PeriodQueryInput {
                period: Some("day"),
                date: Some("2026-11-01"),
                ..Default::default()
            },
            "America/New_York",
            utc_now("2026-11-01T12:00:00Z"),
        )
        .unwrap();
        assert_eq!(fall.range.start_utc.to_string(), "2026-11-01T04:00:00Z");
        assert_eq!(fall.range.end_utc.to_string(), "2026-11-02T05:00:00Z");
    }

    #[test]
    fn custom_period_validates_dates_and_falls_back_cleanly() {
        let valid = resolve_at(
            PeriodQueryInput {
                period: Some("custom"),
                from: Some("2026-11-10"),
                to: Some("2026-11-20"),
                ..Default::default()
            },
            "Asia/Bangkok",
            utc_now("2026-12-12T05:00:00Z"),
        )
        .unwrap();
        assert!(valid.error.is_none());
        assert_eq!(valid.filters.period, "custom");
        assert_eq!(valid.filters.start_date, "2026-11-10");
        assert_eq!(valid.filters.end_date, "2026-11-20");
        assert!(valid.filters.prev_date.is_none());
        assert!(valid.filters.next_date.is_none());

        let inverted = resolve_at(
            PeriodQueryInput {
                period: Some("custom"),
                from: Some("2026-11-25"),
                to: Some("2026-11-20"),
                ..Default::default()
            },
            "Asia/Bangkok",
            utc_now("2026-12-12T05:00:00Z"),
        )
        .unwrap();
        assert!(inverted.error.is_some());
        assert_eq!(inverted.filters.period, "month");
        assert_eq!(inverted.filters.start_date, "2026-12-01");
        assert_eq!(inverted.filters.end_date, "2026-12-31");

        let malformed = resolve_at(
            PeriodQueryInput {
                period: Some("custom"),
                from: Some("2026-02-31"),
                to: Some("2026-03-05"),
                ..Default::default()
            },
            "Asia/Bangkok",
            utc_now("2026-12-12T05:00:00Z"),
        )
        .unwrap();
        assert!(malformed.error.is_some());
    }

    #[test]
    fn extreme_years_and_invalid_timezones_fall_back_safely() {
        // Year 9999 / 0001 must never overflow tomorrow() or timezone bounds into a 500 error.
        let extreme_day = resolve_at(
            PeriodQueryInput {
                period: Some("day"),
                date: Some("9999-12-31"),
                ..Default::default()
            },
            "Asia/Bangkok",
            utc_now("2026-12-12T05:00:00Z"),
        )
        .unwrap();
        assert_eq!(extreme_day.filters.start_date, "2026-12-12");

        let extreme_custom = resolve_at(
            PeriodQueryInput {
                period: Some("custom"),
                from: Some("9999-12-01"),
                to: Some("9999-12-31"),
                ..Default::default()
            },
            "Asia/Bangkok",
            utc_now("2026-12-12T05:00:00Z"),
        )
        .unwrap();
        assert!(extreme_custom.error.is_some());
        assert_eq!(extreme_custom.filters.period, "month");

        assert_eq!(normalize_timezone("Invalid/Zone"), "Asia/Bangkok");
        assert_eq!(normalize_timezone("America/New_York"), "America/New_York");
    }
}

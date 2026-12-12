use laravel::time::{Timestamp, civil::Date, tz::TimeZone};

/// Returns true when `value` is an ISO-8601 timestamp with an explicit UTC or offset suffix that
/// PostgreSQL can cast to `timestamptz`, e.g. `2026-12-09T14:30:00Z` or `2026-12-09T21:30:00+07:00`.
///
/// Checks the real calendar (month lengths, leap years) and the offset range so impossible
/// values become validation errors instead of database cast failures.
pub fn is_valid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 20 || !bytes[..19].is_ascii() {
        return false;
    }
    let shape_ok = bytes[4] == b'-'
        && bytes[7] == b'-'
        && (bytes[10] == b'T' || bytes[10] == b' ')
        && bytes[13] == b':'
        && bytes[16] == b':';
    if !shape_ok {
        return false;
    }

    let (Some(year), Some(month), Some(day), Some(hour), Some(minute), Some(second)) = (
        digits(&value[0..4]),
        digits(&value[5..7]),
        digits(&value[8..10]),
        digits(&value[11..13]),
        digits(&value[14..16]),
        digits(&value[17..19]),
    ) else {
        return false;
    };

    if year == 0 || !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return false;
    }
    if hour > 23 || minute > 59 || second > 59 {
        return false;
    }

    is_valid_suffix(&value[19..])
}

fn is_valid_suffix(rest: &str) -> bool {
    let rest = match rest.strip_prefix('.') {
        Some(after_dot) => {
            let count = after_dot.bytes().take_while(u8::is_ascii_digit).count();
            if count == 0 {
                return false;
            }
            &after_dot[count..]
        }
        None => rest,
    };

    if rest == "Z" || rest == "z" {
        return true;
    }

    let Some(sign_stripped) = rest.strip_prefix('+').or_else(|| rest.strip_prefix('-')) else {
        return false;
    };
    let bytes = sign_stripped.as_bytes();
    if bytes.len() != 5 || bytes[2] != b':' {
        return false;
    }
    match (digits(&sign_stripped[0..2]), digits(&sign_stripped[3..5])) {
        (Some(hours), Some(minutes)) => hours <= 14 && minutes <= 59,
        _ => false,
    }
}

fn digits(part: &str) -> Option<u32> {
    if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn is_leap_year(year: u32) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

/// Parses a strict `YYYY-MM-DD` calendar date (years 0001..=9999).
pub fn parse_calendar_date(raw: &str) -> Option<Date> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 10 || !bytes.is_ascii() || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year = digits(&trimmed[0..4])?;
    if year == 0 {
        return None;
    }
    trimmed.parse::<Date>().ok()
}

/// Returns today's calendar date in the given IANA timezone according to the application clock.
pub fn today_in_timezone(tz: &TimeZone) -> Date {
    laravel::now().with_time_zone(tz.clone()).date()
}

/// Converts a local calendar date into `23:59:59` in `tz` as a UTC `Timestamp` (BR-14).
pub fn local_end_of_day_utc(date: Date, tz: &TimeZone) -> laravel::Result<Timestamp> {
    let zoned = tz.to_ambiguous_zoned_datetime(date.at(23, 59, 59, 0)).compatible()?;
    Ok(zoned.timestamp())
}

/// Returns true when two ISO-8601 timestamps represent the exact same UTC instant.
pub fn same_instant(a: &str, b: &str) -> bool {
    match (a.trim().parse::<Timestamp>(), b.trim().parse::<Timestamp>()) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_calendar_dates_and_computes_local_end_of_day() {
        assert_eq!(parse_calendar_date("2026-12-15"), Some(Date::constant(2026, 12, 15)));
        assert_eq!(parse_calendar_date("2028-02-29"), Some(Date::constant(2028, 2, 29)));
        assert_eq!(parse_calendar_date("2026-02-29"), None);
        assert_eq!(parse_calendar_date("2026-1-5"), None);
        assert_eq!(parse_calendar_date("0000-01-01"), None);

        let bkk = TimeZone::get("Asia/Bangkok").unwrap();
        let due = local_end_of_day_utc(Date::constant(2026, 12, 15), &bkk).unwrap();
        assert_eq!(due.to_string(), "2026-12-15T16:59:59Z");

        assert!(same_instant("2026-12-15T16:59:59Z", "2026-12-15T23:59:59+07:00"));
        assert!(!same_instant("2026-12-15T16:59:59Z", "2026-12-15T17:00:00Z"));
    }

    #[test]
    fn accepts_valid_timestamps() {
        assert!(is_valid("2026-12-09T14:30:00Z"));
        assert!(is_valid("2026-12-09T21:30:00+07:00"));
        assert!(is_valid("2026-12-09 21:30:00.123-05:30"));
        assert!(is_valid("2028-02-29T00:00:00Z"));
        assert!(is_valid("2000-02-29T00:00:00Z"));
    }

    #[test]
    fn rejects_impossible_dates_and_offsets() {
        assert!(!is_valid("2026-02-31T00:00:00Z"));
        assert!(!is_valid("2026-02-29T00:00:00Z"));
        assert!(!is_valid("1900-02-29T00:00:00Z"));
        assert!(!is_valid("2026-04-31T00:00:00Z"));
        assert!(!is_valid("0000-01-01T00:00:00Z"));
        assert!(!is_valid("2026-12-09T24:00:00Z"));
        assert!(!is_valid("2026-12-09T14:30:00+99:99"));
        assert!(!is_valid("2026-12-09T14:30:00+15:00"));
        assert!(!is_valid("2026-12-09T14:30:00"));
        assert!(!is_valid("2026-12-09T14:30:00."));
        assert!(!is_valid("2026-1a-09T14:30:00Z"));
        assert!(!is_valid("2026-12-0９T14:30:00Z"));
    }
}

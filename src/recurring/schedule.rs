use laravel::time::{Span, civil::Date};

/// Fixed lookahead horizon for recurring occurrence generation (BR-05, FR-RE-03, shared-database.md §3).
pub const LOOKAHEAD_MONTHS: i32 = 3;
/// Maximum interval accepted by form validation; the calculator tolerates any DB `interval >= 1`.
pub const MAX_FREQUENCY_INTERVAL: i32 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrequencyUnit {
    Day,
    Week,
    Month,
    Year,
}

impl FrequencyUnit {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "day" => Some(Self::Day),
            "week" => Some(Self::Week),
            "month" => Some(Self::Month),
            "year" => Some(Self::Year),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Year => "year",
        }
    }
}

/// Computes the 3-month lookahead horizon from `today`, month-end clamped (BR-05).
pub fn horizon_for(today: Date) -> Option<Date> {
    add_months_clamped(today, i64::from(LOOKAHEAD_MONTHS))
}

/// Adds `months` calendar months to `date`, clamping day-of-month to the target month's length (BR-04).
pub fn add_months_clamped(date: Date, months: i64) -> Option<Date> {
    let base_months = i64::from(date.year())
        .checked_mul(12)?
        .checked_add(i64::from(date.month()) - 1)?;
    let total_months = base_months.checked_add(months)?;
    let target_year = total_months.div_euclid(12);
    let target_month = (total_months.rem_euclid(12) + 1) as i8;
    if !(1..=9999).contains(&target_year) {
        return None;
    }
    let year_i16 = i16::try_from(target_year).ok()?;
    let max_day = days_in_month(year_i16, target_month);
    let clamped_day = date.day().min(max_day);
    Date::new(year_i16, target_month, clamped_day).ok()
}

/// Computes occurrence `step` (`0`-indexed) anchored directly on `start_date` (BR-04).
/// Uses checked arithmetic throughout so any valid DB `interval >= 1` never panics on overflow.
pub fn occurrence_at(start_date: Date, unit: FrequencyUnit, interval: i32, step: u64) -> Option<Date> {
    if interval < 1 {
        return None;
    }
    if step == 0 {
        return Some(start_date);
    }
    let interval_u64 = u64::try_from(interval).ok()?;
    match unit {
        FrequencyUnit::Day => {
            let days = step.checked_mul(interval_u64)?;
            checked_add_days(start_date, days)
        }
        FrequencyUnit::Week => {
            let days = step.checked_mul(interval_u64)?.checked_mul(7)?;
            checked_add_days(start_date, days)
        }
        FrequencyUnit::Month => {
            let months = i64::try_from(step.checked_mul(interval_u64)?).ok()?;
            add_months_clamped(start_date, months)
        }
        FrequencyUnit::Year => {
            let months = i64::try_from(step.checked_mul(interval_u64)?.checked_mul(12)?).ok()?;
            add_months_clamped(start_date, months)
        }
    }
}

/// Computes all occurrence dates `d` satisfying:
/// - `d <= min(horizon_inclusive, end_date)`
/// - `after_exclusive.is_none_or(|w| d > w)`
///
/// Fast-forwards analytically when `start_date` is far before `after_exclusive`.
pub fn occurrences_in_window(
    start_date: Date,
    unit: FrequencyUnit,
    interval: i32,
    after_exclusive: Option<Date>,
    horizon_inclusive: Date,
    end_date: Option<Date>,
) -> Vec<Date> {
    if interval < 1 {
        return Vec::new();
    }
    let upper = match end_date {
        Some(end) => horizon_inclusive.min(end),
        None => horizon_inclusive,
    };
    if start_date > upper {
        return Vec::new();
    }
    if after_exclusive.is_some_and(|watermark| watermark >= upper) {
        return Vec::new();
    }

    let mut step = initial_step(start_date, unit, interval, after_exclusive);
    let mut dates = Vec::new();

    while let Some(date) = occurrence_at(start_date, unit, interval, step) {
        if date > upper {
            break;
        }
        if after_exclusive.is_none_or(|watermark| date > watermark) {
            dates.push(date);
        }
        let Some(next_step) = step.checked_add(1) else {
            break;
        };
        step = next_step;
    }

    dates
}

/// Safe lower-bound estimate of the first `step` whose occurrence can be `> after_exclusive`.
fn initial_step(start_date: Date, unit: FrequencyUnit, interval: i32, after_exclusive: Option<Date>) -> u64 {
    let Some(watermark) = after_exclusive else {
        return 0;
    };
    if watermark <= start_date {
        return 0;
    }
    let Ok(interval_u64) = u64::try_from(interval) else {
        return 0;
    };

    let estimated = match unit {
        FrequencyUnit::Day => {
            let days = start_date.until(watermark).ok().map(|s| s.get_days()).unwrap_or(0);
            if days <= 0 { 0 } else { (days as u64) / interval_u64 }
        }
        FrequencyUnit::Week => {
            let days = start_date.until(watermark).ok().map(|s| s.get_days()).unwrap_or(0);
            let step_days = interval_u64.saturating_mul(7);
            if days <= 0 || step_days == 0 {
                0
            } else {
                (days as u64) / step_days
            }
        }
        FrequencyUnit::Month => {
            let months = (i64::from(watermark.year()) - i64::from(start_date.year())) * 12
                + (i64::from(watermark.month()) - i64::from(start_date.month()));
            if months <= 0 { 0 } else { (months as u64) / interval_u64 }
        }
        FrequencyUnit::Year => {
            let years = i64::from(watermark.year()) - i64::from(start_date.year());
            if years <= 0 { 0 } else { (years as u64) / interval_u64 }
        }
    };

    // Step back by 1 so month-end clamping never skips an occurrence on the boundary.
    estimated.saturating_sub(1)
}

fn checked_add_days(date: Date, days: u64) -> Option<Date> {
    let days_i64 = i64::try_from(days).ok()?;
    let span = Span::new().try_days(days_i64).ok()?;
    date.checked_add(span).ok()
}

fn days_in_month(year: i16, month: i8) -> i8 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn is_leap_year(year: i16) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i16, m: i8, day: i8) -> Date {
        Date::new(y, m, day).unwrap()
    }

    #[test]
    fn monthly_anchors_on_start_date_and_clamps_month_end_br_04() {
        let dates = occurrences_in_window(d(2026, 1, 31), FrequencyUnit::Month, 1, None, d(2026, 5, 31), None);
        assert_eq!(
            dates,
            vec![
                d(2026, 1, 31),
                d(2026, 2, 28),
                d(2026, 3, 31),
                d(2026, 4, 30),
                d(2026, 5, 31),
            ]
        );
    }

    #[test]
    fn yearly_leap_day_clamps_and_returns_on_next_leap_year_br_04() {
        let dates = occurrences_in_window(d(2024, 2, 29), FrequencyUnit::Year, 1, None, d(2028, 3, 1), None);
        assert_eq!(
            dates,
            vec![
                d(2024, 2, 29),
                d(2025, 2, 28),
                d(2026, 2, 28),
                d(2027, 2, 28),
                d(2028, 2, 29),
            ]
        );
    }

    #[test]
    fn multi_unit_intervals_and_end_date_cap_work_accurately() {
        let biweekly = occurrences_in_window(
            d(2026, 12, 1),
            FrequencyUnit::Week,
            2,
            None,
            d(2027, 3, 1),
            Some(d(2027, 1, 5)),
        );
        assert_eq!(biweekly, vec![d(2026, 12, 1), d(2026, 12, 15), d(2026, 12, 29)]);

        // FR-RE-09 example: monthly rule started on 31st of previous month, watermark = today - 1
        let past_start = occurrences_in_window(
            d(2026, 1, 31),
            FrequencyUnit::Month,
            1,
            Some(d(2026, 2, 9)),
            d(2026, 5, 10),
            None,
        );
        assert_eq!(past_start, vec![d(2026, 2, 28), d(2026, 3, 31), d(2026, 4, 30)]);
    }

    #[test]
    fn fast_forwards_far_past_daily_and_monthly_rules_without_skipping() {
        let daily = occurrences_in_window(
            d(2016, 1, 1),
            FrequencyUnit::Day,
            1,
            Some(d(2026, 12, 10)),
            d(2026, 12, 13),
            None,
        );
        assert_eq!(daily, vec![d(2026, 12, 11), d(2026, 12, 12), d(2026, 12, 13)]);

        let monthly = occurrences_in_window(
            d(2016, 1, 31),
            FrequencyUnit::Month,
            1,
            Some(d(2026, 1, 31)),
            d(2026, 4, 30),
            None,
        );
        assert_eq!(monthly, vec![d(2026, 2, 28), d(2026, 3, 31), d(2026, 4, 30)]);
    }

    #[test]
    fn extreme_intervals_and_max_dates_never_panic() {
        // Large DB interval written by sister edition (plan §3.B)
        let huge_interval = occurrences_in_window(
            d(2026, 12, 12),
            FrequencyUnit::Day,
            i32::MAX,
            None,
            d(2027, 3, 12),
            None,
        );
        assert_eq!(huge_interval, vec![d(2026, 12, 12)]);

        let huge_month = occurrences_in_window(
            d(2026, 12, 12),
            FrequencyUnit::Month,
            i32::MAX,
            None,
            d(2027, 3, 12),
            None,
        );
        assert_eq!(huge_month, vec![d(2026, 12, 12)]);

        // Start date near 9999-12-31
        let max_date = occurrences_in_window(d(9999, 12, 31), FrequencyUnit::Day, 1, None, d(9999, 12, 31), None);
        assert_eq!(max_date, vec![d(9999, 12, 31)]);

        assert_eq!(horizon_for(d(9999, 11, 1)), None);
        assert_eq!(horizon_for(d(2026, 11, 30)), Some(d(2027, 2, 28)));
    }
}

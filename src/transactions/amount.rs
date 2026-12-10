/// Minimum allowed amount in satang (0.01 THB, FR-VA-01).
pub const MIN_SATANG: i64 = 1;
/// Maximum allowed amount in satang (9,999,999.99 THB, FR-VA-01).
pub const MAX_SATANG: i64 = 999_999_999;

/// Parses and validates a decimal THB amount string (FR-VA-01),
/// returning a canonical two-decimal string (e.g. `"120.50"`).
pub fn parse_canonical(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Enter an amount.");
    }
    if trimmed.starts_with('-') || trimmed.starts_with('+') {
        return Err("Enter an amount between 0.01 and 9,999,999.99.");
    }

    let mut parts = trimmed.split('.');
    let whole_str = parts.next().unwrap_or_default();
    let frac_str = parts.next();
    if parts.next().is_some() {
        return Err("Enter a valid amount.");
    }

    if whole_str.is_empty() || !whole_str.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Enter a valid amount.");
    }

    let frac_satang: i64 = match frac_str {
        None => 0,
        Some(f) if f.is_empty() || f.len() > 2 || !f.bytes().all(|b| b.is_ascii_digit()) => {
            return Err("Enter an amount with up to 2 decimal places.");
        }
        Some(f) if f.len() == 1 => f.parse::<i64>().unwrap_or(0) * 10,
        Some(f) => f.parse::<i64>().unwrap_or(0),
    };

    let whole: i64 = whole_str
        .parse()
        .map_err(|_| "Enter an amount between 0.01 and 9,999,999.99.")?;

    let satang = whole
        .checked_mul(100)
        .and_then(|v| v.checked_add(frac_satang))
        .ok_or("Enter an amount between 0.01 and 9,999,999.99.")?;

    if !(MIN_SATANG..=MAX_SATANG).contains(&satang) {
        return Err("Enter an amount between 0.01 and 9,999,999.99.");
    }

    Ok(format!("{}.{:02}", satang / 100, satang % 100))
}

#[cfg(test)]
mod tests {
    use super::parse_canonical;

    #[test]
    fn accepts_valid_amounts() {
        assert_eq!(parse_canonical("0.01"), Ok("0.01".into()));
        assert_eq!(parse_canonical("50"), Ok("50.00".into()));
        assert_eq!(parse_canonical("125.5"), Ok("125.50".into()));
        assert_eq!(parse_canonical(" 9999999.99 "), Ok("9999999.99".into()));
    }

    #[test]
    fn rejects_invalid_amounts() {
        assert!(parse_canonical("").is_err());
        assert!(parse_canonical("0").is_err());
        assert!(parse_canonical("0.00").is_err());
        assert!(parse_canonical("-10").is_err());
        assert!(parse_canonical("10000000.00").is_err());
        assert!(parse_canonical("12.345").is_err());
        assert!(parse_canonical("12.").is_err());
        assert!(parse_canonical("abc").is_err());
    }
}

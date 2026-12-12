use laravel::str::Uuid;
use laravel::time::tz::TimeZone;
use laravel::validation::invalid;

use super::repository;

/// Upper bound on IANA timezone identifier length (longest standard zone is ~32 chars).
pub const MAX_TIMEZONE_LEN: usize = 64;

/// Strictly validates an IANA timezone name (DR-07) and returns jiff's canonical identifier
/// (shared with the ASP.NET Core edition). Unlike read paths, writes never fall back silently.
pub fn validate_timezone(raw: &str) -> Result<String, &'static str> {
    if raw.chars().any(char::is_control) {
        return Err("Choose a valid IANA timezone.");
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Choose a timezone.");
    }
    if trimmed.len() > MAX_TIMEZONE_LEN {
        return Err("Choose a valid IANA timezone.");
    }
    let Ok(tz) = TimeZone::get(trimmed) else {
        return Err("Choose a valid IANA timezone.");
    };
    let Some(canonical) = tz.iana_name() else {
        return Err("Choose a valid IANA timezone.");
    };
    Ok(canonical.to_owned())
}

pub async fn update_timezone(user_id: Uuid, raw_timezone: &str) -> laravel::Result<String> {
    let canonical = match validate_timezone(raw_timezone) {
        Ok(tz) => tz,
        Err(message) => invalid!(timezone => message),
    };
    repository::update_timezone(user_id, &canonical).await?;
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_canonicalizes_iana_timezones() {
        assert_eq!(validate_timezone("Asia/Bangkok"), Ok("Asia/Bangkok".to_owned()));
        assert_eq!(validate_timezone("  asia/bangkok  "), Ok("Asia/Bangkok".to_owned()));
        assert_eq!(validate_timezone("America/New_York"), Ok("America/New_York".to_owned()));
        assert_eq!(validate_timezone("UTC"), Ok("UTC".to_owned()));
    }

    #[test]
    fn rejects_invalid_empty_control_and_overlong_timezones() {
        assert_eq!(validate_timezone(""), Err("Choose a timezone."));
        assert_eq!(validate_timezone("   "), Err("Choose a timezone."));
        assert!(validate_timezone("Mars/Olympus").is_err());
        assert!(validate_timezone("UTC+7").is_err());
        assert!(validate_timezone("Asia/Bangkok\n").is_err());
        assert!(validate_timezone("Asia/\0Bangkok").is_err());
        assert!(validate_timezone(&"A".repeat(MAX_TIMEZONE_LEN + 1)).is_err());
    }
}

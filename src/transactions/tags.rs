use std::collections::HashSet;

/// Maximum number of tags allowed per transaction / recurring rule (FR-VA-05).
pub const MAX_TAGS: usize = 10;
/// Maximum Unicode character length of a single tag (FR-VA-04).
pub const MAX_TAG_CHARS: usize = 50;
/// Maximum Unicode character length of a payment method (FR-VA-04, FR-PM-01).
pub const MAX_PAYMENT_METHOD_CHARS: usize = 50;

/// Case-folded key used to detect duplicate tags within the same transaction (FR-TG-02).
pub fn tag_key(tag: &str) -> String {
    tag.to_lowercase()
}

/// Validates and trims an optional free-text payment method (FR-PM-01, FR-VA-04).
/// Shared with Phase 6 recurring rules. Blank input normalizes to `Ok(None)`.
pub fn validate_payment_method(raw: Option<&str>) -> Result<Option<String>, &'static str> {
    let Some(trimmed) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    if trimmed.chars().any(char::is_control) {
        return Err("Payment method cannot contain control characters.");
    }
    if trimmed.chars().count() > MAX_PAYMENT_METHOD_CHARS {
        return Err("Enter a payment method up to 50 characters.");
    }
    Ok(Some(trimmed.to_owned()))
}

/// Validates and trims tags for a transaction or recurring rule (FR-TG-01, FR-TG-02, FR-VA-04, FR-VA-05).
/// Preserves the user's original casing and order while rejecting blanks, control characters,
/// >50 chars, >10 tags, and case-insensitive duplicates.
pub fn validate_tags(raw: &[String]) -> Result<Vec<String>, &'static str> {
    if raw.len() > MAX_TAGS {
        return Err("You can add up to 10 tags.");
    }

    let mut seen = HashSet::with_capacity(raw.len());
    let mut cleaned = Vec::with_capacity(raw.len());

    for entry in raw {
        let trimmed = entry.trim();
        let len = trimmed.chars().count();
        if len == 0 {
            return Err("Tags cannot be blank.");
        }
        if trimmed.chars().any(char::is_control) {
            return Err("Tags cannot contain control characters.");
        }
        if len > MAX_TAG_CHARS {
            return Err("Each tag must be up to 50 characters.");
        }
        let key = tag_key(trimmed);
        if !seen.insert(key) {
            return Err("Duplicate tags are not allowed.");
        }
        cleaned.push(trimmed.to_owned());
    }

    Ok(cleaned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_payment_method_bounds() {
        assert_eq!(validate_payment_method(None), Ok(None));
        assert_eq!(validate_payment_method(Some("")), Ok(None));
        assert_eq!(validate_payment_method(Some("   \t ")), Ok(None));
        assert_eq!(
            validate_payment_method(Some("  PromptPay  ")),
            Ok(Some("PromptPay".to_owned()))
        );

        assert!(validate_payment_method(Some("Cash\0card")).is_err());
        assert!(validate_payment_method(Some("Cash\ncard")).is_err());

        let exact = "ก".repeat(MAX_PAYMENT_METHOD_CHARS);
        assert_eq!(validate_payment_method(Some(&exact)), Ok(Some(exact)));

        let too_long = "ก".repeat(MAX_PAYMENT_METHOD_CHARS + 1);
        assert!(validate_payment_method(Some(&too_long)).is_err());
    }

    #[test]
    fn validates_tags_order_casing_limits_and_case_insensitive_uniqueness() {
        assert_eq!(validate_tags(&[]), Ok(Vec::new()));

        let input = vec![
            "  Coffee ".to_owned(),
            "อาหาร,กลางวัน".to_owned(),
            "\"quoted\" \\ {braces}".to_owned(),
        ];
        assert_eq!(
            validate_tags(&input),
            Ok(vec![
                "Coffee".to_owned(),
                "อาหาร,กลางวัน".to_owned(),
                "\"quoted\" \\ {braces}".to_owned(),
            ])
        );

        // Blank and control-character tags rejected
        assert!(validate_tags(&["   ".to_owned()]).is_err());
        assert!(validate_tags(&["bad\0tag".to_owned()]).is_err());
        assert!(validate_tags(&["bad\ntag".to_owned()]).is_err());

        // Exact 50 Unicode chars accepted, 51 rejected
        let exact = "ง".repeat(MAX_TAG_CHARS);
        assert_eq!(validate_tags(std::slice::from_ref(&exact)), Ok(vec![exact]));
        let too_long = "ง".repeat(MAX_TAG_CHARS + 1);
        assert!(validate_tags(&[too_long]).is_err());

        // Case-insensitive duplicates rejected (FR-TG-02)
        assert!(validate_tags(&["Work".to_owned(), "work".to_owned()]).is_err());
        assert!(validate_tags(&["  Café ".to_owned(), "café".to_owned()]).is_err());

        // Exact 10 tags accepted, 11 rejected (FR-VA-05)
        let ten: Vec<String> = (1..=MAX_TAGS).map(|i| format!("tag-{i}")).collect();
        assert_eq!(validate_tags(&ten), Ok(ten.clone()));
        let mut eleven = ten;
        eleven.push("tag-11".to_owned());
        assert!(validate_tags(&eleven).is_err());
    }
}

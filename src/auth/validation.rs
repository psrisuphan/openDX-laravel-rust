/// Normalizes a username per FR-VA-07 (trimmed, ASCII lowercase).
pub fn normalize_username(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
}

/// Validates a normalized username per FR-VA-07:
/// 3–30 characters consisting only of `a-z`, `0-9`, `_`, and `.`.
pub fn validate_username(raw: &str) -> Result<String, &'static str> {
    let normalized = normalize_username(raw);
    let len = normalized.chars().count();
    if len == 0 {
        return Err("Enter a username.");
    }
    if !(3..=30).contains(&len) {
        return Err("Username must be 3 to 30 characters.");
    }
    if !normalized
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.')
    {
        return Err("Username may contain only letters (a-z), numbers (0-9), underscores (_), and dots (.).");
    }
    Ok(normalized)
}

/// Normalizes an email address per-character to align with .NET `ToLowerInvariant()`.
///
/// Unlike `str::to_lowercase`, per-character lowering avoids context-sensitive mappings
/// (such as final Greek sigma `Σ` -> `ς`), keeping `normalized_email` consistent across editions.
pub fn normalize_email(raw: &str) -> String {
    raw.trim().chars().flat_map(char::to_lowercase).collect()
}

/// Validates an email address per FR-VA-10: valid format, up to 254 characters.
/// Returns `(display_email, normalized_email)`.
pub fn validate_email(raw: &str) -> Result<(String, String), &'static str> {
    let display = raw.trim();
    if display.is_empty() {
        return Err("Enter an email address.");
    }
    if display.chars().count() > 254 {
        return Err("Email must be at most 254 characters.");
    }
    if display.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Enter a valid email address.");
    }

    let Some((local, domain)) = display.split_once('@') else {
        return Err("Enter a valid email address.");
    };
    if domain.contains('@') {
        return Err("Enter a valid email address.");
    }

    let local_len = local.chars().count();
    if local_len == 0 || local_len > 64 || local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return Err("Enter a valid email address.");
    }

    if domain.len() > 253 || !domain.contains('.') {
        return Err("Enter a valid email address.");
    }
    for label in domain.split('.') {
        if label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-') {
            return Err("Enter a valid email address.");
        }
        if !label.chars().all(|c| c.is_alphanumeric() || c == '-') {
            return Err("Enter a valid email address.");
        }
    }

    let normalized = normalize_email(display);
    Ok((display.to_owned(), normalized))
}

/// Validates a password per FR-VA-08:
/// 8–128 Unicode characters (may exceed 72 bytes), with at least one lowercase letter,
/// one uppercase letter, one digit, and one special character.
pub fn validate_password(password: &str) -> Result<(), &'static str> {
    let len = password.chars().count();
    if len == 0 {
        return Err("Enter a password.");
    }
    if !(8..=128).contains(&len) {
        return Err("Password must be 8 to 128 characters.");
    }

    // Mirror ASP.NET Core Identity's `PasswordValidator` (Unicode-aware `char.IsLower` / `IsUpper` /
    // `IsDigit`, and "non-alphanumeric" = `!char.IsLetterOrDigit`, which includes spaces) so a password
    // accepted by one edition is accepted by the other. Residual difference: Rust's alphanumeric also
    // covers combining marks (e.g. Thai vowel signs) that .NET would count as non-alphanumeric.
    let has_lower = password.chars().any(char::is_lowercase);
    let has_upper = password.chars().any(char::is_uppercase);
    let has_digit = password.chars().any(char::is_numeric);
    let has_special = password.chars().any(|c| !c.is_alphanumeric());

    if !(has_lower && has_upper && has_digit && has_special) {
        return Err("Password must include lowercase, uppercase, a number, and a special character.");
    }

    Ok(())
}

/// Validates that password confirmation matches the password.
pub fn validate_password_confirmation(password: &str, confirmation: &str) -> Result<(), &'static str> {
    if confirmation != password {
        return Err("Passwords do not match.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{normalize_email, validate_email, validate_password, validate_username};

    #[test]
    fn username_validation_normalizes_and_enforces_fr_va_07() {
        assert_eq!(validate_username("Alice_01.dev"), Ok("alice_01.dev".into()));
        assert_eq!(validate_username("  Bob.99  "), Ok("bob.99".into()));
        assert_eq!(validate_username(&"a".repeat(30)), Ok("a".repeat(30)));

        assert!(validate_username("").is_err());
        assert!(validate_username("ab").is_err());
        assert!(validate_username(&"a".repeat(31)).is_err());
        assert!(validate_username("alice-bob").is_err());
        assert!(validate_username("alice bob").is_err());
        assert!(validate_username("สมชาย").is_err());
    }

    #[test]
    fn email_validation_and_invariant_normalization_match_dotnet() {
        let (display, norm) = validate_email("  Alice.Test@Example.COM  ").unwrap();
        assert_eq!(display, "Alice.Test@Example.COM");
        assert_eq!(norm, "alice.test@example.com");

        // Per-character lowering avoids contextual final Greek sigma (`Σ` -> `ς`)
        assert_eq!(normalize_email("ΟΣ@EXAMPLE.COM"), "οσ@example.com");
        assert_eq!(normalize_email("สมชาย@Example.TH"), "สมชาย@example.th");

        assert!(validate_email("").is_err());
        assert!(validate_email("not-an-email").is_err());
        assert!(validate_email("a@b").is_err());
        assert!(validate_email("a..b@example.com").is_err());
        assert!(validate_email(".a@example.com").is_err());
        assert!(validate_email("a@-example.com").is_err());
        assert!(validate_email("a@b@example.com").is_err());
        let too_long = format!("{}@example.com", "a".repeat(250));
        assert!(validate_email(&too_long).is_err());
    }

    #[test]
    fn password_validation_enforces_fr_va_08_including_over_72_bytes() {
        assert!(validate_password("Abcd123!").is_ok());

        // 128 ASCII chars (over bcrypt's 72-byte limit)
        let long_ascii = format!("Ab1!{}", "x".repeat(124));
        assert_eq!(long_ascii.chars().count(), 128);
        assert!(validate_password(&long_ascii).is_ok());

        // Thai characters: 3 bytes each -> > 72 bytes while only 40 chars
        let thai_pw = "รหัสผ่านยาวมากทดสอบภาษาไทยเกิน72ไบต์Ab1!";
        assert!(thai_pw.len() > 72);
        assert!(thai_pw.chars().count() < 128);
        assert!(validate_password(thai_pw).is_ok());

        // Boundary and missing-class rejections
        assert!(validate_password("Ab1!567").is_err()); // 7 chars
        assert!(validate_password(&format!("Ab1!{}", "x".repeat(125))).is_err()); // 129 chars
        assert!(validate_password("abcdef1!").is_err()); // no upper
        assert!(validate_password("ABCDEF1!").is_err()); // no lower
        assert!(validate_password("Abcdefg!").is_err()); // no digit
        assert!(validate_password("Abcdefg1").is_err()); // no special

        // Unicode-aware classes, matching .NET Identity
        assert!(validate_password("Écolé2026!").is_ok()); // non-ASCII uppercase É
        assert!(validate_password("ÀÉÎÕÜ12#").is_err()); // no lowercase anywhere
        assert!(validate_password("Abcdef1 ").is_ok()); // a space is non-alphanumeric in .NET
        assert!(validate_password("Abcdefg๑!").is_ok()); // Thai digit ๑ is a Unicode digit
    }
}

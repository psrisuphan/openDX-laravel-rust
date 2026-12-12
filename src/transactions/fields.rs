use laravel::str::Uuid;

use crate::categories;

/// Maximum Unicode character length of a transaction or recurring rule title (FR-VA-02).
pub const MAX_TITLE_CHARS: usize = 100;
/// Maximum Unicode character length of a transaction or recurring rule note (FR-VA-03).
pub const MAX_NOTE_CHARS: usize = 1000;

/// Validates and trims a title shared by transactions and recurring rules (FR-VA-02).
pub fn validate_title(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    let len = trimmed.chars().count();
    if len == 0 {
        return Err("Enter a title.");
    }
    if trimmed.chars().any(char::is_control) {
        return Err("Title cannot contain control characters.");
    }
    if len > MAX_TITLE_CHARS {
        return Err("Enter a title up to 100 characters.");
    }
    Ok(trimmed.to_owned())
}

/// Validates and trims an optional note shared by transactions and recurring rules (FR-VA-03).
/// Multiline whitespace (`\n`, `\r`, `\t`) is allowed; NUL and other control chars are rejected.
pub fn validate_note(raw: Option<&str>) -> Result<Option<String>, &'static str> {
    let Some(trimmed) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    if trimmed
        .chars()
        .any(|ch| ch.is_control() && !matches!(ch, '\n' | '\r' | '\t'))
    {
        return Err("Note cannot contain control characters.");
    }
    if trimmed.chars().count() > MAX_NOTE_CHARS {
        return Err("Enter a note up to 1,000 characters.");
    }
    Ok(Some(trimmed.to_owned()))
}

/// Validates a category selection owned by `user_id` (BR-07, BR-08).
/// Hidden categories are rejected unless `current_category_id` matches the existing record's category.
pub async fn validate_category(
    user_id: Uuid,
    raw: &str,
    current_category_id: Option<Uuid>,
) -> laravel::Result<Result<Uuid, &'static str>> {
    let Ok(category_id) = Uuid::parse_str(raw.trim()) else {
        return Ok(Err("Choose a valid category."));
    };

    let Some(category) = categories::repository::find(user_id, category_id).await? else {
        return Ok(Err("Choose a valid category."));
    };

    let keeping_existing_hidden = current_category_id == Some(category_id);
    if category.is_hidden && !keeping_existing_hidden {
        return Ok(Err("Choose an active category."));
    }

    Ok(Ok(category_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_title_bounds_and_control_chars() {
        assert!(validate_title("").is_err());
        assert!(validate_title("   ").is_err());
        assert!(validate_title("Bad\0Title").is_err());
        assert!(validate_title("Line1\nLine2").is_err());
        assert_eq!(validate_title("  Lunch  "), Ok("Lunch".to_owned()));

        let exact = "ก".repeat(MAX_TITLE_CHARS);
        assert_eq!(validate_title(&exact), Ok(exact));
        let too_long = "ก".repeat(MAX_TITLE_CHARS + 1);
        assert!(validate_title(&too_long).is_err());
    }

    #[test]
    fn validates_note_bounds_and_multiline() {
        assert_eq!(validate_note(None), Ok(None));
        assert_eq!(validate_note(Some("   ")), Ok(None));
        assert_eq!(
            validate_note(Some("  Line 1\nLine 2\t!  ")),
            Ok(Some("Line 1\nLine 2\t!".to_owned()))
        );
        assert!(validate_note(Some("Bad\0Note")).is_err());

        let exact = "ข".repeat(MAX_NOTE_CHARS);
        assert_eq!(validate_note(Some(&exact)), Ok(Some(exact)));
        let too_long = "ข".repeat(MAX_NOTE_CHARS + 1);
        assert!(validate_note(Some(&too_long)).is_err());
    }
}

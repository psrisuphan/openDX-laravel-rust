use super::tags::MAX_TAG_CHARS;

/// Minimum trimmed search length (FR-RP-10, FR-VA-09).
pub const MIN_SEARCH_CHARS: usize = 3;
/// Maximum trimmed search length (FR-VA-09).
pub const MAX_SEARCH_CHARS: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchState {
    Empty,
    Active(String),
    Invalid(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TagFilterState {
    Empty,
    Active(String),
    Invalid(&'static str),
}

pub fn parse(raw: Option<&str>) -> SearchState {
    let trimmed = raw.map(str::trim).unwrap_or_default();
    let count = trimmed.chars().count();
    if count == 0 {
        return SearchState::Empty;
    }
    if count < MIN_SEARCH_CHARS {
        return SearchState::Invalid("Enter at least 3 characters to search.");
    }
    if count > MAX_SEARCH_CHARS {
        return SearchState::Invalid("Enter a search term up to 100 characters.");
    }
    SearchState::Active(trimmed.to_owned())
}

pub fn parse_tag_filter(raw: Option<&str>) -> TagFilterState {
    let trimmed = raw.map(str::trim).unwrap_or_default();
    let count = trimmed.chars().count();
    if count == 0 {
        return TagFilterState::Empty;
    }
    if trimmed.chars().any(char::is_control) {
        return TagFilterState::Invalid("Tag filter cannot contain control characters.");
    }
    if count > MAX_TAG_CHARS {
        return TagFilterState::Invalid("Tag filter must be up to 50 characters.");
    }
    TagFilterState::Active(trimmed.to_owned())
}

/// Builds a PostgreSQL `ILIKE ... ESCAPE '\'` substring pattern, escaping `\`, `%`, and `_`.
pub fn like_contains_pattern(term: &str) -> String {
    let mut pattern = String::with_capacity(term.len() + 2);
    pattern.push('%');
    for ch in term.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            pattern.push('\\');
        }
        pattern.push(ch);
    }
    pattern.push('%');
    pattern
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_fr_rp_10_and_fr_va_09_search_bounds() {
        assert_eq!(parse(None), SearchState::Empty);
        assert_eq!(parse(Some("")), SearchState::Empty);
        assert_eq!(parse(Some("   ")), SearchState::Empty);

        assert!(matches!(parse(Some("a")), SearchState::Invalid(_)));
        assert!(matches!(parse(Some("ab")), SearchState::Invalid(_)));
        assert!(matches!(parse(Some("  ab  ")), SearchState::Invalid(_)));
        assert!(matches!(parse(Some("กา")), SearchState::Invalid(_)));

        assert_eq!(parse(Some("  star  ")), SearchState::Active("star".to_owned()));
        assert_eq!(parse(Some("กาแ")), SearchState::Active("กาแ".to_owned()));

        let exact_max = "x".repeat(MAX_SEARCH_CHARS);
        assert_eq!(parse(Some(&exact_max)), SearchState::Active(exact_max));

        let over_max = "x".repeat(MAX_SEARCH_CHARS + 1);
        assert!(matches!(parse(Some(&over_max)), SearchState::Invalid(_)));
    }

    #[test]
    fn parses_tag_filter_bounds() {
        assert_eq!(parse_tag_filter(None), TagFilterState::Empty);
        assert_eq!(parse_tag_filter(Some("   ")), TagFilterState::Empty);
        assert_eq!(
            parse_tag_filter(Some("  Work  ")),
            TagFilterState::Active("Work".to_owned())
        );

        let exact = "ต".repeat(MAX_TAG_CHARS);
        assert_eq!(parse_tag_filter(Some(&exact)), TagFilterState::Active(exact));

        let too_long = "ต".repeat(MAX_TAG_CHARS + 1);
        assert!(matches!(parse_tag_filter(Some(&too_long)), TagFilterState::Invalid(_)));

        assert!(matches!(
            parse_tag_filter(Some("work\0bad")),
            TagFilterState::Invalid(_)
        ));
        assert!(matches!(
            parse_tag_filter(Some("work\nbad")),
            TagFilterState::Invalid(_)
        ));
    }

    #[test]
    fn escapes_like_wildcards_in_contains_pattern() {
        assert_eq!(like_contains_pattern("star"), "%star%");
        assert_eq!(like_contains_pattern("100%"), "%100\\%%");
        assert_eq!(like_contains_pattern("a_b"), "%a\\_b%");
        assert_eq!(like_contains_pattern(r"C:\tmp"), r"%C:\\tmp%");
    }
}

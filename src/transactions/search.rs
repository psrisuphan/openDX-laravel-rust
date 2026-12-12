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
}

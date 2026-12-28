//! The rules of personal access tokens (issue #124): what a person creates in
//! Settings so whoever helps them can read what Rahvo sees, through the API or
//! an MCP server, without screenshots.
//!
//! A token only reads: it opens the person's `GET` routes and nothing else. It
//! has a name, lasts [`DEFAULT_DAYS`] unless asked otherwise and never more than
//! [`MAX_DAYS`], and can be revoked. The API does the randomness, the hashing
//! and the clock around these rules.

/// What every token starts with, so the API tells one from a session's token
/// and a secret scanner can find one pasted where it shouldn't be.
pub const PREFIX: &str = "rahvo_pat_";
/// How long a token lasts when its creator doesn't say.
pub const DEFAULT_DAYS: u32 = 30;
/// The longest a token may last.
pub const MAX_DAYS: u32 = 90;
/// The most characters of a token's name.
pub const NAME_MAX_CHARS: usize = 60;

/// Why a new token is refused. Each has a stable code the app translates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    NameMissing,
    NameTooLong,
    /// Not between 1 and [`MAX_DAYS`].
    DaysInvalid,
}

impl Invalid {
    /// The error code the API answers, stable snake_case.
    pub fn code(self) -> &'static str {
        match self {
            Self::NameMissing => "token_name_missing",
            Self::NameTooLong => "token_name_too_long",
            Self::DaysInvalid => "token_days_invalid",
        }
    }

    /// A message for people, in English (the app shows its own, translated).
    pub fn message(self) -> String {
        match self {
            Self::NameMissing => "Give the token a name, to know later what it is for".to_owned(),
            Self::NameTooLong => format!("A token's name has at most {NAME_MAX_CHARS} characters"),
            Self::DaysInvalid => format!("A token lasts from 1 to {MAX_DAYS} days"),
        }
    }
}

/// The name as it is stored: trimmed, not empty, not too long.
pub fn normalize_name(name: &str) -> Result<String, Invalid> {
    let name = name.trim();
    if name.is_empty() {
        Err(Invalid::NameMissing)
    } else if name.chars().count() > NAME_MAX_CHARS {
        Err(Invalid::NameTooLong)
    } else {
        Ok(name.to_owned())
    }
}

/// How many days a new token lasts: [`DEFAULT_DAYS`] when not given, else
/// from 1 to [`MAX_DAYS`].
pub fn days(asked: Option<u32>) -> Result<u32, Invalid> {
    match asked {
        None => Ok(DEFAULT_DAYS),
        Some(days @ 1..=MAX_DAYS) => Ok(days),
        Some(_) => Err(Invalid::DaysInvalid),
    }
}

/// Whether a request with this HTTP method only reads, so a token may make it:
/// `GET` and `HEAD`, in capitals as HTTP has them. Anything else writes, or
/// might (`OPTIONS` never reaches a route: CORS answers it).
pub fn only_reads(method: &str) -> bool {
    matches!(method, "GET" | "HEAD")
}

/// Whether a bearer token is a personal access token, not a session's.
pub fn is_access_token(token: &str) -> bool {
    token.starts_with(PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_trimmed_required_and_short() {
        assert_eq!(normalize_name("  Support ").unwrap(), "Support");
        assert_eq!(normalize_name(" \t "), Err(Invalid::NameMissing));
        let longest = "é".repeat(NAME_MAX_CHARS);
        assert_eq!(normalize_name(&longest).unwrap(), longest);
        assert_eq!(
            normalize_name(&"x".repeat(NAME_MAX_CHARS + 1)),
            Err(Invalid::NameTooLong)
        );
    }

    #[test]
    fn a_token_lasts_30_days_unless_asked_and_never_more_than_90() {
        assert_eq!(days(None), Ok(30));
        assert_eq!(days(Some(1)), Ok(1));
        assert_eq!(days(Some(90)), Ok(90));
        assert_eq!(days(Some(0)), Err(Invalid::DaysInvalid));
        assert_eq!(days(Some(91)), Err(Invalid::DaysInvalid));
        assert_eq!(days(Some(u32::MAX)), Err(Invalid::DaysInvalid));
    }

    #[test]
    fn only_get_and_head_read() {
        assert!(only_reads("GET"));
        assert!(only_reads("HEAD"));
        for method in [
            "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "get", "CONNECT",
        ] {
            assert!(!only_reads(method), "{method}");
        }
    }

    #[test]
    fn access_tokens_are_told_from_session_tokens_by_their_prefix() {
        assert!(is_access_token("rahvo_pat_abc"));
        assert!(!is_access_token("abc"));
        assert!(!is_access_token("Rahvo_pat_abc"));
    }

    #[test]
    fn every_refusal_has_a_code_and_a_message() {
        for invalid in [
            Invalid::NameMissing,
            Invalid::NameTooLong,
            Invalid::DaysInvalid,
        ] {
            assert!(invalid.code().starts_with("token_"));
            assert!(!invalid.message().is_empty());
        }
    }
}

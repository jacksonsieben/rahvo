//! Who wrote an interpretation, and which one wins (spec 01, "Interpretation layer").

use serde::{Deserialize, Serialize};

/// The `source` every interpretation row carries.
///
/// Ordered by precedence: a later variant outranks an earlier one, so
/// `Suggestion < Rule < User`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnnotationSource {
    /// Proposed by a matcher, waiting for the user.
    Suggestion,
    /// Applied by a user rule; removed with its rule.
    Rule,
    /// Set or confirmed by the user. Never overwritten by a rule.
    User,
}

impl AnnotationSource {
    /// Whether a recompute (after a rule changes or new data arrives) deletes and
    /// regenerates rows of this source. It never touches what the user set.
    pub fn is_recomputable(self) -> bool {
        !matches!(self, Self::User)
    }

    /// Whether an annotation from `self` may replace an existing one from `existing`.
    pub fn may_replace(self, existing: Self) -> bool {
        self >= existing
    }
}

#[cfg(test)]
mod tests {
    use super::AnnotationSource::{self, *};

    #[test]
    fn user_outranks_rule_outranks_suggestion() {
        assert!(User > Rule);
        assert!(Rule > Suggestion);
    }

    #[test]
    fn recompute_never_touches_user_rows() {
        assert!(!User.is_recomputable());
        assert!(Rule.is_recomputable());
        assert!(Suggestion.is_recomputable());
    }

    #[test]
    fn a_rule_never_overwrites_the_user() {
        assert!(!Rule.may_replace(User));
        assert!(!Suggestion.may_replace(User));
        assert!(!Suggestion.may_replace(Rule));
        assert!(User.may_replace(Rule));
        assert!(Rule.may_replace(Rule));
    }

    #[test]
    fn serialises_as_the_database_value() {
        let json = serde_json::to_string(&[Suggestion, Rule, User]).unwrap();
        assert_eq!(json, r#"["suggestion","rule","user"]"#);
        let back: Vec<AnnotationSource> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, [Suggestion, Rule, User]);
    }
}

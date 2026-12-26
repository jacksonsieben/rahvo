//! The rules of signing in with a provider (Google, GitHub, OpenID Connect):
//! which of its emails count, and which account they may open. A provider never
//! creates an account: it only opens one that exists.

use crate::auth::normalize_email;

/// Why a provider's account opens none here. Each has a stable code the app
/// translates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The provider gives no email that it has confirmed.
    EmailUnconfirmed,
    /// No account has any of the confirmed emails.
    NoAccount,
    /// The account with this email was made by signing up and hasn't confirmed
    /// it yet: nobody knows that the email is theirs.
    AccountUnconfirmed,
    /// The account is already linked to another account of this provider.
    OtherLinked,
}

impl Refusal {
    /// The error code the app reads, stable snake_case.
    pub fn code(self) -> &'static str {
        match self {
            Self::EmailUnconfirmed => "oauth_email_unconfirmed",
            Self::NoAccount => "oauth_no_account",
            Self::AccountUnconfirmed => "oauth_account_unconfirmed",
            Self::OtherLinked => "oauth_other_linked",
        }
    }
}

/// An email as a provider gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderEmail {
    pub email: String,
    /// The provider confirmed that it belongs to the person.
    pub verified: bool,
    pub primary: bool,
}

/// The emails that may find an account, as `users.email` keeps them: only the
/// confirmed ones, the primary one first.
pub fn confirmed_emails(emails: &[ProviderEmail]) -> Vec<String> {
    let (primary, others): (Vec<_>, Vec<_>) = emails
        .iter()
        .filter(|email| email.verified)
        .partition(|email| email.primary);
    let mut found: Vec<String> = Vec::new();
    for email in primary.into_iter().chain(others) {
        if let Ok(email) = normalize_email(&email.email)
            && !found.contains(&email)
        {
            found.push(email);
        }
    }
    found
}

/// The account that has a provider's confirmed email.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Account<Id> {
    pub id: Id,
    /// Whoever runs the server gave the account its email.
    pub email_trusted: bool,
    /// The account typed the code sent to its email.
    pub email_confirmed: bool,
    /// It already has an account of this provider, another one.
    pub linked: bool,
}

/// Whether the account found by email may be linked to the provider's account.
pub fn link<Id>(account: Option<Account<Id>>) -> Result<Id, Refusal> {
    let account = account.ok_or(Refusal::NoAccount)?;
    if !account.email_trusted && !account.email_confirmed {
        Err(Refusal::AccountUnconfirmed)
    } else if account.linked {
        Err(Refusal::OtherLinked)
    } else {
        Ok(account.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn email(email: &str, verified: bool, primary: bool) -> ProviderEmail {
        ProviderEmail {
            email: email.to_owned(),
            verified,
            primary,
        }
    }

    #[test]
    fn only_confirmed_emails_count_and_the_primary_comes_first() {
        let emails = [
            email("old@example.com", true, false),
            email("typed@example.com", false, false),
            email(" Ana@Example.com", true, true),
            email("ana@example.com", true, false),
            email("not an email", true, false),
        ];
        assert_eq!(
            confirmed_emails(&emails),
            ["ana@example.com", "old@example.com"]
        );
        assert!(confirmed_emails(&[email("ana@example.com", false, true)]).is_empty());
        assert!(confirmed_emails(&[]).is_empty());
    }

    #[test]
    fn an_account_is_linked_only_when_it_exists_is_trusted_and_is_free() {
        let account = Account {
            id: 7,
            email_trusted: true,
            email_confirmed: false,
            linked: false,
        };
        assert_eq!(link(Some(account)), Ok(7));
        assert_eq!(link::<i32>(None), Err(Refusal::NoAccount));
        assert_eq!(
            link(Some(Account {
                email_trusted: false,
                ..account
            })),
            Err(Refusal::AccountUnconfirmed)
        );
        // Signed up, then confirmed with the code.
        assert_eq!(
            link(Some(Account {
                email_trusted: false,
                email_confirmed: true,
                ..account
            })),
            Ok(7)
        );
        assert_eq!(
            link(Some(Account {
                linked: true,
                ..account
            })),
            Err(Refusal::OtherLinked)
        );
    }

    #[test]
    fn every_refusal_has_its_own_code() {
        let codes = [
            Refusal::EmailUnconfirmed,
            Refusal::NoAccount,
            Refusal::AccountUnconfirmed,
            Refusal::OtherLinked,
        ]
        .map(Refusal::code);
        for (i, code) in codes.iter().enumerate() {
            assert!(code.starts_with("oauth_"), "{code}");
            assert!(!codes[..i].contains(code), "{code}");
        }
    }
}

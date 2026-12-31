//! Connecting a bank (spec 02, "Connecting a bank" and "Account identity across
//! sessions"): how long to ask for, which accounts a consent gives, what they
//! are called and how they are found again in a later session.

use chrono::{DateTime, Duration, Utc};

use crate::record::AccountKind;

/// The longest consent PSD2 gives, and the longest Rahvo asks for.
pub const MAX_CONSENT_DAYS: i64 = 180;
/// How long the user may take at the bank before the way back is refused.
pub const AUTHORIZATION_MINUTES: i64 = 15;
/// From how many days before its end a consent is `expiring`.
pub const WARNING_DAYS: i64 = 14;
/// How long "remind me tomorrow" hides the warning.
pub const SNOOZE_HOURS: i64 = 24;

/// Until when to ask for a consent at a bank that allows `maximum_seconds`:
/// always the most it allows, never more than 180 days.
pub fn consent_until(now: DateTime<Utc>, maximum_seconds: i64) -> DateTime<Utc> {
    let most = Duration::days(MAX_CONSENT_DAYS);
    let allowed = Duration::seconds(maximum_seconds.max(0)).min(most);
    // A bank that says nothing useful gets the longest, and may shorten it.
    let allowed = if allowed.is_zero() { most } else { allowed };
    now + allowed
}

/// The state of a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Active,
    /// The consent ends within [`WARNING_DAYS`].
    Expiring,
    Expired,
    /// The bank or Enable Banking ended it before its time.
    Revoked,
    /// Syncs keep failing for another reason.
    Error,
    /// Edenred asks for the code it e-mails again (spec 10).
    ReauthRequired,
}

impl Status {
    pub const ALL: [Self; 6] = [
        Self::Active,
        Self::Expiring,
        Self::Expired,
        Self::Revoked,
        Self::Error,
        Self::ReauthRequired,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Expiring => "expiring",
            Self::Expired => "expired",
            Self::Revoked => "revoked",
            Self::Error => "error",
            Self::ReauthRequired => "reauth_required",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str() == value)
    }

    /// The state at `now` of a connection stored as `self`: time moves an
    /// active consent to expiring and then expired; what the bank said stays.
    /// An access without a known end (a Trading 212 key) never gets there.
    pub fn at(self, expires_at: Option<DateTime<Utc>>, now: DateTime<Utc>) -> Self {
        match (self, expires_at) {
            (Self::Revoked | Self::ReauthRequired, _) => self,
            (_, Some(end)) if end <= now => Self::Expired,
            (Self::Error, _) => Self::Error,
            (_, Some(end)) if end - now <= Duration::days(WARNING_DAYS) => Self::Expiring,
            _ => Self::Active,
        }
    }

    /// Whether the access is over: nothing syncs until it is renewed.
    pub fn is_over(self) -> bool {
        matches!(self, Self::Expired | Self::Revoked | Self::ReauthRequired)
    }

    /// Whether to ask for a renewal at `now`: from `expiring` on, unless the
    /// user put it off, which lasts a day and never for good.
    pub fn warns(self, snoozed_until: Option<DateTime<Utc>>, now: DateTime<Utc>) -> bool {
        (self == Self::Expiring || self.is_over()) && snoozed_until.is_none_or(|until| until <= now)
    }
}

/// How the bank identifies an account, as far as Rahvo uses it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BankAccount<'a> {
    /// Enable Banking's `identification_hash`: the same in every session.
    pub identification_hash: Option<&'a str>,
    pub iban: Option<&'a str>,
    /// Another identifier, for an account without an IBAN.
    pub other_id: Option<&'a str>,
    /// What the bank or the user calls it.
    pub details: Option<&'a str>,
    /// The bank's name for the product ("Current account").
    pub product: Option<&'a str>,
    /// ISO 20022 cash account type: `SVGS` is a savings account.
    pub cash_account_type: Option<&'a str>,
}

/// What finds a bank account again in a later session (the session's account
/// id changes). The hash Enable Banking gives, or else what [`fallback_identity`]
/// returns, hashed by the caller. One Rahvo account per currency, so a currency
/// split off a multi-currency account gets its own.
pub enum Identity {
    /// Use as it is.
    Given(String),
    /// Hash this (SHA-256) and use the hash.
    ToHash(String),
}

pub fn identity(
    institution: &str,
    account: &BankAccount<'_>,
    currency: &str,
    split: bool,
) -> Identity {
    let suffix = |id: String| {
        if split {
            format!("{id}/{currency}")
        } else {
            id
        }
    };
    match account
        .identification_hash
        .map(str::trim)
        .filter(|hash| !hash.is_empty())
    {
        Some(hash) => Identity::Given(suffix(hash.to_owned())),
        None => Identity::ToHash(fallback_identity(institution, account, currency)),
    }
}

/// `(institution, IBAN or other identifier, currency)`, normalised, for when
/// the bank gives no `identification_hash`.
pub fn fallback_identity(institution: &str, account: &BankAccount<'_>, currency: &str) -> String {
    let id = account
        .iban
        .or(account.other_id)
        .map(|id| {
            id.chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>()
        })
        .unwrap_or_default()
        .to_uppercase();
    format!(
        "{}\0{id}\0{}",
        institution.trim().to_lowercase(),
        currency.to_uppercase()
    )
}

/// Whether `code` is a currency an account can hold: three capital letters,
/// and not `XXX` ("no currency"), which some banks give a multi-currency
/// account.
pub fn is_currency(code: &str) -> bool {
    code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase()) && code != "XXX"
}

/// The currencies of a bank account, one Rahvo account each: its own, or,
/// when it has none of its own, those of its balances.
pub fn currencies<'a>(own: &'a str, balances: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    if is_currency(own) {
        return vec![own.to_owned()];
    }
    let mut found: Vec<String> = Vec::new();
    for currency in balances {
        if is_currency(currency) && !found.iter().any(|known| known == currency) {
            found.push(currency.to_owned());
        }
    }
    found
}

/// Checking, or savings or a credit card when the bank says so. The user can change it.
pub fn kind(account: &BankAccount<'_>) -> AccountKind {
    match account.cash_account_type {
        Some("SVGS") => AccountKind::Savings,
        Some("CARD") => AccountKind::CreditCard,
        _ => AccountKind::Checking,
    }
}

/// The last four digits of a card's number, masked or not: all that Rahvo keeps
/// of it.
pub fn card_end(number: &str) -> Option<String> {
    let kept: Vec<char> = number.chars().filter(|c| !" -".contains(*c)).collect();
    let end = kept.last_chunk::<4>()?;
    end.iter()
        .all(char::is_ascii_digit)
        .then(|| end.iter().collect())
}

/// Below this, a card limit from a bank that divides it by 100 is still divided:
/// as it is, it would be too low for a credit card.
const DIVIDED_LIMIT_BELOW_MINOR: i64 = 50_000;

/// A card's limit from the one the bank gives, in minor units. ActivoBank sends
/// a hundredth of it: "20.00" for a limit of 2,000.00 (issue #107). Should it
/// start to send the limit itself, that is taken as it is.
pub fn card_limit(institution: &str, given_minor: i64) -> i64 {
    let name: String = institution
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    if name.contains("activobank") && given_minor < DIVIDED_LIMIT_BELOW_MINOR {
        given_minor * 100
    } else {
        given_minor
    }
}

/// What to call a new account: the bank's or user's name for it, else the
/// product, else the bank and the end of the IBAN. Split currencies say which.
pub fn account_name(
    institution: &str,
    account: &BankAccount<'_>,
    currency: &str,
    split: bool,
) -> String {
    let given = [account.details, account.product]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|name| !name.is_empty());
    let name = match given {
        Some(name) => name.to_owned(),
        None => {
            let end: String = account
                .iban
                .or(account.other_id)
                .map(|id| {
                    id.chars()
                        .filter(|c| c.is_alphanumeric())
                        .collect::<String>()
                })
                .map(|id| {
                    id.chars()
                        .rev()
                        .take(4)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect()
                })
                .unwrap_or_default();
            if end.is_empty() {
                institution.trim().to_owned()
            } else {
                format!("{} ··{end}", institution.trim())
            }
        }
    };
    let name = if split {
        format!("{name} {currency}")
    } else {
        name
    };
    name.chars().take(crate::record::TEXT_MAX_CHARS).collect()
}

/// A country as Enable Banking takes it: two capital letters.
pub fn country(code: &str) -> Option<String> {
    let code = code.trim().to_uppercase();
    (code.len() == 2 && code.bytes().all(|b| b.is_ascii_uppercase())).then_some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    #[test]
    fn a_limit_the_bank_divides_by_100_is_put_right() {
        for name in ["ActivoBank", "Activo Bank", "ACTIVOBANK"] {
            assert_eq!(card_limit(name, 2_000), 200_000, "{name}");
        }
        // Sent right one day, it stays.
        assert_eq!(card_limit("ActivoBank", 200_000), 200_000);
        assert_eq!(card_limit("ActivoBank", 0), 0);
        // The other banks send it as the API says.
        assert_eq!(card_limit("Example Bank", 2_000), 2_000);
    }

    #[test]
    fn a_consent_is_the_longest_the_bank_allows_up_to_180_days() {
        let now = at("2026-12-18T10:00:00Z");
        let day = 86_400;
        assert_eq!(consent_until(now, 90 * day), at("2027-03-18T10:00:00Z"));
        assert_eq!(consent_until(now, 180 * day), at("2027-06-16T10:00:00Z"));
        assert_eq!(consent_until(now, 730 * day), at("2027-06-16T10:00:00Z"));
        assert_eq!(consent_until(now, 0), at("2027-06-16T10:00:00Z"));
        assert_eq!(consent_until(now, -5), at("2027-06-16T10:00:00Z"));
    }

    #[test]
    fn time_moves_a_consent_to_expiring_then_expired() {
        let ends = Some(at("2027-01-31T00:00:00Z"));
        let status = |now: &str| Status::Active.at(ends, at(now));
        assert_eq!(status("2027-01-01T00:00:00Z"), Status::Active);
        assert_eq!(status("2027-01-17T00:00:00Z"), Status::Expiring);
        assert_eq!(status("2027-01-30T23:59:59Z"), Status::Expiring);
        assert_eq!(status("2027-01-31T00:00:00Z"), Status::Expired);
        let now = at("2027-01-01T00:00:00Z");
        assert_eq!(Status::Revoked.at(ends, now), Status::Revoked);
        assert_eq!(Status::Error.at(ends, now), Status::Error);
        assert_eq!(Status::ReauthRequired.at(None, now), Status::ReauthRequired);
        assert_eq!(
            Status::Error.at(ends, at("2027-02-01T00:00:00Z")),
            Status::Expired
        );
        for stored in [Status::Active, Status::Revoked, Status::Error] {
            assert_eq!(stored.at(None, now), stored, "without a known end");
        }
        for status in Status::ALL {
            assert_eq!(Status::parse(status.as_str()), Some(status));
        }
    }

    #[test]
    fn a_renewal_is_asked_for_from_expiring_on_unless_put_off_for_a_day() {
        let now = at("2027-01-20T10:00:00Z");
        for (status, warns) in [
            (Status::Active, false),
            (Status::Error, false),
            (Status::Expiring, true),
            (Status::Expired, true),
            (Status::Revoked, true),
            (Status::ReauthRequired, true),
        ] {
            assert_eq!(status.warns(None, now), warns, "{status:?}");
            let later = now + Duration::hours(SNOOZE_HOURS);
            assert!(!status.warns(Some(later), now), "{status:?} put off");
            assert_eq!(status.warns(Some(later), later), warns, "{status:?} after");
        }
    }

    #[test]
    fn an_account_is_found_again_by_its_hash_or_by_what_identifies_it() {
        let account = BankAccount {
            identification_hash: Some("aGFzaA=="),
            iban: Some("PT50 0000 0000 0000 0000 0000 1"),
            ..BankAccount::default()
        };
        assert!(
            matches!(identity("BPI", &account, "EUR", false), Identity::Given(id) if id == "aGFzaA==")
        );
        assert!(
            matches!(identity("BPI", &account, "USD", true), Identity::Given(id) if id == "aGFzaA==/USD")
        );

        let without = BankAccount {
            identification_hash: Some(" "),
            ..account
        };
        let Identity::ToHash(text) = identity("BPI ", &without, "eur", false) else {
            panic!("no hash: hashed from the rest");
        };
        assert_eq!(text, "bpi\0PT50000000000000000000001\0EUR");
        assert_ne!(
            fallback_identity("BPI", &without, "EUR"),
            fallback_identity("BPI", &without, "USD"),
            "one account per currency"
        );
    }

    #[test]
    fn one_account_per_currency() {
        assert_eq!(currencies("EUR", ["USD"]), ["EUR"]);
        assert_eq!(
            currencies("XXX", ["EUR", "USD", "EUR", "xx"]),
            ["EUR", "USD"]
        );
        assert_eq!(currencies("", []), Vec::<String>::new());
        assert!(is_currency("GBP"));
        for wrong in ["XXX", "eur", "EU", "EURO", ""] {
            assert!(!is_currency(wrong), "{wrong}");
        }
    }

    #[test]
    fn savings_or_a_card_when_the_bank_says_so() {
        for (said, expected) in [
            (Some("SVGS"), AccountKind::Savings),
            (Some("CARD"), AccountKind::CreditCard),
            (Some("CACC"), AccountKind::Checking),
            (Some("LOAN"), AccountKind::Checking),
            (None, AccountKind::Checking),
        ] {
            let account = BankAccount {
                cash_account_type: said,
                ..BankAccount::default()
            };
            assert_eq!(kind(&account), expected, "{said:?}");
        }
    }

    #[test]
    fn only_the_end_of_a_card_number_is_kept() {
        for masked in ["522185******4021", "5221 8500 0000 4021", "XXXX-4021"] {
            assert_eq!(card_end(masked).as_deref(), Some("4021"), "{masked}");
        }
        for unknown in ["", "****", "21", "4021********"] {
            assert_eq!(card_end(unknown), None, "{unknown}");
        }
    }

    #[test]
    fn an_account_is_named_after_what_the_bank_calls_it() {
        let mut account = BankAccount {
            details: Some(" Daily "),
            product: Some("Current account"),
            iban: Some("PT50 0002 0123 1234 5678 9015 4"),
            ..BankAccount::default()
        };
        assert_eq!(account_name("BPI", &account, "EUR", false), "Daily");
        account.details = Some("");
        assert_eq!(
            account_name("BPI", &account, "EUR", false),
            "Current account"
        );
        account.product = None;
        assert_eq!(account_name("BPI", &account, "EUR", false), "BPI ··0154");
        assert_eq!(
            account_name("Wise", &account, "USD", true),
            "Wise ··0154 USD"
        );
        account.iban = None;
        assert_eq!(account_name("Wise", &account, "EUR", false), "Wise");
    }

    #[test]
    fn a_country_is_two_letters() {
        assert_eq!(country(" pt").as_deref(), Some("PT"));
        for wrong in ["", "P", "PRT", "P1"] {
            assert_eq!(country(wrong), None, "{wrong}");
        }
    }
}

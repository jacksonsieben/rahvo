//! Edenred meal cards ([spec 10](../../../docs/spec/10-edenred.md)): what the
//! setup shows and keeps of an e-mail and a card, what a movement is, the chain
//! its balances make, when a connection syncs, and what a failure leads to. The
//! API makes the calls to Edenred and does the hashing around these.

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike, Utc};

use crate::{bank::Status, flow::Flow, sync::failing_too_long};

/// How long a setup session lasts from step 1, in minutes.
pub const SETUP_MINUTES: i64 = 10;

/// Edenred's `productType` of a meal card, the only kind Rahvo supports.
pub const MEAL_PRODUCT: &str = "RESTAURANT";

/// What a masked part keeps hidden.
const HIDDEN: &str = "•••";

/// The e-mail as step 1 shows where the code went: the first character of
/// the name and of the domain, then the last part of the domain
/// (`alex.doe@example.pt` → `a•••@e•••.pt`). Something that isn't an e-mail
/// is hidden whole.
pub fn mask_email(email: &str) -> String {
    let email = email.trim();
    let Some((name, domain)) = email.rsplit_once('@') else {
        return HIDDEN.to_owned();
    };
    let first = |part: &str| part.chars().next().map(String::from).unwrap_or_default();
    match domain.rsplit_once('.') {
        Some((host, end)) if !name.is_empty() && !host.is_empty() && !end.is_empty() => {
            format!("{}{HIDDEN}@{}{HIDDEN}.{end}", first(name), first(host))
        }
        _ => HIDDEN.to_owned(),
    }
}

/// The last four digits of a card number, which may come masked
/// (`5xxx xxxx xxxx 4821` → `4821`). Fewer than four digits: none.
pub fn number_end(number: &str) -> Option<String> {
    let digits: Vec<char> = number.chars().filter(char::is_ascii_digit).collect();
    let end = digits.len().checked_sub(4)?;
    Some(digits[end..].iter().collect())
}

/// The name a meal card's account gets: `Refeição •••• 4821`, or `Refeição`
/// when the number doesn't say.
pub fn account_name(number: &str) -> String {
    match number_end(number) {
        Some(end) => format!("Refeição •••• {end}"),
        None => "Refeição".to_owned(),
    }
}

/// Whether a card of this `productType` gets an account.
pub fn is_meal_card(product_type: &str) -> bool {
    product_type.trim().eq_ignore_ascii_case(MEAL_PRODUCT)
}

/// What is hashed into the id Rahvo finds a card by again, so that the card
/// id itself, which opens its movements, is kept only sealed.
pub fn card_identity(card_id: &str) -> String {
    format!("edenred card\0{}", card_id.trim())
}

/* ----------------------------------------------------------- movements */

/// What a movement is, from Edenred's `transactionType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovementKind {
    Purchase,
    /// The employer loads the card.
    TopUp,
    /// One Rahvo has no name for yet.
    Other(i64),
}

impl MovementKind {
    pub fn of(transaction_type: i64) -> Self {
        match transaction_type {
            4010 => Self::Purchase,
            4040 => Self::TopUp,
            other => Self::Other(other),
        }
    }

    /// What the built-in rule says it is. A top-up is income, and as a rule said
    /// so it is never matched as a transfer: no account of the person's sends
    /// money to a meal card. A purchase is an expense, also when it comes back.
    pub fn flow(self) -> Option<Flow> {
        match self {
            Self::Purchase => Some(Flow::Expense),
            Self::TopUp => Some(Flow::Income),
            Self::Other(_) => None,
        }
    }
}

/// A movement's `transactionDate` (`2026-12-09T12:48:31.207+0000`), to the
/// millisecond.
pub fn instant(text: &str) -> Option<DateTime<Utc>> {
    let text = text.trim();
    let at = DateTime::parse_from_rfc3339(text)
        .or_else(|_| DateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f%z"))
        .ok()?;
    DateTime::from_timestamp_millis(at.timestamp_millis())
}

/// The same moment always written the same way: `2026-12-09T12:48:31.207Z`.
/// As text, a later one comes after.
pub fn instant_text(at: DateTime<Utc>) -> String {
    at.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

/// What is hashed into a movement's id: Edenred gives it none. Never change it,
/// or every movement is imported again.
pub fn movement_identity(
    card_id: &str,
    at: DateTime<Utc>,
    amount_minor: i64,
    balance_minor: i64,
) -> String {
    format!(
        "edenred movement\0{}\0{}\0{amount_minor}\0{balance_minor}",
        card_id.trim(),
        instant_text(at)
    )
}

/// Who a purchase was paid to: what follows `Compra:`, without the postcode and
/// the town at its end. `None` for anything else.
pub fn merchant(transaction_name: &str) -> Option<String> {
    const PREFIX: &str = "Compra:";
    let text = transaction_name.trim();
    let prefix = text.get(..PREFIX.len())?;
    if !prefix.eq_ignore_ascii_case(PREFIX) {
        return None;
    }
    let words: Vec<&str> = text[PREFIX.len()..].split_whitespace().collect();
    let end = words
        .iter()
        .rposition(|word| is_postcode(word))
        .filter(|at| *at > 0)
        .unwrap_or(words.len());
    let name = words[..end].join(" ");
    (!name.is_empty()).then_some(name)
}

/// `9999-999`, as in Portugal.
fn is_postcode(word: &str) -> bool {
    word.len() == 8
        && word.bytes().enumerate().all(|(at, byte)| {
            if at == 4 {
                byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        })
}

/* --------------------------------------------------- the balance chain */

/// What of a movement makes the chain: each balance is the one before plus the
/// amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link {
    /// The day it is booked on.
    pub on: NaiveDate,
    pub amount_minor: i64,
    /// What was on the card after it.
    pub balance_minor: i64,
}

impl Link {
    /// What was on the card before it.
    pub fn before_minor(&self) -> i64 {
        self.balance_minor - self.amount_minor
    }
}

/// Where the chain is broken: something moved between the two days, both
/// included, that Edenred didn't give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Missing {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// What it adds up to, with its sign.
    pub minor: i64,
}

/// What is missing between two movements that should follow one another.
pub fn missing_between(earlier: &Link, later: &Link) -> Option<Missing> {
    let minor = later.before_minor() - earlier.balance_minor;
    (minor != 0).then(|| Missing {
        from: earlier.on.min(later.on),
        to: later.on,
        minor,
    })
}

/// Every broken link of one answer, whose movements come oldest first. The ones
/// between the same two days are one.
pub fn missing_in(movements: &[Link]) -> Vec<Missing> {
    let mut found: Vec<Missing> = Vec::new();
    for pair in movements.windows(2) {
        let Some(missing) = missing_between(&pair[0], &pair[1]) else {
            continue;
        };
        match found.last_mut() {
            Some(last) if (last.from, last.to) == (missing.from, missing.to) => {
                last.minor += missing.minor;
            }
            _ => found.push(missing),
        }
    }
    found
}

/* ------------------------------------------------------------- schedule */

/// Edenred is in maintenance every night between these hours in Lisbon: no
/// scheduled sync starts then.
pub const MAINTENANCE_FROM_HOUR: u32 = 1;
pub const MAINTENANCE_TO_HOUR: u32 = 7;
/// Minutes between two of the four scheduled syncs of the hours that are left.
const SLOT_MINUTES: i64 = 18 * 60 / crate::sync::SCHEDULED_A_DAY;

/// The time in Lisbon: an hour ahead of UTC in summer, from the last Sunday of
/// March to the last one of October, both at 01:00 UTC.
fn lisbon(at: DateTime<Utc>) -> NaiveDateTime {
    at.naive_utc() + Duration::hours(i64::from(is_summer(at.naive_utc())))
}

fn is_summer(utc: NaiveDateTime) -> bool {
    let changes = |month| {
        let last = NaiveDate::from_ymd_opt(utc.year(), month, 31).expect("a month of 31 days");
        let sunday = last - Duration::days(last.weekday().num_days_from_sunday().into());
        sunday.and_time(NaiveTime::MIN) + Duration::hours(1)
    };
    changes(3) <= utc && utc < changes(10)
}

/// The other way round, for a time outside the maintenance: the clocks change
/// inside it.
fn from_lisbon(local: NaiveDateTime) -> DateTime<Utc> {
    let summer = local - Duration::hours(1);
    let utc = if is_summer(summer) { summer } else { local };
    utc.and_utc()
}

/// The day a movement is booked on: the one on the receipt.
pub fn booked_on(at: DateTime<Utc>) -> NaiveDate {
    lisbon(at).date()
}

/// Whether Edenred is expected to be in its nightly maintenance.
pub fn is_nightly_maintenance(now: DateTime<Utc>) -> bool {
    (MAINTENANCE_FROM_HOUR..MAINTENANCE_TO_HOUR).contains(&lisbon(now).hour())
}

/// The four slots of the day that begins at 07:00 on `day` and ends at 00:59.
/// `offset_minutes` is the connection's ([`crate::sync::slot_start`]), brought
/// down to the shorter slots.
fn slots(day: NaiveDate, offset_minutes: i64) -> impl Iterator<Item = DateTime<Utc>> {
    let offset = offset_minutes.rem_euclid(crate::sync::SLOT_MINUTES) * SLOT_MINUTES
        / crate::sync::SLOT_MINUTES;
    let opens = day.and_time(NaiveTime::MIN) + Duration::hours(MAINTENANCE_TO_HOUR.into());
    (0..crate::sync::SCHEDULED_A_DAY)
        .map(move |slot| from_lisbon(opens + Duration::minutes(slot * SLOT_MINUTES + offset)))
}

/// The slots around `now`: yesterday's, today's and tomorrow's.
fn slots_around(now: DateTime<Utc>, offset_minutes: i64) -> impl Iterator<Item = DateTime<Utc>> {
    let today = (lisbon(now) - Duration::hours(MAINTENANCE_TO_HOUR.into())).date();
    (-1..=1).flat_map(move |days| slots(today + Duration::days(days), offset_minutes))
}

/// Whether a connection is due for its scheduled sync: none ran since its last
/// slot began, and Edenred isn't in its nightly maintenance.
pub fn due(last_scheduled: Option<DateTime<Utc>>, now: DateTime<Utc>, offset_minutes: i64) -> bool {
    let slot = slots_around(now, offset_minutes)
        .filter(|slot| *slot <= now)
        .last();
    !is_nightly_maintenance(now)
        && last_scheduled.is_none_or(|last| slot.is_some_and(|slot| last < slot))
}

/// When the next scheduled slot after `now` begins.
pub fn next_slot(now: DateTime<Utc>, offset_minutes: i64) -> Option<DateTime<Utc>> {
    slots_around(now, offset_minutes).find(|slot| *slot > now)
}

/* ------------------------------------------------------------- failures */

/// An answer Rahvo doesn't understand this many times in a row is an error.
pub const CHANGED_RUNS: u32 = 3;

/// Why a sync stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// Not reached, too slow or a 5xx, after the tries again.
    Network,
    /// The same, during the nightly maintenance: expected.
    Nightly,
    /// Edenred sends everybody to its maintenance page.
    Maintenance,
    /// Too many calls.
    RateLimited,
    /// An answer Rahvo doesn't understand.
    Changed,
    /// Edenred asks for a code again, or refuses the token or the PIN.
    SignInAgain,
    /// What signs in was encrypted with a key this server lost.
    KeyLost,
}

impl Trouble {
    /// Stable, for the app to say in the person's language.
    pub fn code(self) -> &'static str {
        match self {
            Self::Network => "network",
            Self::Nightly | Self::Maintenance => "maintenance",
            Self::RateLimited => "rate_limited",
            Self::Changed => "edenred_changed",
            Self::SignInAgain => "reauth_required",
            Self::KeyLost => "key_lost",
        }
    }

    /// Whether the call is worth trying again within the sync. A refused PIN
    /// never is: too many could block the person's Edenred account.
    pub fn retries(self) -> bool {
        self == Self::Network
    }
}

/// How a connection does, kept from one sync to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Health {
    pub status: Status,
    /// Since when every sync failed. Maintenance doesn't count.
    pub failing_since: Option<DateTime<Utc>>,
    /// Since when Edenred shows its maintenance page.
    pub maintenance_since: Option<DateTime<Utc>>,
    /// Syncs in a row that got an answer Rahvo doesn't understand.
    pub changed_runs: u32,
    pub last_error: Option<&'static str>,
}

impl Health {
    /// After a sync that worked.
    pub const FINE: Self = Self {
        status: Status::Active,
        failing_since: None,
        maintenance_since: None,
        changed_runs: 0,
        last_error: None,
    };

    /// After a sync at `now` that ended in `trouble`. `None` leaves it as it is.
    pub fn after(self, trouble: Trouble, now: DateTime<Utc>) -> Option<Self> {
        let last_error = Some(trouble.code());
        let health = match trouble {
            Trouble::Nightly => return None,
            Trouble::SignInAgain | Trouble::KeyLost => Self {
                status: Status::ReauthRequired,
                last_error,
                ..Self::FINE
            },
            // Neither fine nor failing: what was wrong before stays wrong.
            Trouble::Maintenance => Self {
                maintenance_since: self.maintenance_since.or(Some(now)),
                failing_since: self.failing_since.filter(|_| self.status == Status::Error),
                changed_runs: 0,
                last_error,
                ..self
            },
            Trouble::Network | Trouble::RateLimited | Trouble::Changed => {
                let since = self.failing_since.unwrap_or(now);
                let changed_runs = if trouble == Trouble::Changed {
                    self.changed_runs.saturating_add(1)
                } else {
                    0
                };
                let failed = changed_runs >= CHANGED_RUNS || failing_too_long(since, now);
                Self {
                    status: if failed { Status::Error } else { self.status },
                    failing_since: Some(since),
                    maintenance_since: None,
                    changed_runs,
                    last_error,
                }
            }
        };
        Some(health)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_email_shows_only_its_first_letters_and_its_ending() {
        assert_eq!(mask_email("alex.doe@example.pt"), "a•••@e•••.pt");
        assert_eq!(mask_email(" b@mail.example.com "), "b•••@m•••.com");
        for not_one in ["", "no-at", "@example.pt", "alex@", "alex@nodot", "a@.pt"] {
            assert_eq!(mask_email(not_one), "•••", "{not_one}");
        }
    }

    #[test]
    fn a_card_keeps_only_its_last_four_digits() {
        assert_eq!(number_end("5xxx xxxx xxxx 4821").as_deref(), Some("4821"));
        assert_eq!(number_end("1234567890123456").as_deref(), Some("3456"));
        assert_eq!(number_end("12"), None);
        assert_eq!(account_name("•••• •••• •••• 0042"), "Refeição •••• 0042");
        assert_eq!(account_name(""), "Refeição");
    }

    #[test]
    fn only_a_restaurant_card_is_a_meal_card() {
        assert!(is_meal_card("RESTAURANT"));
        assert!(is_meal_card(" restaurant "));
        for other in ["EDUCATION", "GIFT", "", "RESTAURANTS"] {
            assert!(!is_meal_card(other), "{other}");
        }
    }

    #[test]
    fn a_card_identity_has_its_id_and_a_prefix() {
        assert_eq!(card_identity(" 991 "), "edenred card\0991");
        assert_ne!(card_identity("1"), card_identity("2"));
    }

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    #[test]
    fn a_top_up_is_income_and_a_purchase_an_expense() {
        assert_eq!(MovementKind::of(4040).flow(), Some(Flow::Income));
        assert_eq!(MovementKind::of(4010).flow(), Some(Flow::Expense));
        assert_eq!(MovementKind::of(4020), MovementKind::Other(4020));
        assert_eq!(MovementKind::of(4020).flow(), None);
    }

    #[test]
    fn a_moment_is_read_to_the_millisecond() {
        let read = instant("2026-12-09T12:48:31.207+0000").unwrap();
        assert_eq!(instant_text(read), "2026-12-09T12:48:31.207Z");
        for same in [
            "2026-12-09T12:48:31.207Z",
            "2026-12-09T13:48:31.207+01:00",
            " 2026-12-09T12:48:31.2079+0000 ",
        ] {
            assert_eq!(instant(same), Some(read), "{same}");
        }
        let whole = instant("2026-12-09T12:48:31+0000").unwrap();
        assert_eq!(instant_text(whole), "2026-12-09T12:48:31.000Z");
        for not_one in ["", "2026-12-09", "2026-12-09T12:48:31", "yesterday"] {
            assert_eq!(instant(not_one), None, "{not_one}");
        }
    }

    #[test]
    fn a_movement_is_booked_on_its_day_in_lisbon() {
        // 00:30 in Lisbon in summer is the day before in UTC.
        assert_eq!(booked_on(at("2026-07-09T23:30:00Z")), day("2026-07-10"));
        assert_eq!(booked_on(at("2026-12-09T23:30:00Z")), day("2026-12-09"));
        // The clocks change on 29 March and 25 October 2026, at 01:00 UTC.
        assert_eq!(lisbon(at("2026-03-29T00:59:00Z")).hour(), 0);
        assert_eq!(lisbon(at("2026-03-29T01:00:00Z")).hour(), 2);
        assert_eq!(lisbon(at("2026-10-25T00:59:00Z")).hour(), 1);
        assert_eq!(lisbon(at("2026-10-25T01:00:00Z")).hour(), 1);
        assert_eq!(lisbon(at("2026-10-25T02:00:00Z")).hour(), 2);
    }

    #[test]
    fn the_same_movement_always_has_the_same_identity() {
        let when = at("2026-12-09T12:48:31.207Z");
        let one = movement_identity("991", when, -980, 11_730);
        assert_eq!(
            one,
            "edenred movement\u{0}991\u{0}2026-12-09T12:48:31.207Z\u{0}-980\u{0}11730"
        );
        assert_eq!(movement_identity(" 991 ", when, -980, 11_730), one);
        // Two identical lunches: the balance after is another.
        assert_ne!(movement_identity("991", when, -980, 10_750), one);
        let later = when + Duration::milliseconds(1);
        assert_ne!(movement_identity("991", later, -980, 11_730), one);
        assert_ne!(movement_identity("992", when, -980, 11_730), one);
    }

    #[test]
    fn a_merchant_has_no_postcode_nor_town() {
        let read = |name| merchant(name);
        assert_eq!(
            read("Compra: CANTINA DO BAIRRO 9999-999 VILA EXEMPLO").as_deref(),
            Some("CANTINA DO BAIRRO")
        );
        assert_eq!(
            read("COMPRA:  Mercado   24  ").as_deref(),
            Some("Mercado 24")
        );
        // Nothing would be left of it.
        assert_eq!(read("Compra: 9999-999").as_deref(), Some("9999-999"));
        for none in ["Compra:", "Carregamento", "", "Comprá: X"] {
            assert_eq!(read(none), None, "{none}");
        }
    }

    fn link(on: &str, amount_minor: i64, balance_minor: i64) -> Link {
        Link {
            on: day(on),
            amount_minor,
            balance_minor,
        }
    }

    #[test]
    fn a_broken_chain_says_what_is_missing() {
        let whole = [
            link("2026-12-01", 17_600, 19_735),
            link("2026-12-03", -980, 18_755),
            link("2026-12-03", -650, 18_105),
        ];
        assert!(missing_in(&whole).is_empty());
        assert_eq!(whole[0].before_minor(), 2_135);
        let broken = [whole[0], whole[2], link("2026-12-05", -1_000, 16_105)];
        assert_eq!(
            missing_in(&broken),
            [
                Missing {
                    from: day("2026-12-01"),
                    to: day("2026-12-03"),
                    minor: -980,
                },
                Missing {
                    from: day("2026-12-03"),
                    to: day("2026-12-05"),
                    minor: -1_000,
                },
            ]
        );
        assert!(missing_in(&[]).is_empty());
        // Two on one day are one.
        let twice = [
            link("2026-12-03", -100, 900),
            link("2026-12-03", -100, 700),
            link("2026-12-03", -100, 500),
        ];
        assert_eq!(
            missing_in(&twice),
            [Missing {
                from: day("2026-12-03"),
                to: day("2026-12-03"),
                minor: -200,
            }]
        );
    }

    #[test]
    fn four_slots_a_day_and_none_at_night() {
        // Winter: Lisbon is UTC. The first and the last connection of the day.
        let all = |on, offset| slots(day(on), offset).collect::<Vec<_>>();
        assert_eq!(
            all("2026-12-09", 0),
            [
                at("2026-12-09T07:00:00Z"),
                at("2026-12-09T11:30:00Z"),
                at("2026-12-09T16:00:00Z"),
                at("2026-12-09T20:30:00Z"),
            ]
        );
        assert_eq!(all("2026-12-09", 359)[3], at("2026-12-10T00:59:00Z"));
        // Summer: an hour earlier in UTC, also around the days the clocks change.
        assert_eq!(all("2026-07-09", 0)[0], at("2026-07-09T06:00:00Z"));
        for on in ["2026-03-28", "2026-03-29", "2026-10-24", "2026-10-25"] {
            for offset in [0, 100, 359] {
                for slot in all(on, offset) {
                    assert!(!is_nightly_maintenance(slot), "{on} {offset}: {slot}");
                }
            }
        }
    }

    #[test]
    fn a_connection_is_due_once_a_slot_and_never_at_night() {
        let now = at("2026-12-09T12:00:00Z");
        assert!(due(None, now, 0));
        assert!(due(Some(at("2026-12-09T11:29:00Z")), now, 0));
        assert!(!due(Some(at("2026-12-09T11:30:00Z")), now, 0));
        assert_eq!(next_slot(now, 0), Some(at("2026-12-09T16:00:00Z")));
        // At night not even a connection that never synced.
        for night in ["2026-12-10T01:00:00Z", "2026-12-10T06:59:59Z"] {
            assert!(!due(None, at(night), 0), "{night}");
            assert_eq!(next_slot(at(night), 0), Some(at("2026-12-10T07:00:00Z")));
        }
        assert!(due(None, at("2026-12-10T00:59:59Z"), 0));
        // In summer the night is an hour earlier in UTC.
        assert!(!due(None, at("2026-07-10T00:00:00Z"), 0));
        assert!(due(None, at("2026-07-10T06:00:00Z"), 0));
        // Down since the evening: its last slot is still to do in the morning.
        let morning = at("2026-12-10T07:05:00Z");
        assert!(due(Some(at("2026-12-09T16:10:00Z")), morning, 60));
        assert!(!due(Some(at("2026-12-09T21:20:00Z")), morning, 60));
    }

    #[test]
    fn a_failure_shows_after_a_day() {
        let start = at("2026-12-09T12:00:00Z");
        let first = Health::FINE.after(Trouble::Network, start).unwrap();
        assert_eq!(first.status, Status::Active);
        assert_eq!(first.last_error, Some("network"));
        let almost = first
            .after(Trouble::Network, start + Duration::hours(23))
            .unwrap();
        assert_eq!(almost.status, Status::Active);
        assert_eq!(almost.failing_since, Some(start));
        let day_later = almost
            .after(Trouble::RateLimited, start + Duration::hours(24))
            .unwrap();
        assert_eq!(day_later.status, Status::Error);
    }

    #[test]
    fn maintenance_never_counts_as_failing() {
        let start = at("2026-12-09T12:00:00Z");
        let mut health = Health::FINE;
        for hours in [0, 6, 12, 36] {
            health = health
                .after(Trouble::Maintenance, start + Duration::hours(hours))
                .unwrap();
            assert_eq!(health.status, Status::Active);
            assert_eq!(health.maintenance_since, Some(start));
            assert_eq!(health.failing_since, None);
        }
        // A failure after it counts from then on.
        let after = start + Duration::hours(40);
        let failing = health.after(Trouble::Network, after).unwrap();
        assert_eq!(failing.status, Status::Active);
        assert_eq!(failing.failing_since, Some(after));
        assert_eq!(failing.maintenance_since, None);
        // At night nothing changes.
        assert_eq!(failing.after(Trouble::Nightly, after), None);
        // What failed for a day still does.
        let error = failing
            .after(Trouble::Network, after + Duration::hours(24))
            .unwrap();
        let still = error
            .after(Trouble::Maintenance, after + Duration::hours(30))
            .unwrap();
        assert_eq!(still.status, Status::Error);
        assert_eq!(still.failing_since, Some(after));
    }

    #[test]
    fn a_changed_answer_shows_the_third_time() {
        let now = at("2026-12-09T12:00:00Z");
        let mut health = Health::FINE;
        for _ in 0..2 {
            health = health.after(Trouble::Changed, now).unwrap();
            assert_eq!(health.status, Status::Active);
        }
        assert_eq!(
            health.after(Trouble::Changed, now).unwrap().status,
            Status::Error
        );
        // Not in a row.
        let between = health.after(Trouble::Network, now).unwrap();
        assert_eq!(
            between.after(Trouble::Changed, now).unwrap().status,
            Status::Active
        );
    }

    #[test]
    fn a_code_asked_again_stops_at_once() {
        let now = at("2026-12-09T12:00:00Z");
        for trouble in [Trouble::SignInAgain, Trouble::KeyLost] {
            let health = Health::FINE.after(trouble, now).unwrap();
            assert_eq!(health.status, Status::ReauthRequired);
            assert_eq!(health.last_error, Some(trouble.code()));
            assert!(!trouble.retries());
        }
        assert!(Trouble::Network.retries());
        assert!(!Trouble::Maintenance.retries() && !Trouble::Nightly.retries());
    }
}

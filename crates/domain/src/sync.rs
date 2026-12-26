//! Syncing a connected bank ([spec 02](../../../docs/spec/02-import.md), "Sync"
//! and "Errors and limits"): which days to ask for, which id each transaction
//! gets, when the next scheduled sync is, and what a failure leads to.
//!
//! The caller fetches and stores; these only decide.

use chrono::{DateTime, Days, Duration, NaiveDate, Utc};

/// How far back the first sync of an account asks.
pub const FIRST_DAYS: u64 = 730;
/// How many days before the last booked date a regular sync starts, for what
/// banks book late with an earlier date.
pub const OVERLAP_DAYS: u64 = 10;
/// Scheduled syncs a day.
pub const SCHEDULED_A_DAY: i64 = 4;
/// Minutes between two scheduled syncs of a connection.
pub const SLOT_MINUTES: i64 = 24 * 60 / SCHEDULED_A_DAY;
/// The least time between two syncs a person asks for, per connection.
pub const ON_DEMAND_EVERY_MINUTES: i64 = 15;
/// The same failure for this long puts the connection in `error`.
pub const FAILING_HOURS: i64 = 24;
/// How long a sync's run is kept.
pub const RUNS_KEPT_DAYS: i64 = 90;
/// How many days back banks give without a fresh sign-in, and so the least
/// expected of one.
pub const PROMISED_DAYS: u64 = 90;
/// How many days back to ask for instead, the first that is less than before,
/// when a bank refuses the days asked for. One less than [`PROMISED_DAYS`], as
/// some banks count today as one of the 90.
pub const NARROWER_DAYS: [u64; 3] = [365, PROMISED_DAYS - 1, 30];
/// The waits before each try again after a network error or a 5xx.
pub const RETRY_SECONDS: [u64; 3] = [2, 10, 60];

/* --------------------------------------------------------------- window */

/// The days one sync asks for, both included. Always whole days.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// The first sync of the account: as far back as the bank goes.
    pub first: bool,
}

/// The window of an account's sync on `today`. `history_start` is `None` until
/// its first sync; `last_booked` is the latest booked date it has.
pub fn window(
    history_start: Option<NaiveDate>,
    last_booked: Option<NaiveDate>,
    today: NaiveDate,
) -> Window {
    let first_from = today - Days::new(FIRST_DAYS);
    match history_start {
        None => Window {
            from: first_from,
            to: today,
            first: true,
        },
        Some(start) => {
            let known = last_booked.map_or(start, |last| last.max(start));
            Window {
                from: (known - Days::new(OVERLAP_DAYS)).clamp(first_from, today),
                to: today,
                first: false,
            }
        }
    }
}

/// What to ask for once the bank refused `window` for reaching too far back.
/// `None` when it was short already.
pub fn narrower(window: &Window) -> Option<Window> {
    NARROWER_DAYS
        .iter()
        .map(|days| window.to - Days::new(*days))
        .find(|from| *from > window.from)
        .map(|from| Window { from, ..*window })
}

/// Where an account's known history begins, after its first sync: the earliest
/// booked date that came, or the end of the window when nothing did.
pub fn history_start(booked: impl IntoIterator<Item = NaiveDate>, window: &Window) -> NaiveDate {
    booked.into_iter().min().unwrap_or(window.to)
}

/* ----------------------------------------------------------------- gap */

/// Days nothing is known about, both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    pub from: NaiveDate,
    pub to: NaiveDate,
}

/// The days the bank did not give in a sync on `today`, after a while without
/// one: from the day of the last good sync, seen only in part, to the day
/// before the bank's answer reaches back to.
///
/// `last_booked` is the latest booked date stored before this sync, and
/// `earliest` the earliest booked date the bank answered with. An answer that
/// begins late may only mean quiet days, so without other evidence the bank is
/// taken to reach [`PROMISED_DAYS`] back. A transaction Rahvo has, was within
/// those days and did not come again shows that it reaches less. Nothing is
/// known of the days before `window`, which may be a [`narrower`] one.
pub fn gap(
    last_synced: NaiveDate,
    last_booked: Option<NaiveDate>,
    earliest: Option<NaiveDate>,
    window: &Window,
) -> Option<Gap> {
    let today = window.to;
    if window.first
        || last_synced + Days::new(OVERLAP_DAYS) >= today
        || earliest.is_some_and(|day| day <= last_synced)
    {
        return None;
    }
    let promised = today - Days::new(PROMISED_DAYS);
    let falls_short = last_booked.is_some_and(|last| {
        last >= promised && last >= window.from && earliest.is_none_or(|day| day > last)
    });
    let reached = if falls_short {
        earliest.unwrap_or(today)
    } else {
        earliest
            .map_or(promised, |day| day.min(promised))
            .max(window.from)
    };
    (reached > last_synced).then(|| Gap {
        from: last_synced,
        to: reached - Days::new(1),
    })
}

/* --------------------------------------------------------------- amount */

/// Minor units in one unit of `currency` (ISO 4217): 100 for most, 1 for the
/// ones without cents, 1000 for the ones with three decimals.
pub fn decimals(currency: &str) -> u32 {
    match currency {
        "BIF" | "CLP" | "DJF" | "GNF" | "ISK" | "JPY" | "KMF" | "KRW" | "PYG" | "RWF" | "UGX"
        | "UYI" | "VND" | "VUV" | "XAF" | "XOF" | "XPF" => 0,
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        _ => 2,
    }
}

/// A decimal amount as banks write it (`"12.3"`, `"1500"`, `"-0.50"`) in minor
/// units of `currency`. `None` when it is not a number, has more decimals than
/// the currency, or is out of range.
pub fn minor_units(amount: &str, currency: &str) -> Option<i64> {
    let text = amount.trim();
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    let places = decimals(currency) as usize;
    let fraction = fraction.trim_end_matches('0');
    if !whole.bytes().all(|b| b.is_ascii_digit())
        || !fraction.bytes().all(|b| b.is_ascii_digit())
        || fraction.len() > places
    {
        return None;
    }
    let scale = 10_i64.checked_pow(places as u32)?;
    let whole: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let fraction: i64 = if fraction.is_empty() {
        0
    } else {
        format!("{fraction:0<places$}").parse().ok()?
    };
    let value = whole.checked_mul(scale)?.checked_add(fraction)?;
    if value > crate::record::AMOUNT_MAX_MINOR {
        return None;
    }
    Some(if negative { -value } else { value })
}

/* ------------------------------------------------------- transaction id */

/// Which rule gave a transaction its `provider_tx_id`. Kept with it, so a later
/// change of rule can be migrated rather than guessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdRule {
    EntryReference,
    TransactionId,
    Hash,
}

impl IdRule {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EntryReference => "entry_reference",
            Self::TransactionId => "transaction_id",
            Self::Hash => "hash",
        }
    }
}

/// What the id of a transaction is made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fields<'a> {
    pub entry_reference: Option<&'a str>,
    pub transaction_id: Option<&'a str>,
    pub booked_on: Option<NaiveDate>,
    pub value_on: Option<NaiveDate>,
    /// With its sign: negative is money out.
    pub amount_minor: i64,
    pub currency: &'a str,
    pub counterparty_iban: Option<&'a str>,
    pub counterparty_name: Option<&'a str>,
    pub description: &'a str,
}

/// A transaction's id at the provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TxId {
    /// Use as it is.
    Given(IdRule, String),
    /// Hash this (SHA-256, hex) and use `h:` and the hash.
    ToHash(String),
}

impl TxId {
    pub fn rule(&self) -> IdRule {
        match self {
            Self::Given(rule, _) => *rule,
            Self::ToHash(_) => IdRule::Hash,
        }
    }
}

/// The ids of the transactions of one account in one answer, in its order.
///
/// The bank's `entry_reference` when it has one, else its `transaction_id`,
/// else a hash of what the transaction is, with its place among the identical
/// ones of the same answer: two identical coffees on one day stay two.
pub fn tx_ids(account: &str, transactions: &[Fields<'_>]) -> Vec<TxId> {
    fn given(value: Option<&str>) -> Option<&str> {
        value.map(str::trim).filter(|v| !v.is_empty())
    }
    let mut seen: Vec<(String, usize)> = Vec::new();
    transactions
        .iter()
        .map(|tx| {
            if let Some(id) = given(tx.entry_reference) {
                return TxId::Given(IdRule::EntryReference, id.to_owned());
            }
            if let Some(id) = given(tx.transaction_id) {
                return TxId::Given(IdRule::TransactionId, id.to_owned());
            }
            let canonical = canonical(account, tx);
            let index = match seen.iter_mut().find(|(text, _)| *text == canonical) {
                Some((_, count)) => {
                    *count += 1;
                    *count - 1
                }
                None => {
                    seen.push((canonical.clone(), 1));
                    0
                }
            };
            TxId::ToHash(format!("{canonical}\u{1f}{index}"))
        })
        .collect()
}

fn canonical(account: &str, tx: &Fields<'_>) -> String {
    let day = |day: Option<NaiveDate>| day.map(|d| d.to_string()).unwrap_or_default();
    [
        account.to_owned(),
        day(tx.booked_on),
        day(tx.value_on),
        tx.amount_minor.to_string(),
        tx.currency.to_uppercase(),
        tx.counterparty_iban
            .map(|iban| {
                iban.chars()
                    .filter(|c| !c.is_whitespace())
                    .collect::<String>()
            })
            .unwrap_or_default()
            .to_lowercase(),
        normalised(tx.counterparty_name.unwrap_or_default()),
        normalised(tx.description),
    ]
    .join("\u{1f}")
}

/// Trimmed, lower-cased, with inner whitespace collapsed.
pub fn normalised(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/* ------------------------------------------------------------- schedule */

/// When the scheduled slot `now` is in began: four a day, at `offset` minutes
/// past midnight, 6:00, 12:00 and 18:00 UTC, so that connections are spread
/// over the day.
pub fn slot_start(now: DateTime<Utc>, offset_minutes: i64) -> DateTime<Utc> {
    let offset = offset_minutes.rem_euclid(SLOT_MINUTES);
    let minutes = (now.timestamp().div_euclid(60) - offset).div_euclid(SLOT_MINUTES);
    DateTime::<Utc>::from_timestamp((minutes * SLOT_MINUTES + offset) * 60, 0)
        .expect("a slot is within chrono's range")
}

/// When the next scheduled slot after `now` begins.
pub fn next_slot(now: DateTime<Utc>, offset_minutes: i64) -> DateTime<Utc> {
    slot_start(now, offset_minutes) + Duration::minutes(SLOT_MINUTES)
}

/// Whether a connection is due for its scheduled sync: none ran in the slot
/// `now` is in.
pub fn due(last_scheduled: Option<DateTime<Utc>>, now: DateTime<Utc>, offset_minutes: i64) -> bool {
    last_scheduled.is_none_or(|last| last < slot_start(now, offset_minutes))
}

/// When a person may ask for the next sync of a connection, if not now.
pub fn on_demand_wait(
    last_on_demand: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> Option<DateTime<Utc>> {
    let next = last_on_demand? + Duration::minutes(ON_DEMAND_EVERY_MINUTES);
    (next > now).then_some(next)
}

/* ------------------------------------------------------------- failures */

/// What went wrong with one account in one sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// Network error, timeout or 5xx, after the tries again.
    Network,
    /// The bank is under maintenance, or not there.
    Unavailable,
    /// Too many calls.
    RateLimited,
    /// The session expired, was revoked or is no longer valid.
    SessionEnded,
    /// The bank doesn't give the days Rahvo asked for, nor fewer.
    Period,
    /// Anything else: a refused call, an answer not as documented.
    Other,
}

impl Failure {
    /// Whether it counts towards the connection's `error` status. A bank under
    /// maintenance and a rate limit are expected to pass.
    pub fn counts(self) -> bool {
        matches!(self, Self::Network | Self::Period | Self::Other)
    }

    /// Whether the call is worth trying again within the run.
    pub fn retries(self) -> bool {
        matches!(self, Self::Network | Self::Unavailable)
    }
}

/// What a connection's status becomes once a session ended: `expired` past the
/// end of the consent, `revoked` before it or without a known end.
pub fn ended(consent_expires_at: Option<DateTime<Utc>>, now: DateTime<Utc>) -> crate::bank::Status {
    if consent_expires_at.is_some_and(|end| now >= end) {
        crate::bank::Status::Expired
    } else {
        crate::bank::Status::Revoked
    }
}

/// Whether failures since `failing_since` have lasted long enough for the
/// connection to show `error`.
pub fn failing_too_long(failing_since: DateTime<Utc>, now: DateTime<Utc>) -> bool {
    now - failing_since >= Duration::hours(FAILING_HOURS)
}

/* -------------------------------------------------------------- balance */

/// Which of the balances a bank reports anchors the derived balance: a booked
/// one, so that adding what was booked after its day gives the balance now, and
/// of those the latest. An available balance includes pending and credit, so it
/// is the last choice.
pub fn anchor<'a>(balances: impl IntoIterator<Item = (&'a str, NaiveDate)>) -> Option<usize> {
    const ORDER: [&str; 7] = ["CLBD", "ITBD", "XPCD", "OPBD", "CLAV", "ITAV", "OPAV"];
    let rank = |kind: &str| {
        ORDER
            .iter()
            .position(|known| known.eq_ignore_ascii_case(kind))
            .unwrap_or(ORDER.len())
    };
    balances
        .into_iter()
        .enumerate()
        .min_by_key(|(index, (kind, day))| (rank(kind), std::cmp::Reverse(*day), *index))
        .map(|(index, _)| index)
}

/// The same for a credit card: what is owed now. What is available on it is the
/// limit minus that, and the last statement (`PRCD`) is what was owed then:
/// neither anchors, so a card with nothing else shows no balance.
pub fn card_anchor<'a>(balances: impl IntoIterator<Item = (&'a str, NaiveDate)>) -> Option<usize> {
    let owed: Vec<(usize, (&str, NaiveDate))> = balances
        .into_iter()
        .enumerate()
        .filter(|(_, (kind, _))| {
            ["CLBD", "ITBD", "XPCD", "OPBD"]
                .iter()
                .any(|known| known.eq_ignore_ascii_case(kind))
        })
        .collect();
    let first = anchor(owed.iter().map(|(_, balance)| *balance))?;
    Some(owed[first].0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bank::Status;

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    #[test]
    fn a_card_is_anchored_by_what_is_owed() {
        let on = day("2026-12-18");
        assert_eq!(
            card_anchor([("ITAV", on), ("PRCD", on), ("ITBD", on), ("CLBD", on)]),
            Some(3)
        );
        assert_eq!(card_anchor([("CLAV", on), ("PRCD", on)]), None);
        assert_eq!(card_anchor([]), None);
    }

    #[test]
    fn the_first_sync_asks_for_two_years() {
        let w = window(None, None, day("2026-12-23"));
        assert_eq!(w.from, day("2024-12-23"));
        assert_eq!(w.to, day("2026-12-23"));
        assert!(w.first);
    }

    #[test]
    fn a_regular_sync_overlaps_ten_days() {
        let w = window(
            Some(day("2025-01-10")),
            Some(day("2026-12-20")),
            day("2026-12-23"),
        );
        assert_eq!(
            (w.from, w.to, w.first),
            (day("2026-12-10"), day("2026-12-23"), false)
        );
    }

    #[test]
    fn an_account_without_transactions_starts_from_its_history() {
        let w = window(Some(day("2026-12-01")), None, day("2026-12-23"));
        assert_eq!(w.from, day("2026-11-21"));
    }

    #[test]
    fn a_long_gap_asks_for_no_more_than_the_first_sync() {
        let w = window(
            Some(day("2020-01-01")),
            Some(day("2021-01-01")),
            day("2026-12-23"),
        );
        assert_eq!(w.from, day("2024-12-23"));
    }

    #[test]
    fn the_history_starts_at_the_earliest_booked_day() {
        let w = window(None, None, day("2026-12-23"));
        assert_eq!(
            history_start([day("2026-03-02"), day("2025-07-01")], &w),
            day("2025-07-01")
        );
        assert_eq!(history_start([], &w), day("2026-12-23"));
    }

    #[test]
    fn amounts_become_minor_units() {
        assert_eq!(minor_units("12.30", "EUR"), Some(1230));
        assert_eq!(minor_units("12.3", "EUR"), Some(1230));
        assert_eq!(minor_units("12", "EUR"), Some(1200));
        assert_eq!(minor_units("-0.05", "EUR"), Some(-5));
        assert_eq!(minor_units(" 7.50 ", "USD"), Some(750));
        assert_eq!(minor_units("1500", "JPY"), Some(1500));
        assert_eq!(minor_units("1.250", "KWD"), Some(1250));
        assert_eq!(minor_units("1.2500", "EUR"), Some(125));
        assert_eq!(minor_units(".5", "EUR"), Some(50));
    }

    #[test]
    fn what_is_not_an_amount_is_refused() {
        for text in [
            "",
            ".",
            "-",
            "1,30",
            "1.234",
            "abc",
            "1e3",
            "12.3.4",
            "99999999999999999",
        ] {
            assert_eq!(minor_units(text, "EUR"), None, "{text}");
        }
        assert_eq!(minor_units("1.5", "JPY"), None);
    }

    fn coffee<'a>() -> Fields<'a> {
        Fields {
            entry_reference: None,
            transaction_id: None,
            booked_on: Some(day("2026-12-20")),
            value_on: Some(day("2026-12-20")),
            amount_minor: -180,
            currency: "EUR",
            counterparty_iban: None,
            counterparty_name: Some("Café  Central"),
            description: "COMPRA 1234",
        }
    }

    #[test]
    fn the_bank_id_wins_when_there_is_one() {
        let mut tx = coffee();
        tx.entry_reference = Some(" E-1 ");
        tx.transaction_id = Some("T-1");
        let mut other = coffee();
        other.entry_reference = Some("");
        other.transaction_id = Some("T-2");
        assert_eq!(
            tx_ids("acc", &[tx, other]),
            vec![
                TxId::Given(IdRule::EntryReference, "E-1".into()),
                TxId::Given(IdRule::TransactionId, "T-2".into()),
            ]
        );
    }

    #[test]
    fn two_identical_coffees_are_two_transactions() {
        let ids = tx_ids("acc", &[coffee(), coffee()]);
        assert_ne!(ids[0], ids[1]);
        assert!(matches!(&ids[0], TxId::ToHash(text) if text.ends_with("\u{1f}0")));
        assert!(matches!(&ids[1], TxId::ToHash(text) if text.ends_with("\u{1f}1")));
        assert_eq!(ids[1].rule(), IdRule::Hash);
    }

    #[test]
    fn the_hash_is_the_same_on_the_next_sync() {
        let mut spaced = coffee();
        spaced.counterparty_name = Some(" café central ");
        spaced.description = "compra   1234";
        assert_eq!(tx_ids("acc", &[coffee()]), tx_ids("acc", &[spaced]));
        // Another account, day or amount is another transaction.
        let mut dearer = coffee();
        dearer.amount_minor = -190;
        assert_ne!(tx_ids("acc", &[coffee()]), tx_ids("acc", &[dearer]));
        assert_ne!(tx_ids("acc", &[coffee()]), tx_ids("other", &[coffee()]));
    }

    #[test]
    fn a_refused_period_gets_shorter_until_it_is_short() {
        let today = day("2027-06-30");
        let mut asked = window(None, None, today);
        let mut days = Vec::new();
        while let Some(next) = narrower(&asked) {
            assert!(next.first && next.to == today);
            days.push((today - next.from).num_days());
            asked = next;
        }
        assert_eq!(days, [365, 89, 30]);
        // A regular sync's few days can't be fewer.
        let regular = window(Some(day("2026-01-01")), Some(day("2027-06-25")), today);
        assert_eq!(narrower(&regular), None);
    }

    #[test]
    fn days_left_out_of_a_narrower_window_are_a_gap() {
        let today = day("2027-06-30");
        let window = Window {
            from: today - Days::new(30),
            to: today,
            first: false,
        };
        let found = super::gap(day("2027-03-03"), Some(day("2027-03-01")), None, &window);
        assert_eq!(
            found,
            Some(Gap {
                from: day("2027-03-03"),
                to: window.from - Days::new(1),
            })
        );
    }

    #[test]
    fn days_the_bank_no_longer_gives_are_a_gap() {
        let today = day("2027-06-30");
        let gap = |synced: &str, booked: &str, earliest: Option<&str>| {
            let window = window(Some(day("2026-01-01")), Some(day(booked)), today);
            super::gap(day(synced), Some(day(booked)), earliest.map(day), &window)
        };
        let days = |from, to| {
            Some(Gap {
                from: day(from),
                to: day(to),
            })
        };
        // 90 days back is 1 April. The last sync was before that.
        assert_eq!(
            gap("2027-03-03", "2027-03-01", Some("2027-04-05")),
            days("2027-03-03", "2027-03-31"),
            "the days from 1 to 4 April were quiet"
        );
        assert_eq!(
            gap("2027-03-03", "2027-03-01", Some("2027-03-21")),
            days("2027-03-03", "2027-03-20"),
            "the bank reaches further back"
        );
        assert_eq!(
            gap("2027-03-03", "2027-03-01", None),
            days("2027-03-03", "2027-03-31")
        );
        // What was known came again: nothing is missing.
        assert_eq!(gap("2027-03-03", "2027-03-01", Some("2027-03-01")), None);
        // Within the 90 days, a quiet account is only quiet.
        assert_eq!(gap("2027-05-10", "2027-01-15", None), None);
        assert_eq!(gap("2027-05-10", "2027-01-15", Some("2027-06-20")), None);
        // Unless a transaction that should have come again did not.
        assert_eq!(
            gap("2027-05-10", "2027-05-08", Some("2027-06-01")),
            days("2027-05-10", "2027-05-31")
        );
        // A few days without a sync are never one.
        assert_eq!(gap("2027-06-20", "2027-06-19", None), None);
        let first = window(None, None, today);
        assert_eq!(super::gap(day("2027-01-01"), None, None, &first), None);
    }

    #[test]
    fn a_connection_has_four_slots_a_day_at_its_offset() {
        let now = at("2026-12-23T13:10:00Z");
        assert_eq!(slot_start(now, 75), at("2026-12-23T07:15:00Z"));
        assert_eq!(slot_start(now, 70), at("2026-12-23T13:10:00Z"));
        assert_eq!(next_slot(now, 75), at("2026-12-23T13:15:00Z"));
        assert_eq!(
            slot_start(at("2026-12-23T00:30:00Z"), 75),
            at("2026-12-22T19:15:00Z")
        );
    }

    #[test]
    fn a_connection_is_due_once_a_slot() {
        let now = at("2026-12-23T13:20:00Z");
        assert!(due(None, now, 75));
        assert!(due(Some(at("2026-12-23T13:00:00Z")), now, 75));
        assert!(!due(Some(at("2026-12-23T13:16:00Z")), now, 75));
    }

    #[test]
    fn a_person_may_sync_every_fifteen_minutes() {
        let now = at("2026-12-23T13:20:00Z");
        assert_eq!(on_demand_wait(None, now), None);
        assert_eq!(on_demand_wait(Some(at("2026-12-23T13:00:00Z")), now), None);
        assert_eq!(
            on_demand_wait(Some(at("2026-12-23T13:10:00Z")), now),
            Some(at("2026-12-23T13:25:00Z"))
        );
    }

    #[test]
    fn failures_lead_where_the_spec_says() {
        assert!(Failure::Network.counts() && Failure::Network.retries());
        assert!(!Failure::Unavailable.counts() && Failure::Unavailable.retries());
        assert!(!Failure::RateLimited.counts() && !Failure::RateLimited.retries());
        assert!(Failure::Period.counts() && !Failure::Period.retries());
        assert!(Failure::Other.counts() && !Failure::Other.retries());
        let end = at("2026-12-23T00:00:00Z");
        assert_eq!(
            ended(Some(end), at("2026-12-24T00:00:00Z")),
            Status::Expired
        );
        assert_eq!(
            ended(Some(end), at("2026-12-01T00:00:00Z")),
            Status::Revoked
        );
        let since = at("2026-12-22T12:00:00Z");
        assert!(!failing_too_long(since, at("2026-12-23T11:59:00Z")));
        assert!(failing_too_long(since, at("2026-12-23T12:00:00Z")));
    }

    #[test]
    fn a_booked_balance_anchors() {
        let today = day("2026-12-23");
        assert_eq!(anchor([("ITAV", today), ("CLBD", today)]), Some(1));
        assert_eq!(
            anchor([("CLBD", day("2026-12-22")), ("ITAV", today)]),
            Some(0)
        );
        assert_eq!(
            anchor([("CLBD", day("2026-12-22")), ("CLBD", today)]),
            Some(1)
        );
        assert_eq!(anchor([("PRCD", today), ("XPCD", today)]), Some(1));
        assert_eq!(anchor(std::iter::empty()), None);
    }
}

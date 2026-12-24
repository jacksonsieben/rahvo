//! Investments with Trading 212 ([spec 08](../../../docs/spec/08-investments.md)):
//! what a key must be allowed to read, how cash movements become transactions,
//! which way a fill moves cash, how far back a sync reads, and when a key ends.
//!
//! The caller fetches and stores; these only decide.

use chrono::{DateTime, Days, Duration, NaiveDate, NaiveTime, Utc};

use crate::sync::{OVERLAP_DAYS, decimals};

/// The least time between two refreshes of the values because the app opened.
pub const VALUE_EVERY_SECONDS: i64 = 60;
/// Every refresh of the values is kept this long; then only the last of each day.
pub const EVERY_VALUE_DAYS: u64 = 90;
/// How many characters of the key are kept in clear, to tell it from another.
pub const KEY_END_CHARS: usize = 4;

/* ---------------------------------------------------------- permissions */

/// What a key must be allowed to read. Never to place an order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Account,
    Portfolio,
    Orders,
    Dividends,
    Transactions,
    Metadata,
}

impl Scope {
    /// In the order the key is checked. The metadata goes last: Trading 212
    /// answers it once every 50 seconds.
    pub const ALL: [Self; 6] = [
        Self::Account,
        Self::Portfolio,
        Self::Orders,
        Self::Dividends,
        Self::Transactions,
        Self::Metadata,
    ];

    /// What is told of a key that lacks it: stable, for the app to put in words.
    pub fn missing_code(self) -> &'static str {
        match self {
            Self::Account => "scope_account",
            Self::Portfolio => "scope_portfolio",
            Self::Orders => "scope_history_orders",
            Self::Dividends => "scope_history_dividends",
            Self::Transactions => "scope_history_transactions",
            Self::Metadata => "scope_metadata",
        }
    }
}

/* -------------------------------------------------------------- numbers */

/// Billionths in one: numbers are worked out as whole billionths.
const BILLION: i128 = 1_000_000_000;

/// A number as JSON writes it (`8340.63`, `-0.5`, `1e-7`) in billionths; what is
/// smaller is cut. `None` when it is no number, or absurdly large.
pub fn billionths(text: &str) -> Option<i128> {
    let text = text.trim();
    let (negative, text) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let (mantissa, exponent) = match text.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, exponent.parse::<i32>().ok()?),
        None => (text, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    if digits.is_empty() || digits.len() > 34 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value: i128 = digits.parse().ok()?;
    // Where the last digit stands, counted from the billionths.
    let shift = 9_i32
        .checked_sub(i32::try_from(fraction.len()).ok()?)?
        .checked_add(exponent)?;
    let value = if shift >= 0 {
        value.checked_mul(10_i128.checked_pow(shift.unsigned_abs())?)?
    } else {
        10_i128
            .checked_pow(shift.unsigned_abs())
            .map_or(0, |by| value / by)
    };
    Some(if negative { -value } else { value })
}

/// Billionths of one unit of `currency` in its minor units, to the nearest one;
/// a half goes away from zero. `None` out of range.
pub fn to_minor(billionths: i128, currency: &str) -> Option<i64> {
    let scaled = billionths.checked_mul(10_i128.pow(decimals(currency)))?;
    let half = if scaled < 0 {
        -BILLION / 2
    } else {
        BILLION / 2
    };
    let minor = i64::try_from((scaled + half) / BILLION).ok()?;
    (minor.unsigned_abs() <= crate::record::AMOUNT_MAX_MINOR.unsigned_abs()).then_some(minor)
}

/// [`billionths`], then [`to_minor`]: Trading 212 gives values with more
/// decimals than the currency has.
pub fn minor(text: &str, currency: &str) -> Option<i64> {
    to_minor(billionths(text)?, currency)
}

/* ------------------------------------------------------- cash movements */

/// The type of an item of the transactions history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Movement {
    Deposit,
    Withdrawal,
    /// Between two Trading 212 accounts of the same person (Invest ↔ ISA).
    Transfer,
    Fee,
    InterestOnCash,
    LendingInterest,
}

impl Movement {
    pub const ALL: [Self; 6] = [
        Self::Deposit,
        Self::Withdrawal,
        Self::Transfer,
        Self::Fee,
        Self::InterestOnCash,
        Self::LendingInterest,
    ];
    /// What the account is paid, next to its dividends.
    pub const INTEREST: [Self; 2] = [Self::InterestOnCash, Self::LendingInterest];
    /// What the person moves in and out, to the bank or to another account there.
    pub const MOVED: [Self; 3] = [Self::Deposit, Self::Withdrawal, Self::Transfer];

    /// As Trading 212 calls it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Deposit => "DEPOSIT",
            Self::Withdrawal => "WITHDRAW",
            Self::Transfer => "TRANSFER",
            Self::Fee => "FEE",
            Self::InterestOnCash => "INTEREST_ON_FREE_CASH",
            Self::LendingInterest => "LENDING_INTEREST",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }

    /// Trading 212 gives no text: this one is always the same, so a rule can
    /// match on it.
    pub fn description(self) -> &'static str {
        match self {
            Self::Deposit => "Deposit",
            Self::Withdrawal => "Withdrawal",
            Self::Transfer => "Transfer between Trading 212 accounts",
            Self::Fee => "Fee",
            Self::InterestOnCash => "Interest on cash",
            Self::LendingInterest => "Interest on share lending",
        }
    }

    /// The amount with Rahvo's sign: negative is money out. Trading 212 doesn't
    /// document its own, so what can only go one way goes that way.
    pub fn signed(self, amount_minor: i64) -> i64 {
        match self {
            Self::Deposit => amount_minor.abs(),
            Self::Withdrawal | Self::Fee => -amount_minor.abs(),
            // Interest taken back is money out.
            Self::Transfer | Self::InterestOnCash | Self::LendingInterest => amount_minor,
        }
    }
}

/// What a dividend is called: "Vanguard FTSE All-World · dividend".
pub fn dividend_description(instrument: &str, kind: &str) -> String {
    let kind = match kind {
        "" | "ORDINARY" | "DIVIDEND" => "dividend".to_owned(),
        other => other.to_lowercase().replace('_', " "),
    };
    format!("{} · {kind}", instrument.trim())
        .chars()
        .take(crate::record::TEXT_MAX_CHARS)
        .collect()
}

/* ---------------------------------------------------------------- fills */

/// Which way an order goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Buy,
    Sell,
}

impl Side {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "BUY" => Some(Self::Buy),
            "SELL" => Some(Self::Sell),
            _ => None,
        }
    }

    /// The value stored.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Buy => "buy",
            Self::Sell => "sell",
        }
    }

    /// What the fill did to the account's cash: a buy takes from it.
    pub fn signed(self, net_value_minor: i64) -> i64 {
        match self {
            Self::Buy => -net_value_minor.abs(),
            Self::Sell => net_value_minor.abs(),
        }
    }
}

/// The day the holding was first bought, since it was last none at all. The
/// fills go from the oldest: the day, the side, and the quantity in billionths.
pub fn held_since(fills: impl IntoIterator<Item = (NaiveDate, Side, i128)>) -> Option<NaiveDate> {
    let (mut since, mut held) = (None, 0_i128);
    for (day, side, quantity) in fills {
        match side {
            Side::Buy => {
                since = since.or(Some(day));
                held = held.saturating_add(quantity);
            }
            Side::Sell => {
                held = held.saturating_sub(quantity).max(0);
                if held == 0 {
                    since = None;
                }
            }
        }
    }
    since
}

/// How people know a ticker of Trading 212's: `AAPL_US_EQ` is AAPL, and
/// `VWRLa_EQ`, whose small letter is the exchange, is VWRL.
pub fn symbol(ticker: &str) -> &str {
    let name = ticker.split('_').next().unwrap_or(ticker);
    let short = name.trim_end_matches(|c: char| c.is_ascii_lowercase());
    if short.is_empty() { ticker } else { short }
}

/* ------------------------------------------------------- worth over time */

/// How far back the worth over time goes.
pub const WEEKS_SHOWN: u64 = 52;

/// Where an account stood at the end of a week.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Week {
    /// Its last day. The last week ends today.
    pub ends_on: NaiveDate,
    /// The last reading of that week; none, when nothing was read in it.
    pub worth_minor: Option<i64>,
    /// Everything put in until then, minus everything taken out.
    pub put_in_minor: i64,
}

/// The weeks up to `today`, oldest first: from the one that has the first day
/// anything is known of, and at most [`WEEKS_SHOWN`]. `worth` is the last reading
/// of each day; `moved` is what was put in, or taken out, on a day.
pub fn weeks(
    worth: &[(NaiveDate, i64)],
    moved: &[(NaiveDate, i64)],
    today: NaiveDate,
) -> Vec<Week> {
    let days = || worth.iter().chain(moved).map(|(day, _)| *day);
    let Some(first) = days().filter(|day| *day <= today).min() else {
        return Vec::new();
    };
    let mut weeks: Vec<Week> = (0..WEEKS_SHOWN)
        .map_while(|back| today.checked_sub_days(Days::new(back * 7)))
        .take_while(|ends_on| *ends_on >= first)
        .map(|ends_on| Week {
            ends_on,
            worth_minor: worth
                .iter()
                .filter(|(day, _)| *day <= ends_on && *day > ends_on - Days::new(7))
                .max_by_key(|(day, _)| *day)
                .map(|(_, minor)| *minor),
            put_in_minor: moved
                .iter()
                .filter(|(day, _)| *day <= ends_on)
                .map(|(_, minor)| minor)
                .sum(),
        })
        .collect();
    weeks.reverse();
    weeks
}

/* ----------------------------------------------------------------- sync */

/// Whether a sync that reads a history from its newest item may stop after a
/// page: Rahvo had all of it, and it reaches further back than the days in which
/// late items appear. `newest_known` is the newest item from earlier syncs.
/// Only for a history that was once read to its end.
pub fn read_enough(all_known: bool, oldest: NaiveDate, newest_known: Option<NaiveDate>) -> bool {
    all_known && newest_known.is_some_and(|newest| oldest < newest - Days::new(OVERLAP_DAYS))
}

/// Whether the app opening may refresh the values again.
pub fn value_due(last: Option<DateTime<Utc>>, now: DateTime<Utc>) -> bool {
    last.is_none_or(|last| now - last >= Duration::seconds(VALUE_EVERY_SECONDS))
}

/// How long to wait before the next call, from `x-ratelimit-reset`: a Unix time,
/// in seconds or, as Trading 212 doesn't say which, in milliseconds.
pub fn wait_for_reset(reset: i64, now: DateTime<Utc>) -> Duration {
    // In seconds, this is the year 5138.
    let millis = if reset > 100_000_000_000 {
        reset
    } else {
        reset.saturating_mul(1000)
    };
    Duration::milliseconds(
        millis
            .saturating_sub(now.timestamp_millis())
            .clamp(0, 120_000),
    )
}

/* ------------------------------------------------------------------ key */

/// When a key given an end date stops: with the end of that day. `None` when the
/// day has passed, or is no day Rahvo keeps.
pub fn key_ends(day: NaiveDate, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let day = crate::record::date(day).ok()?;
    let end = day
        .and_time(NaiveTime::from_hms_opt(23, 59, 59).expect("a time of day"))
        .and_utc();
    (end > now).then_some(end)
}

/// The end of a key, kept in clear to show which one it is. A key so short that
/// this would give much of it away shows nothing.
pub fn key_end(key: &str) -> String {
    let count = key.chars().count();
    if count < KEY_END_CHARS * 3 {
        return String::new();
    }
    key.chars().skip(count - KEY_END_CHARS).collect()
}

/// Whether a text can be a key or a secret: something, in one piece. A key has no
/// colon, which is where HTTP Basic divides it from the secret.
pub fn is_credential(value: &str) -> bool {
    (1..=512).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_graphic())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    #[test]
    fn numbers_are_read_exactly() {
        assert_eq!(billionths("8340.63"), Some(8_340_630_000_000));
        assert_eq!(billionths("-0.5"), Some(-500_000_000));
        assert_eq!(billionths("12"), Some(12_000_000_000));
        assert_eq!(billionths("1e-7"), Some(100));
        assert_eq!(billionths("1.5E3"), Some(1_500_000_000_000));
        assert_eq!(billionths("1e-30"), Some(0));
        for wrong in ["", "-", ".", "abc", "1.2.3", "1e", "1e99", "NaN"] {
            assert_eq!(billionths(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn values_are_rounded_to_the_currency() {
        assert_eq!(minor("8340.63", "EUR"), Some(834_063));
        assert_eq!(minor("5057.0051", "EUR"), Some(505_701));
        assert_eq!(minor("1.005", "EUR"), Some(101));
        assert_eq!(minor("-1.005", "EUR"), Some(-101));
        // What a sum of binary fractions looks like.
        assert_eq!(minor("142.35000000000002", "EUR"), Some(14_235));
        assert_eq!(minor("142.34999999999997", "EUR"), Some(14_235));
        assert_eq!(minor("1500.4", "JPY"), Some(1_500));
        assert_eq!(minor("1e20", "EUR"), None);
    }

    #[test]
    fn a_movement_goes_the_way_its_type_says() {
        let signed = |kind, amount| Movement::parse(kind).unwrap().signed(amount);
        assert_eq!(signed("DEPOSIT", 100), 100);
        for amount in [250, -250] {
            assert_eq!(signed("WITHDRAW", amount), -250);
            assert_eq!(signed("FEE", amount), -250);
        }
        assert_eq!(signed("TRANSFER", -40), -40);
        assert_eq!(signed("INTEREST_ON_FREE_CASH", 41), 41);
        assert_eq!(signed("LENDING_INTEREST", -3), -3);
        assert_eq!(Movement::parse("SOMETHING_NEW"), None);
    }

    #[test]
    fn a_holding_is_held_since_it_was_last_none() {
        use Side::{Buy, Sell};
        let since = |fills: &[(&str, Side, i128)]| {
            held_since(
                fills
                    .iter()
                    .map(|(on, side, count)| (day(on), *side, *count)),
            )
        };
        assert_eq!(since(&[]), None);
        let mut fills = vec![("2026-02-03", Buy, 10), ("2026-03-03", Sell, 4)];
        assert_eq!(since(&fills), Some(day("2026-02-03")));
        // More sold than bought: a split, or a history that starts later.
        fills.push(("2026-04-03", Sell, 9));
        assert_eq!(since(&fills), None);
        fills.extend([("2026-05-03", Buy, 1), ("2026-06-03", Buy, 1)]);
        assert_eq!(since(&fills), Some(day("2026-05-03")));
    }

    #[test]
    fn a_ticker_is_shown_without_its_exchange() {
        for (ticker, shown) in [
            ("AAPL_US_EQ", "AAPL"),
            ("VWRLa_EQ", "VWRL"),
            ("O_US_EQ", "O"),
            ("BRK.B", "BRK.B"),
            ("abc", "abc"),
        ] {
            assert_eq!(symbol(ticker), shown);
        }
    }

    #[test]
    fn a_week_has_its_last_worth_and_all_that_was_put_in() {
        let worth = [
            (day("2026-12-08"), 90),
            (day("2026-12-10"), 100),
            (day("2026-12-18"), 120),
        ];
        let moved = [(day("2026-11-25"), 100), (day("2026-12-11"), -30)];
        let found = weeks(&worth, &moved, day("2026-12-18"));
        let found: Vec<_> = found
            .iter()
            .map(|w| (w.ends_on, w.worth_minor, w.put_in_minor))
            .collect();
        assert_eq!(
            found,
            [
                (day("2026-11-27"), None, 100),
                (day("2026-12-04"), None, 100),
                (day("2026-12-11"), Some(100), 70),
                (day("2026-12-18"), Some(120), 70),
            ]
        );
        assert_eq!(weeks(&[], &[], day("2026-12-18")), []);
        // An old account shows a year, with what was put in before it.
        let old = weeks(&[], &[(day("2019-01-01"), 5)], day("2026-12-18"));
        assert_eq!(old.len(), 52);
        assert_eq!(old[0].put_in_minor, 5);
    }

    #[test]
    fn a_dividend_names_its_instrument_and_type() {
        assert_eq!(
            dividend_description("Vanguard FTSE All-World", "ORDINARY"),
            "Vanguard FTSE All-World · dividend"
        );
        assert_eq!(
            dividend_description("Realty Income", "RETURN_OF_CAPITAL"),
            "Realty Income · return of capital"
        );
        assert_eq!(
            dividend_description(&"é".repeat(400), "ORDINARY")
                .chars()
                .count(),
            254
        );
    }

    #[test]
    fn a_buy_takes_cash_and_a_sell_brings_it() {
        for value in [500, -500] {
            assert_eq!(Side::parse("BUY").unwrap().signed(value), -500);
            assert_eq!(Side::parse("SELL").unwrap().signed(value), 500);
        }
        assert_eq!(Side::parse("HOLD"), None);
    }

    #[test]
    fn a_sync_reads_past_the_days_in_which_late_items_come() {
        let newest = Some(day("2026-12-16"));
        assert!(read_enough(true, day("2026-12-05"), newest));
        assert!(!read_enough(true, day("2026-12-06"), newest), "10 days");
        assert!(!read_enough(false, day("2026-01-01"), newest), "news in it");
        assert!(!read_enough(true, day("2026-01-01"), None));
    }

    #[test]
    fn the_app_refreshes_the_values_once_a_minute() {
        let now = at("2026-12-18T14:00:00Z");
        assert!(value_due(None, now));
        assert!(!value_due(Some(at("2026-12-18T13:59:01Z")), now));
        assert!(value_due(Some(at("2026-12-18T13:59:00Z")), now));
    }

    #[test]
    fn a_limit_ends_at_a_time_in_seconds_or_milliseconds() {
        let now = at("2026-12-18T14:00:00Z");
        let reset = now.timestamp() + 42;
        assert_eq!(wait_for_reset(reset, now), Duration::seconds(42));
        assert_eq!(wait_for_reset(reset * 1000, now), Duration::seconds(42));
        assert_eq!(wait_for_reset(now.timestamp() - 5, now), Duration::zero());
        assert_eq!(wait_for_reset(i64::MAX, now), Duration::seconds(120));
        assert_eq!(wait_for_reset(i64::MIN, now), Duration::zero());
    }

    #[test]
    fn a_key_lasts_until_the_end_of_its_day() {
        let now = at("2026-12-18T14:00:00Z");
        assert_eq!(
            key_ends(day("2027-01-01"), now),
            Some(at("2027-01-01T23:59:59Z"))
        );
        assert!(key_ends(day("2026-12-18"), now).is_some(), "today");
        assert_eq!(key_ends(day("2026-12-17"), now), None);
        assert_eq!(key_ends(day("2999-01-01"), now), None);
    }

    #[test]
    fn only_the_end_of_a_key_is_shown() {
        assert_eq!(key_end("29384756AbCdEfGh7Q2F"), "7Q2F");
        assert_eq!(key_end("short"), "", "too much of it");
    }

    #[test]
    fn a_credential_is_one_piece_of_text() {
        assert!(is_credential("29384756AbCdEfGh7Q2F"));
        for wrong in ["", "two words", "line\nbreak", "chavé", &"a".repeat(513)] {
            assert!(!is_credential(wrong), "{wrong}");
        }
    }

    #[test]
    fn every_permission_has_a_code_of_its_own() {
        let codes: std::collections::HashSet<_> = Scope::ALL
            .iter()
            .map(|scope| scope.missing_code())
            .collect();
        assert_eq!(codes.len(), Scope::ALL.len());
    }
}

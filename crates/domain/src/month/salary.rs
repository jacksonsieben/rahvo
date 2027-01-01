//! The main income (spec 04, "Periods follow the main income"): suggesting it,
//! recognising each arrival, and saying when the next one is expected.

use chrono::{Datelike, Days, Months, NaiveDate, Weekday};
use uuid::Uuid;

use super::{Tx, median};
use crate::flow::Flow;

/// How far from the median of the last arrivals an amount may be, in percent.
pub const TOLERANCE_PCT: u32 = 25;
/// How many arrivals "the last arrivals" are.
pub const RECENT: usize = 6;
/// Days after the expected window before the salary is called late.
pub const LATE_AFTER_DAYS: u64 = 3;
/// A match this many days before the expected one already opens a period (a
/// December salary paid early); an earlier one is a bonus or a correction.
pub const EARLY_DAYS: u64 = 10;
/// The shortest period a start can make, in days: half a month.
pub const HALF_MONTH: u64 = 15;
/// Arrivals it takes to suggest a main income.
pub const SUGGEST_ARRIVALS: usize = 3;

/// Who a transaction came from. When the bank names nobody (a salary booked as
/// "PAGAMENTO DE VENCIMENTO", every month the same), what it says of the credit
/// and the account it arrived on stand for the payer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Payer {
    pub name: Option<String>,
    pub iban: Option<String>,
    /// What the bank wrote on the transaction.
    pub description: Option<String>,
    /// The account the transaction is on.
    pub account: Option<Uuid>,
}

/// A description without what changes from one month to the next: in capitals,
/// one space between words, and no word with a digit in it (a reference, a
/// date, a number). `None` when nothing is left.
pub fn description_key(description: &str) -> Option<String> {
    let key = description
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty() && !word.chars().any(|c| c.is_numeric()))
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase();
    (!key.is_empty()).then_some(key)
}

impl Payer {
    fn name_key(&self) -> Option<String> {
        let key = self
            .name
            .as_deref()?
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        (!key.is_empty()).then_some(key)
    }

    fn iban_key(&self) -> Option<String> {
        let key: String = self
            .iban
            .as_deref()?
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_uppercase();
        (!key.is_empty()).then_some(key)
    }

    /// Whether a name or an IBAN says who paid.
    pub fn is_named(&self) -> bool {
        self.name_key().is_some() || self.iban_key().is_some()
    }

    /// The description that stands for a payer nobody named, with the account
    /// it is on: `None` when the payer is named, or when there is neither.
    pub fn described(&self) -> Option<(String, Uuid)> {
        if self.is_named() {
            return None;
        }
        let description = description_key(self.description.as_deref()?)?;
        Some((description, self.account?))
    }

    /// What identifies this payer: the name, whatever its case and punctuation,
    /// or the IBAN when there is no name, or else the description on its
    /// account ([`Payer::described`]). `None` when nothing says who paid.
    pub fn key(&self) -> Option<String> {
        self.name_key().or_else(|| self.iban_key()).or_else(|| {
            let (description, account) = self.described()?;
            Some(format!("{account} {description}"))
        })
    }

    /// Whether both are the same payer, by name or by IBAN; or, when neither
    /// is named, by the description on the same account.
    pub fn is(&self, other: &Self) -> bool {
        fn same<T: PartialEq>(a: Option<T>, b: Option<T>) -> bool {
            a.is_some() && a == b
        }
        same(self.iban_key(), other.iban_key())
            || same(self.name_key(), other.name_key())
            || same(self.described(), other.described())
    }

    /// What a source keeps of it: the name and the IBAN, or the description
    /// that stands for them, as [`description_key`] has it.
    pub fn kept(&self) -> Self {
        match self.described() {
            Some((description, account)) => Self {
                description: Some(description),
                account: Some(account),
                ..Self::default()
            },
            None => Self {
                name: self.name.clone(),
                iban: self.iban.clone(),
                ..Self::default()
            },
        }
    }
}

/// The confirmed main income: what an arrival has to look like.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainIncome {
    pub payer: Payer,
    /// The amount expected when no arrival is known yet.
    pub expected_minor: i64,
    pub tolerance_pct: u32,
    /// Day of the month, 1 to 31, until there are arrivals to take it from.
    pub expected_day: u32,
    /// Days around the expected one that are still on time.
    pub window_days: u32,
    /// The arrival the user confirmed: detection walks out from it.
    pub confirmed_on: NaiveDate,
}

/// Why a transaction can't be the main income.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotASalary {
    /// Money out, or a transfer between the user's own accounts.
    NotIncome,
    /// Neither a name, an IBAN nor a description says who paid.
    NoPayer,
}

impl MainIncome {
    /// The main income the user confirms by pointing at one arrival: its payer
    /// (or, when the bank names none, its description on that account), with the
    /// amount and the day taken from that payer's monthly credits.
    pub fn confirm(tx: &Tx, all: &[Tx]) -> Result<Self, NotASalary> {
        if !is_credit(tx) {
            return Err(NotASalary::NotIncome);
        }
        tx.payer.key().ok_or(NotASalary::NoPayer)?;
        let from_payer: Vec<&Tx> = credits(all).filter(|t| t.payer.is(&tx.payer)).collect();
        let mut chain = monthly_chain(tx, &from_payer);
        chain.truncate(RECENT);
        let amounts: Vec<i64> = chain.iter().map(|t| t.amount_minor).collect();
        let dates: Vec<NaiveDate> = chain.iter().rev().map(|t| t.booked_on).collect();
        let rhythm = Rhythm::of(&dates).expect("the chain holds at least `tx`");
        Ok(Self {
            payer: tx.payer.kept(),
            expected_minor: median(&amounts).unwrap_or(tx.amount_minor),
            tolerance_pct: TOLERANCE_PCT,
            expected_day: rhythm.day,
            window_days: rhythm.window_days,
            confirmed_on: tx.booked_on,
        })
    }

    /// Every transaction that matches the payer and the amount range, oldest
    /// first. The range moves with the arrivals (the median of the last six), so
    /// a salary that grows over the years is still recognised in both directions.
    pub fn arrivals<'a>(&self, all: &'a [Tx]) -> Vec<&'a Tx> {
        let mut candidates: Vec<&Tx> = credits(all).filter(|t| t.payer.is(&self.payer)).collect();
        candidates.sort_by_key(|t| (t.booked_on, t.id));
        let split = candidates.partition_point(|t| t.booked_on < self.confirmed_on);
        let (before, after) = candidates.split_at(split);

        let later = self.walk(after.iter().copied(), &[]);
        let nearest: Vec<i64> = later.iter().map(|t| t.amount_minor).take(RECENT).collect();
        let mut found = self.walk(before.iter().rev().copied(), &nearest);
        found.reverse();
        found.extend(later);
        found
    }

    fn walk<'a>(&self, txs: impl Iterator<Item = &'a Tx>, seen: &[i64]) -> Vec<&'a Tx> {
        // The confirmed amount stands in until there are six arrivals.
        let mut amounts = vec![self.expected_minor; RECENT];
        amounts.extend(seen.iter().rev());
        let mut found = Vec::new();
        for tx in txs {
            let recent = &amounts[amounts.len().saturating_sub(RECENT)..];
            let expected = median(recent).expect("never empty");
            if within(tx.amount_minor, expected, self.tolerance_pct) {
                amounts.push(tx.amount_minor);
                found.push(tx);
            }
        }
        found
    }

    /// The arrivals that start a period. A second match inside the same period
    /// (a bonus, a correction) is ordinary income and starts nothing.
    pub fn starts<'a>(&self, all: &'a [Tx]) -> Vec<&'a Tx> {
        let mut starts: Vec<&Tx> = Vec::new();
        for tx in self.arrivals(all) {
            let opens = match starts.last() {
                None => true,
                Some(last) => {
                    let dates: Vec<NaiveDate> = starts.iter().map(|t| t.booked_on).collect();
                    let next = self.rhythm(&dates).next_after(last.booked_on);
                    tx.booked_on >= next - Days::new(EARLY_DAYS)
                }
            };
            if opens {
                starts.push(tx);
            }
        }
        starts
    }

    /// When this income arrives, from the dates of its arrivals (oldest first),
    /// or from what was confirmed while there are too few to tell.
    pub fn rhythm(&self, arrivals: &[NaiveDate]) -> Rhythm {
        match Rhythm::of(arrivals) {
            Some(rhythm) if arrivals.len() >= SUGGEST_ARRIVALS => rhythm,
            Some(rhythm) => Rhythm {
                window_days: self.window_days,
                ..rhythm
            },
            None => Rhythm {
                day: self.expected_day,
                window_days: self.window_days,
                weekend: None,
            },
        }
    }
}

/// Where an arrival goes when its day falls on a weekend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeekendShift {
    FridayBefore,
    MondayAfter,
}

/// The day of the month an income arrives on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rhythm {
    /// Day of the month, 1 to 31; a shorter month uses its last day.
    pub day: u32,
    /// How many days around it the arrivals fall, at least one.
    pub window_days: u32,
    /// Only when the history shows it.
    pub weekend: Option<WeekendShift>,
}

/// The next arrival: the day, and the window around it that is still on time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Expected {
    pub on: NaiveDate,
    pub from: NaiveDate,
    pub to: NaiveDate,
}

impl Expected {
    /// Whether, with nothing arrived, `today` is late: three days have passed
    /// since the window ended.
    pub fn is_late(&self, today: NaiveDate) -> bool {
        today >= self.to + Days::new(LATE_AFTER_DAYS)
    }
}

impl Rhythm {
    /// From the last six of these dates (oldest first); `None` without any.
    pub fn of(arrivals: &[NaiveDate]) -> Option<Self> {
        let recent = &arrivals[arrivals.len().saturating_sub(RECENT)..];
        // Days around a month's end are neighbours (30, 31, 1), so each day is
        // read as the distance from the last arrival's, half a month either way.
        let anchor = i64::from(recent.last()?.day());
        let days: Vec<i64> = recent
            .iter()
            .map(|date| {
                let away = i64::from(date.day()) - anchor;
                anchor
                    + if away > 15 {
                        away - 31
                    } else if away < -15 {
                        away + 31
                    } else {
                        away
                    }
            })
            .collect();
        let middle = median(&days)?;
        let widest = days.iter().map(|d| (d - middle).unsigned_abs()).max()?;
        let day = u32::try_from((middle - 1).rem_euclid(31) + 1).expect("1 to 31");
        Some(Self {
            day,
            window_days: u32::try_from(widest.clamp(1, 5)).expect("1 to 5"),
            weekend: weekend_shift(recent, day),
        })
    }

    /// The next arrival after a period that started on `start`.
    pub fn next_after(&self, start: NaiveDate) -> NaiveDate {
        let soonest = start + Days::new(HALF_MONTH);
        (0..)
            .map(|months| self.shifted(on_day(start, months, self.day)))
            .find(|date| *date >= soonest)
            .expect("some month has a day after `soonest`")
    }

    pub fn expected_after(&self, start: NaiveDate) -> Expected {
        let on = self.next_after(start);
        let window = Days::new(u64::from(self.window_days));
        Expected {
            on,
            from: on - window,
            to: on + window,
        }
    }

    fn shifted(&self, date: NaiveDate) -> NaiveDate {
        let past_friday = match date.weekday() {
            Weekday::Sat => 1,
            Weekday::Sun => 2,
            _ => return date,
        };
        match self.weekend {
            None => date,
            Some(WeekendShift::FridayBefore) => date - Days::new(past_friday),
            Some(WeekendShift::MondayAfter) => date + Days::new(3 - past_friday),
        }
    }
}

/// The history shows a shift when nothing ever arrived on a weekend although
/// the usual day fell on one.
fn weekend_shift(arrivals: &[NaiveDate], day: u32) -> Option<WeekendShift> {
    if arrivals.iter().any(|date| is_weekend(*date)) {
        return None;
    }
    let mut before = 0;
    let mut after = 0;
    for arrival in arrivals {
        let last_month = *arrival - Months::new(1);
        let usual = (0..3)
            .map(|months| on_day(last_month, months, day))
            .min_by_key(|date| (*date - *arrival).num_days().abs())?;
        if is_weekend(usual) {
            if *arrival < usual {
                before += 1;
            } else {
                after += 1;
            }
        }
    }
    match (before, after) {
        (0, 0) => None,
        (b, a) if b >= a => Some(WeekendShift::FridayBefore),
        _ => Some(WeekendShift::MondayAfter),
    }
}

fn is_weekend(date: NaiveDate) -> bool {
    matches!(date.weekday(), Weekday::Sat | Weekday::Sun)
}

/// `day` in the month `months` after `date`'s, or that month's last day.
pub(super) fn on_day(date: NaiveDate, months: u32, day: u32) -> NaiveDate {
    let first = date.with_day(1).expect("every month has a 1st") + Months::new(months);
    let last = first + Months::new(1) - Days::new(1);
    first
        .with_day(day.min(last.day()))
        .expect("inside the month")
}

/// A payer who looks like a salary, for the user to confirm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub payer: Payer,
    pub amount_minor: i64,
    /// Its last arrivals, newest first.
    pub arrivals: Vec<(Uuid, NaiveDate)>,
}

/// The credit that recurs once a month, from one payer, at a similar amount,
/// around the same day: the largest one, if there is any. `declined` are the
/// payers ([`Payer::key`]) the user said no to. What an employer loads on a meal
/// card comes as regularly, but no month begins with it.
pub fn suggest(all: &[Tx], today: NaiveDate, declined: &[String]) -> Option<Suggestion> {
    let mut payers: Vec<(String, Vec<&Tx>)> = Vec::new();
    for tx in credits(all).filter(|tx| !tx.on_meal_card) {
        let Some(key) = tx.payer.key() else { continue };
        if declined.contains(&key) {
            continue;
        }
        match payers.iter_mut().find(|(known, _)| *known == key) {
            Some((_, txs)) => txs.push(tx),
            None => payers.push((key, vec![tx])),
        }
    }
    payers
        .into_iter()
        .filter_map(|(_, txs)| {
            let latest = txs.iter().max_by_key(|t| (t.booked_on, t.id))?;
            let chain = monthly_chain(latest, &txs);
            let oldest = chain.last()?.booked_on;
            let similar = txs
                .iter()
                .filter(|t| t.booked_on >= oldest)
                .filter(|t| within(t.amount_minor, latest.amount_minor, TOLERANCE_PCT))
                .count();
            // Once a month: a payer with more credits in between is not a salary.
            let monthly = chain.len() >= SUGGEST_ARRIVALS && similar <= chain.len() + 1;
            let current = latest.booked_on + Days::new(45) >= today;
            (monthly && current).then(|| Suggestion {
                payer: latest.payer.kept(),
                amount_minor: latest.amount_minor,
                arrivals: chain
                    .iter()
                    .take(SUGGEST_ARRIVALS)
                    .map(|t| (t.id, t.booked_on))
                    .collect(),
            })
        })
        .max_by_key(|s| s.amount_minor)
}

/// `last` and, month by month before it, the credits of the same payer at a
/// similar amount around the same day. Newest first.
fn monthly_chain<'a>(last: &'a Tx, from_payer: &[&'a Tx]) -> Vec<&'a Tx> {
    let mut chain = vec![last];
    loop {
        let newest = chain[chain.len() - 1];
        let before = from_payer
            .iter()
            .filter(|t| within(t.amount_minor, newest.amount_minor, TOLERANCE_PCT))
            .map(|t| ((newest.booked_on - t.booked_on).num_days(), *t))
            .filter(|(gap, _)| (25..=36).contains(gap))
            .min_by_key(|(gap, t)| ((gap - 30).abs(), t.id));
        match before {
            Some((_, tx)) => chain.push(tx),
            None => return chain,
        }
    }
}

fn credits(all: &[Tx]) -> impl Iterator<Item = &Tx> {
    all.iter().filter(|tx| is_credit(tx))
}

fn is_credit(tx: &Tx) -> bool {
    tx.flow == Flow::Income && tx.amount_minor > 0
}

pub(super) fn within(amount: i64, expected: i64, tolerance_pct: u32) -> bool {
    let away = i128::from(amount) - i128::from(expected);
    away.abs() * 100 <= i128::from(expected.abs()) * i128::from(tolerance_pct)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::month::testing::{CURRENT_ACCOUNT, credit, d, unnamed};

    const SALARY: i64 = 245_000;

    fn salary(dates: &[&str]) -> Vec<Tx> {
        dates
            .iter()
            .map(|on| credit("Northwind Ltd", on, SALARY))
            .collect()
    }

    fn confirmed(all: &[Tx]) -> MainIncome {
        MainIncome::confirm(all.last().unwrap(), all).unwrap()
    }

    fn dates(txs: &[&Tx]) -> Vec<NaiveDate> {
        txs.iter().map(|t| t.booked_on).collect()
    }

    // Spec 04, "Marking the main income".

    #[test]
    fn a_monthly_credit_from_one_payer_is_suggested() {
        let mut all = salary(&["2026-10-01", "2026-11-02", "2026-12-02"]);
        all.push(credit("Marketplace", "2026-12-09", 4_500));
        let found = suggest(&all, d("2026-12-18"), &[]).unwrap();
        assert_eq!(found.payer.name.as_deref(), Some("Northwind Ltd"));
        assert_eq!(found.amount_minor, SALARY);
        let on: Vec<_> = found.arrivals.iter().map(|(_, on)| *on).collect();
        assert_eq!(on, [d("2026-12-02"), d("2026-11-02"), d("2026-10-01")]);
    }

    #[test]
    fn nothing_is_suggested_without_a_monthly_rhythm_or_a_similar_amount() {
        let today = d("2026-12-18");
        assert_eq!(
            suggest(&salary(&["2026-11-02", "2026-12-02"]), today, &[]),
            None
        );
        let weekly: Vec<Tx> = (0..12)
            .map(|week| {
                let on = d("2026-09-18") + Days::new(week * 7);
                credit("Weekly", &on.to_string(), 50_000)
            })
            .collect();
        assert_eq!(suggest(&weekly, today, &[]), None);
        let uneven = [
            credit("Client", "2026-10-01", 20_000),
            credit("Client", "2026-11-01", 90_000),
            credit("Client", "2026-12-01", 45_000),
        ];
        assert_eq!(suggest(&uneven, today, &[]), None);
        // One that stopped months ago is not a salary any more.
        let old = salary(&["2026-06-01", "2026-07-01", "2026-08-01"]);
        assert_eq!(suggest(&old, today, &[]), None);
    }

    #[test]
    fn the_largest_is_suggested_and_a_declined_payer_is_not() {
        let mut all = salary(&["2026-10-01", "2026-11-02", "2026-12-02"]);
        for on in ["2026-10-05", "2026-11-05", "2026-12-05"] {
            all.push(credit("Tenant", on, 60_000));
        }
        let today = d("2026-12-18");
        let first = suggest(&all, today, &[]).unwrap();
        assert_eq!(first.payer.name.as_deref(), Some("Northwind Ltd"));
        let declined = [first.payer.key().unwrap()];
        let second = suggest(&all, today, &declined).unwrap();
        assert_eq!(second.payer.name.as_deref(), Some("Tenant"));
    }

    #[test]
    fn a_meal_card_top_up_is_not_suggested_but_can_be_confirmed() {
        let mut all = salary(&["2026-10-27", "2026-11-27", "2026-12-28"]);
        for tx in &mut all {
            tx.on_meal_card = true;
        }
        let today = d("2026-12-30");
        assert_eq!(suggest(&all, today, &[]), None);
        assert!(MainIncome::confirm(&all[2], &all).is_ok());
    }

    #[test]
    fn confirming_one_arrival_makes_the_source() {
        let all = salary(&["2026-09-27", "2026-10-28", "2026-11-27"]);
        let source = confirmed(&all);
        assert_eq!(source.payer.name.as_deref(), Some("Northwind Ltd"));
        assert_eq!(source.expected_minor, SALARY);
        assert_eq!(source.tolerance_pct, 25);
        assert_eq!((source.expected_day, source.window_days), (27, 1));
    }

    #[test]
    fn money_out_or_from_nobody_is_not_a_salary() {
        let mut tx = credit("Northwind Ltd", "2026-11-27", -100);
        assert_eq!(MainIncome::confirm(&tx, &[]), Err(NotASalary::NotIncome));
        tx = credit("  ", "2026-11-27", SALARY);
        assert_eq!(MainIncome::confirm(&tx, &[]), Err(NotASalary::NoPayer));
    }

    // A salary the bank names no payer for.

    const WAGES: &str = "PAGAMENTO DE VENCIMENTO";

    fn wages(on: &str, amount_minor: i64) -> Tx {
        // The reference changes every month.
        let reference = on.replace('-', "");
        unnamed(
            &format!("Pagamento de  vencimento {reference}"),
            on,
            amount_minor,
        )
    }

    #[test]
    fn a_description_is_kept_without_what_changes_every_month() {
        assert_eq!(
            description_key("Pagamento de vencimento 20261128/0042 #3").as_deref(),
            Some(WAGES)
        );
        assert_eq!(
            description_key("  PAGAMENTO   DE VENCIMENTO  ").as_deref(),
            Some(WAGES)
        );
        assert_eq!(description_key("20261128 / 0042"), None);
        assert_eq!(description_key(""), None);
    }

    #[test]
    fn a_credit_without_a_payer_is_confirmed_by_its_description() {
        let all = [
            wages("2026-09-28", SALARY),
            wages("2026-10-28", SALARY),
            wages("2026-11-27", SALARY),
        ];
        let source = confirmed(&all);
        assert_eq!(
            source.payer.described(),
            Some((WAGES.to_owned(), CURRENT_ACCOUNT))
        );
        assert_eq!(
            (source.payer.name.as_ref(), source.payer.iban.as_ref()),
            (None, None)
        );
        assert_eq!(source.expected_minor, SALARY);
        assert_eq!(source.expected_day, 28);
        assert_eq!(source.arrivals(&all).len(), 3);
    }

    #[test]
    fn the_next_month_is_recognised_by_the_description_on_the_same_account() {
        let mut all = vec![wages("2026-10-28", SALARY), wages("2026-11-27", SALARY)];
        let source = confirmed(&all);
        all.push(wages("2026-12-28", SALARY + 3_000));
        // Far from the salary: a bonus, a correction.
        all.push(wages("2026-12-15", SALARY / 5));
        // The same words on another account, and a payer who is named.
        let mut elsewhere = wages("2026-12-29", SALARY);
        elsewhere.payer.account = Some(Uuid::from_u128(0xb0b));
        all.push(elsewhere);
        let mut named = wages("2026-12-30", SALARY);
        named.payer.name = Some("Northwind Ltd".to_owned());
        all.push(named);
        assert_eq!(
            dates(&source.starts(&all)),
            [d("2026-10-28"), d("2026-11-27"), d("2026-12-28")]
        );
        assert_eq!(source.arrivals(&all).len(), 3);
    }

    #[test]
    fn a_monthly_credit_without_a_payer_is_suggested() {
        let all = [
            wages("2026-10-28", SALARY),
            wages("2026-11-27", SALARY),
            wages("2026-12-28", SALARY),
        ];
        let today = d("2026-12-29");
        let found = suggest(&all, today, &[]).unwrap();
        assert_eq!(
            found.payer.described(),
            Some((WAGES.to_owned(), CURRENT_ACCOUNT))
        );
        assert_eq!(found.arrivals.len(), 3);
        // Declined, it is not suggested again.
        let declined = [found.payer.key().unwrap()];
        assert_eq!(all[0].payer.key(), found.payer.key());
        assert_eq!(suggest(&all, today, &declined), None);
    }

    // "Detecting each arrival".

    #[test]
    fn an_arrival_matches_the_payer_by_name_or_iban() {
        let by = |name: &str, iban: &str| Payer {
            name: (!name.is_empty()).then(|| name.to_owned()),
            iban: (!iban.is_empty()).then(|| iban.to_owned()),
            ..Payer::default()
        };
        let source = by("Northwind Ltd", "XX00 1111");
        assert!(source.is(&by("NORTHWIND  LTD.", "")));
        assert!(source.is(&by("Northwind Holding", "xx001111")));
        assert!(!source.is(&by("Southwind Ltd", "XX002222")));
        assert!(!by("", "").is(&by("", "")));
    }

    #[test]
    fn an_arrival_is_within_a_quarter_of_the_median() {
        let mut all = salary(&["2026-08-27", "2026-09-27", "2026-10-28", "2026-11-27"]);
        let source = confirmed(&all);
        all.push(credit("Northwind Ltd", "2026-12-27", SALARY * 125 / 100));
        assert_eq!(source.arrivals(&all).len(), 5);
        all.push(credit("Northwind Ltd", "2027-01-27", SALARY * 126 / 100));
        assert_eq!(source.arrivals(&all).len(), 5);
        // An expense refund from the employer is not the salary.
        all.push(credit("Northwind Ltd", "2026-11-30", 8_000));
        assert_eq!(source.arrivals(&all).len(), 5);
    }

    #[test]
    fn detection_follows_raises_over_the_whole_history() {
        // 3 % more every month for three years: far beyond ±25 % in all.
        let mut amount = 100_000;
        let mut all = Vec::new();
        for month in 0..36 {
            let on = on_day(d("2024-01-27"), month, 27);
            all.push(credit("Northwind Ltd", &on.to_string(), amount));
            amount = amount * 103 / 100;
        }
        for confirmed_at in [0, 18, 35] {
            let source = MainIncome::confirm(&all[confirmed_at], &all).unwrap();
            assert_eq!(source.starts(&all).len(), 36, "confirmed at {confirmed_at}");
        }
    }

    #[test]
    fn a_second_match_in_the_period_starts_nothing() {
        let mut all = salary(&["2026-09-27", "2026-10-28", "2026-11-27"]);
        let source = confirmed(&all);
        all.push(credit("Northwind Ltd", "2026-12-11", SALARY));
        assert_eq!(source.arrivals(&all).len(), 4);
        assert_eq!(source.starts(&all).len(), 3);
        // A salary paid a week early, before Christmas, does start one.
        all.push(credit("Northwind Ltd", "2026-12-20", SALARY));
        let starts = source.starts(&all);
        assert_eq!(starts.last().unwrap().booked_on, d("2026-12-20"));
        assert_eq!(starts.len(), 4);
    }

    #[test]
    fn transfers_are_never_the_salary() {
        let mut all = salary(&["2026-09-27", "2026-10-28", "2026-11-27"]);
        let source = confirmed(&all);
        all[1].flow = Flow::Transfer;
        assert_eq!(
            dates(&source.starts(&all)),
            [d("2026-09-27"), d("2026-11-27")]
        );
    }

    // "Expected next start".

    #[test]
    fn the_next_is_expected_on_the_median_day() {
        // The mockup's history: 27, 28, 27, 26, 27, 27 of their months. Two of
        // them were booked on a weekend, so a weekend moves nothing.
        let history = [
            "2026-06-27",
            "2026-07-28",
            "2026-08-27",
            "2026-09-26",
            "2026-10-27",
            "2026-11-27",
        ]
        .map(d);
        let rhythm = Rhythm::of(&history).unwrap();
        assert_eq!(
            (rhythm.day, rhythm.window_days, rhythm.weekend),
            (27, 1, None)
        );
        let expected = rhythm.expected_after(d("2026-11-27"));
        assert_eq!(expected.on, d("2026-12-27"));
        assert_eq!(
            (expected.from, expected.to),
            (d("2026-12-26"), d("2026-12-28"))
        );
    }

    #[test]
    fn only_the_last_six_arrivals_count() {
        let mut history = vec![d("2026-01-05"), d("2026-02-05"), d("2026-03-05")];
        history.extend((4..10).map(|m| NaiveDate::from_ymd_opt(2026, m, 20).unwrap()));
        assert_eq!(Rhythm::of(&history).unwrap().day, 20);
    }

    #[test]
    fn days_around_the_end_of_the_month_are_neighbours() {
        let history = ["2026-07-31", "2026-09-01", "2026-09-30", "2026-10-30"].map(d);
        let rhythm = Rhythm::of(&history).unwrap();
        assert!([30, 31].contains(&rhythm.day), "{rhythm:?}");
        // The 31st of a shorter month is its last day.
        let last = Rhythm {
            day: 31,
            window_days: 1,
            weekend: None,
        };
        assert_eq!(last.next_after(d("2027-01-31")), d("2027-02-28"));
    }

    #[test]
    fn weekends_move_it_only_when_the_history_shows_it() {
        // Paid on the 25th; 25 Jul and 25 Oct 2026 were a Saturday and a Sunday.
        let friday = [
            "2026-07-24",
            "2026-08-25",
            "2026-09-25",
            "2026-10-23",
            "2026-11-25",
        ]
        .map(d);
        let rhythm = Rhythm::of(&friday).unwrap();
        assert_eq!(
            (rhythm.day, rhythm.weekend),
            (25, Some(WeekendShift::FridayBefore))
        );
        // 25 Apr 2027 is a Sunday.
        assert_eq!(rhythm.next_after(d("2027-03-25")), d("2027-04-23"));

        let monday = [
            "2026-07-27",
            "2026-08-25",
            "2026-09-25",
            "2026-10-26",
            "2026-11-25",
        ]
        .map(d);
        let rhythm = Rhythm::of(&monday).unwrap();
        assert_eq!(rhythm.next_after(d("2027-03-25")), d("2027-04-26"));
    }

    // "Late salary".

    #[test]
    fn late_is_three_days_after_the_window() {
        let expected = Expected {
            on: d("2026-12-27"),
            from: d("2026-12-26"),
            to: d("2026-12-28"),
        };
        assert!(!expected.is_late(d("2026-12-30")));
        assert!(expected.is_late(d("2026-12-31")));
    }
}

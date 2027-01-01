//! Payments that repeat and are in no plan item (spec 01, "Suggested plan
//! items"): what Review offers to add to the plan.

use std::collections::HashSet;

use chrono::{Datelike, Days, Months, NaiveDate};
use uuid::Uuid;

use super::plan::PlanItemType;
use super::rhythm::{Pace, Rhythm};
use super::salary::{TOLERANCE_PCT, within};
use super::{Ledger, Tx};
use crate::flow::Flow;

/// Payments it takes to see a rhythm…
const PAYMENTS: usize = 3;
/// …and to see one that comes every year.
const YEARLY_PAYMENTS: usize = 2;
const YEAR: u32 = 12;
/// How far apart, around the same day of the calendar, the payments may be.
const DRIFT_DAYS: i64 = 7;
const YEARLY_DRIFT_DAYS: i64 = 21;
/// How far from whole weeks a gap may be for the weeks to be exact.
const WEEK_DRIFT_DAYS: i64 = 1;
/// The shortest gap: what is bought more often is no plan item of its own.
const SHORTEST_DAYS: i64 = 6;

/// Payments to one payee that repeat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recurring {
    /// Whom they are to, as [`super::salary::Payer::key`] has it.
    pub payer_key: String,
    /// The newest first.
    pub payments: Vec<Uuid>,
    /// Of the newest one: prices go up.
    pub amount_minor: i64,
    /// `None` when they come every month.
    pub rhythm: Option<Rhythm>,
    /// Of what comes every month.
    pub due_day: Option<u32>,
    /// The first and the last day the next one is expected on.
    pub next: (NaiveDate, NaiveDate),
}

/// How the newest payments of a payee repeat: how many of them do, and what
/// follows from it.
struct Found {
    count: usize,
    rhythm: Option<Rhythm>,
    due_day: Option<u32>,
    next: (NaiveDate, NaiveDate),
}

impl Ledger {
    /// What repeats and is in no plan item, the newest payment first. `declined`
    /// are the payees the user said are no plan item.
    pub fn recurring(&self, declined: &HashSet<String>) -> Vec<Recurring> {
        let mut payees: Vec<(String, Vec<&Tx>)> = Vec::new();
        for tx in &self.txs {
            let paid = tx.flow == Flow::Expense
                && tx.amount_minor < 0
                && tx.booked_on <= self.today
                && !self.instalments.contains(&tx.id);
            let Some(key) = tx.payer.key().filter(|key| paid && !declined.contains(key)) else {
                continue;
            };
            match payees.iter_mut().find(|(known, _)| *known == key) {
                Some((_, txs)) => txs.push(tx),
                None => payees.push((key, vec![tx])),
            }
        }
        let mut found: Vec<(NaiveDate, Recurring)> = payees
            .into_iter()
            .filter_map(|(key, txs)| repeats(key, txs, self.today))
            .collect();
        found.sort_by(|(a, one), (b, other)| (b, &one.payments).cmp(&(a, &other.payments)));
        found.into_iter().map(|(_, one)| one).collect()
    }
}

fn repeats(
    payer_key: String,
    mut txs: Vec<&Tx>,
    today: NaiveDate,
) -> Option<(NaiveDate, Recurring)> {
    txs.sort_by_key(|tx| std::cmp::Reverse((tx.booked_on, tx.id)));
    let newest = *txs.first()?;
    // One in a row that isn't like the newest ends it: a shop where everything
    // is bought repeats nothing.
    let alike: Vec<&Tx> = txs
        .into_iter()
        .take_while(|tx| within(tx.amount_minor, newest.amount_minor, TOLERANCE_PCT))
        .collect();
    let days: Vec<NaiveDate> = alike.iter().map(|tx| tx.booked_on).collect();
    let found = rhythm_of(&days)?;
    let payments = &alike[..found.count];
    // As if the next one were today: it stopped.
    let longest = gaps(&days[..found.count]).max()?;
    let stopped = !alike_gaps(longest, (today - newest.booked_on).num_days());
    if stopped || payments.iter().any(|tx| tx.plan_item.is_some()) {
        return None;
    }
    let suggestion = Recurring {
        payer_key,
        payments: payments.iter().map(|tx| tx.id).collect(),
        amount_minor: -newest.amount_minor,
        rhythm: found.rhythm,
        due_day: found.due_day,
        next: found.next,
    };
    Some((newest.booked_on, suggestion))
}

/// Days from each payment to the one before it, of days from the newest on.
fn gaps(days: &[NaiveDate]) -> impl Iterator<Item = i64> {
    days.windows(2).map(|two| (two[0] - two[1]).num_days())
}

/// Whether the longest gap is at most one and a half times the shortest.
fn alike_gaps(shortest: i64, longest: i64) -> bool {
    longest * 2 <= shortest * 3
}

/// The rhythm of payments on these days, the newest first. Of the calendar and of
/// whole weeks, the one that explains more of them; else, about so many weeks.
fn rhythm_of(days: &[NaiveDate]) -> Option<Found> {
    let calendar = in_months(days);
    let weeks = in_weeks(days);
    match (calendar, weeks) {
        (Some(calendar), Some(weeks)) if weeks.count > calendar.count => Some(weeks),
        (Some(calendar), _) => Some(calendar),
        (None, weeks) => weeks.or_else(|| about_weeks(days)),
    }
}

/// What a pace makes of an item, until the user changes it.
fn rhythm(pace: Pace, on: NaiveDate) -> Option<Rhythm> {
    Some(Rhythm {
        pace,
        on,
        spread: pace.spreads(PlanItemType::Fixed),
    })
}

/// Around the same day every so many months.
fn in_months(days: &[NaiveDate]) -> Option<Found> {
    let first = gaps(days).next()?;
    let (every, drift, needed) = if (first - 365).abs() <= YEARLY_DRIFT_DAYS {
        (YEAR, YEARLY_DRIFT_DAYS, YEARLY_PAYMENTS)
    } else {
        // A month is 30.44 days.
        let every = u32::try_from((first * 100 + 1522) / 3044).ok()?;
        (every, DRIFT_DAYS, PAYMENTS)
    };
    if !(1..=YEAR).contains(&every) {
        return None;
    }
    // How many days after the calendar's one each payment is, counting back from
    // the newest.
    let mut off: Vec<(i64, usize)> = Vec::new();
    for (at, day) in days.iter().enumerate() {
        let back = Months::new(every.checked_mul(u32::try_from(at).ok()?)?);
        let away = (*day - days[0].checked_sub_months(back)?).num_days();
        let all = off.iter().map(|(days, _)| *days).chain([away]);
        let (least, most) = all.fold((away, away), |(a, b), one| (a.min(one), b.max(one)));
        if most - least > drift {
            break;
        }
        off.push((away, at));
    }
    let count = off.len();
    if count < needed {
        return None;
    }
    // The payment in the middle is on the usual day; of two, the early one, as
    // paying late is likelier.
    off.sort_unstable();
    let (_, usual) = off[(count - 1) / 2];
    let ahead = Months::new(every.checked_mul(u32::try_from(usual + 1).ok()?)?);
    let next = days[usual].checked_add_months(ahead)?;
    let monthly = every == 1;
    Some(Found {
        count,
        rhythm: if monthly {
            None
        } else {
            rhythm(Pace::Months(every), next)
        },
        due_day: monthly.then(|| days[usual].day()),
        next: (next, next),
    })
}

/// Every so many weeks, to the day.
fn in_weeks(days: &[NaiveDate]) -> Option<Found> {
    let every = (gaps(days).next()? + 3) / 7;
    let exact = |gap: &i64| (gap - every * 7).abs() <= WEEK_DRIFT_DAYS;
    let count = gaps(days).take_while(exact).count() + 1;
    let pace = Pace::Weeks(u32::try_from(every).ok()?);
    if count < PAYMENTS || !pace.is_valid() {
        return None;
    }
    let next = days[0].checked_add_days(Days::new(u64::try_from(every * 7).ok()?))?;
    Some(Found {
        count,
        rhythm: rhythm(pace, next),
        due_day: None,
        next: (next, next),
    })
}

/// Between so many and so many weeks.
fn about_weeks(days: &[NaiveDate]) -> Option<Found> {
    let (mut shortest, mut longest) = (i64::MAX, 0);
    let mut count = 1;
    for gap in gaps(days) {
        let (least, most) = (shortest.min(gap), longest.max(gap));
        if least < SHORTEST_DAYS || !alike_gaps(least, most) {
            break;
        }
        (shortest, longest) = (least, most);
        count += 1;
    }
    if count < PAYMENTS {
        return None;
    }
    let from = u32::try_from(shortest / 7).ok()?.max(1);
    let to = u32::try_from((longest + 6) / 7).ok()?.max(from + 1);
    let pace = Pace::AboutWeeks(from, to);
    if !pace.is_valid() {
        return None;
    }
    let after = |weeks: u32| days[0].checked_add_days(Days::new(u64::from(weeks) * 7));
    Some(Found {
        count,
        rhythm: rhythm(pace, days[0]),
        due_day: None,
        next: (after(from)?, after(to)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::month::salary::Payer;
    use crate::month::testing::{credit, d, expense, item_id, unnamed};

    fn paid(to: &str, on: &str, minor: i64) -> Tx {
        Tx {
            payer: Payer {
                name: Some(to.to_owned()),
                ..Payer::default()
            },
            ..expense(on, minor)
        }
    }

    fn all(to: &str, payments: &[(&str, i64)]) -> Vec<Tx> {
        payments
            .iter()
            .map(|(on, minor)| paid(to, on, *minor))
            .collect()
    }

    fn of(today: &str, txs: Vec<Tx>) -> Vec<Recurring> {
        let mut ledger = Ledger::new(d(today));
        ledger.txs = txs;
        ledger.recurring(&HashSet::new())
    }

    /// What is found of payments of the same amount.
    fn on(today: &str, days: &[&str]) -> Option<Recurring> {
        let payments: Vec<(&str, i64)> = days.iter().map(|day| (*day, 1_000)).collect();
        of(today, all("A payee", &payments)).pop()
    }

    fn pace(found: &Recurring) -> Option<Pace> {
        found.rhythm.map(|rhythm| rhythm.pace)
    }

    const BARBER: [(&str, i64); 4] = [
        ("2026-07-17", 2_000),
        ("2026-09-04", 2_000),
        ("2026-10-30", 2_200),
        ("2026-12-16", 2_200),
    ];

    #[test]
    fn the_barber_of_the_design_comes_about_every_6_to_8_weeks() {
        let txs = all("Neighbourhood barber", &BARBER);
        let newest: Vec<Uuid> = txs.iter().rev().map(|tx| tx.id).collect();
        let found = of("2026-12-18", txs);
        assert_eq!(
            found,
            [Recurring {
                payer_key: "neighbourhood barber".to_owned(),
                payments: newest,
                amount_minor: 2_200,
                rhythm: Some(Rhythm {
                    pace: Pace::AboutWeeks(6, 8),
                    on: d("2026-12-16"),
                    spread: false,
                }),
                due_day: None,
                next: (d("2027-01-27"), d("2027-02-10")),
            }]
        );
    }

    #[test]
    fn the_domain_of_the_design_comes_every_year_on_its_first_day() {
        let txs = all(
            "Web registry",
            &[("2025-03-14", 1_400), ("2026-04-02", 1_500)],
        );
        let found = of("2026-12-18", txs).pop().unwrap();
        assert_eq!(found.amount_minor, 1_500);
        assert_eq!(
            found.rhythm,
            Some(Rhythm {
                pace: Pace::Months(12),
                on: d("2027-03-14"),
                spread: true,
            })
        );
        assert_eq!(found.next, (d("2027-03-14"), d("2027-03-14")));
    }

    #[test]
    fn two_payments_are_enough_only_a_year_apart() {
        assert!(on("2026-12-18", &["2026-10-30", "2026-12-16"]).is_none());
        assert!(on("2026-12-18", &["2026-06-16", "2026-12-16"]).is_none());
        // 11 months and 13 months are no year.
        assert!(on("2026-12-18", &["2026-01-16", "2026-12-16"]).is_none());
        assert!(on("2026-12-18", &["2025-11-16", "2026-12-16"]).is_none());
        assert!(on("2026-12-18", &["2025-12-16"]).is_none());
        assert!(on("2026-12-18", &["2025-12-16", "2026-12-16"]).is_some());
    }

    #[test]
    fn what_comes_every_month_has_a_day_and_no_rhythm() {
        // The 5th, and the Monday after it when it is a weekend.
        let days = ["2026-09-07", "2026-10-05", "2026-11-05", "2026-12-07"];
        let found = on("2026-12-18", &days).unwrap();
        assert_eq!(found.rhythm, None);
        assert_eq!(found.due_day, Some(5));
        assert_eq!(found.next, (d("2027-01-05"), d("2027-01-05")));
        assert_eq!(found.payments.len(), 4);
    }

    #[test]
    fn the_last_day_of_a_month_stays_the_last() {
        let found = on("2027-03-01", &["2026-12-31", "2027-01-31", "2027-02-28"]).unwrap();
        assert_eq!(found.due_day, Some(31));
        assert_eq!(found.next.0, d("2027-03-31"));
    }

    #[test]
    fn months_and_weeks_are_told_apart() {
        let quarter = ["2026-03-10", "2026-06-10", "2026-09-10", "2026-12-10"];
        assert_eq!(
            pace(&on("2026-12-18", &quarter).unwrap()),
            Some(Pace::Months(3))
        );
        // Four weeks to the day walk away from the day of the month.
        let four = [
            "2026-08-26",
            "2026-09-23",
            "2026-10-21",
            "2026-11-18",
            "2026-12-16",
        ];
        let found = on("2026-12-18", &four).unwrap();
        assert_eq!(pace(&found), Some(Pace::Weeks(4)));
        assert_eq!(found.rhythm.unwrap().on, d("2027-01-13"));
        let two = ["2026-11-18", "2026-12-02", "2026-12-16"];
        assert_eq!(pace(&on("2026-12-18", &two).unwrap()), Some(Pace::Weeks(2)));
    }

    #[test]
    fn gaps_may_differ_by_half() {
        // 40 and 60 days, then 40 and 61.
        let fits = ["2026-09-07", "2026-11-06", "2026-12-16"];
        assert_eq!(
            pace(&on("2026-12-18", &fits).unwrap()),
            Some(Pace::AboutWeeks(5, 9))
        );
        assert!(on("2026-12-18", &["2026-09-06", "2026-11-06", "2026-12-16"]).is_none());
        // Every few days is how one shops.
        assert!(on("2026-12-18", &["2026-12-08", "2026-12-12", "2026-12-16"]).is_none());
        assert!(on("2026-12-18", &["2026-12-16", "2026-12-16", "2026-12-16"]).is_none());
    }

    #[test]
    fn only_the_newest_ones_that_are_regular_count() {
        let mut payments = vec![("2026-01-02", 2_000)];
        payments.extend(BARBER);
        let found = of("2026-12-18", all("Barber", &payments)).pop().unwrap();
        assert_eq!(found.payments.len(), 4);
    }

    #[test]
    fn amounts_are_within_a_quarter_of_the_newest() {
        let with = |minor| {
            let payments = [
                ("2026-09-04", 1_000),
                ("2026-10-25", minor),
                ("2026-12-16", 1_000),
            ];
            of("2026-12-18", all("A payee", &payments)).len()
        };
        assert_eq!(with(1_250), 1);
        assert_eq!(with(750), 1);
        assert_eq!(with(1_251), 0);
        assert_eq!(with(749), 0);
    }

    #[test]
    fn what_stopped_is_not_suggested() {
        let days = ["2026-08-05", "2026-09-05", "2026-10-05"];
        assert!(on("2026-11-20", &days).is_some());
        assert!(on("2026-11-21", &days).is_none());
    }

    #[test]
    fn what_is_in_the_plan_or_declined_is_not_suggested() {
        let mut ledger = Ledger::new(d("2026-12-18"));
        ledger.txs = all("Barber", &BARBER);
        assert_eq!(ledger.recurring(&HashSet::from(["barber".to_owned()])), []);
        ledger.txs[1].plan_item = Some(item_id("Barber"));
        assert_eq!(ledger.recurring(&HashSet::new()), []);
    }

    #[test]
    fn only_spending_that_is_no_instalment_counts() {
        let change = |change: fn(&mut Tx)| {
            let mut txs = all("Barber", &BARBER);
            txs.iter_mut().for_each(change);
            of("2026-12-18", txs).len()
        };
        assert_eq!(change(|_| {}), 1);
        assert_eq!(change(|tx| tx.flow = Flow::Transfer), 0);
        assert_eq!(change(|tx| tx.flow = Flow::Ignored), 0);
        assert_eq!(change(|tx| tx.amount_minor = -tx.amount_minor), 0);
        let salary = ["2026-10-28", "2026-11-28", "2026-12-28"];
        let salary = salary.map(|on| credit("Northwind Ltd", on, 245_000));
        assert_eq!(of("2026-12-29", salary.to_vec()), []);

        let mut ledger = Ledger::new(d("2026-12-18"));
        ledger.txs = all("Barber", &BARBER);
        ledger.instalments = ledger.txs.iter().map(|tx| tx.id).collect();
        assert_eq!(ledger.recurring(&HashSet::new()), []);
    }

    #[test]
    fn the_description_stands_for_a_payee_without_a_name() {
        let days = ["2026-10-05", "2026-11-05", "2026-12-05"];
        let txs = days.map(|on| Tx {
            flow: Flow::Expense,
            ..unnamed(&format!("DD GYM REF {on}"), on, -3_500)
        });
        let found = of("2026-12-18", txs.to_vec());
        assert_eq!(found.len(), 1);
        assert!(found[0].payer_key.ends_with(" DD GYM REF"));
        // Different payees are never one.
        let mut txs = all("A", &BARBER[..2]);
        txs.extend(all("B", &BARBER[2..]));
        assert_eq!(of("2026-12-18", txs), []);
    }

    #[test]
    fn the_newest_goes_first() {
        let mut txs = all("Barber", &BARBER);
        txs.extend(all(
            "Gym",
            &[
                ("2026-10-17", 900),
                ("2026-11-17", 900),
                ("2026-12-17", 900),
            ],
        ));
        let keys: Vec<String> = of("2026-12-18", txs)
            .into_iter()
            .map(|one| one.payer_key)
            .collect();
        assert_eq!(keys, ["gym", "barber"]);
    }
}

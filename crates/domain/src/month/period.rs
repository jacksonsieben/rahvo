//! Periods (spec 04, "Periods follow the main income"): from one arrival of the
//! main income to the day before the next.

use chrono::{Datelike, Days, Months, NaiveDate};

use super::salary::{Expected, HALF_MONTH, RECENT};
use super::{Ledger, day_before, days_between, median};

/// A start the user set, which wins over the detected one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartOverride {
    pub starts_on: NaiveDate,
    /// The detected start it moves. Without it, the nearest one less than half a
    /// month away: a salary found after the user named a date moves nothing.
    pub replaces: Option<NaiveDate>,
}

/// What ends the open period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// The next period started: this one is closed.
    Closed,
    /// Open, until the main income arrives.
    Salary { expected: Expected, late: bool },
    /// Open, until the calendar month ends.
    CalendarMonth,
}

/// What the next arrival of the main income should look like.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SalaryHabit {
    /// The amounts an arrival may have.
    pub from_minor: i64,
    pub to_minor: i64,
    /// Around this day of the month, 1 to 31.
    pub day: u32,
    /// The last six, oldest first.
    pub arrivals: Vec<NaiveDate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Period {
    pub start: NaiveDate,
    /// The last day: the real one when closed, else the one expected.
    pub end: NaiveDate,
    pub ending: Ending,
    /// The 1st of the calendar month it is named after.
    pub month: NaiveDate,
}

impl Period {
    pub fn is_closed(&self) -> bool {
        self.ending == Ending::Closed
    }

    pub fn is_late(&self) -> bool {
        matches!(self.ending, Ending::Salary { late: true, .. })
    }

    /// Whether `day` falls in it. An open period holds every day after its start.
    pub fn contains(&self, day: NaiveDate) -> bool {
        self.start <= day && (!self.is_closed() || day <= self.end)
    }

    /// Days from the first to the last.
    pub fn len_days(&self) -> i64 {
        days_between(self.start, self.end) + 1
    }

    /// 1 on the first day.
    pub fn day_number(&self, day: NaiveDate) -> i64 {
        days_between(self.start, day) + 1
    }

    /// Days until the money comes, or until the calendar month ends. `None` when
    /// closed, and when the expected day has come and the salary has not: there
    /// is no end date then, and nothing is invented.
    pub fn days_left(&self, today: NaiveDate) -> Option<i64> {
        let until = match self.ending {
            Ending::Closed => return None,
            Ending::Salary { expected, .. } => expected.on,
            Ending::CalendarMonth => self.end,
        };
        Some(days_between(today, until)).filter(|days| *days > 0)
    }

    /// A day in the middle, to file the user's choices under: when a start moves
    /// by a few days, they stay with the same month.
    pub fn anchor(&self) -> NaiveDate {
        self.start + Days::new(u64::try_from(self.len_days() / 2).unwrap_or(0))
    }
}

impl Ledger {
    /// Every period from the first data to today, oldest first. Detection runs
    /// over the whole history, so past months get their real boundaries too.
    pub fn periods(&self) -> Vec<Period> {
        let starts = self.starts();
        let arrivals = self.arrival_dates();
        let ranges: Vec<(NaiveDate, NaiveDate, Ending)> = starts
            .iter()
            .enumerate()
            .map(|(i, &start)| {
                let (end, ending) = match (starts.get(i + 1), &self.main_income) {
                    (Some(next), _) => (day_before(*next), Ending::Closed),
                    (None, Some(source)) => {
                        let expected = source.rhythm(&arrivals).expected_after(start);
                        let late = expected.is_late(self.today);
                        (day_before(expected.on), Ending::Salary { expected, late })
                    }
                    (None, None) => (calendar_end(start), Ending::CalendarMonth),
                };
                (start, end, ending)
            })
            .collect();
        let covered: Vec<(NaiveDate, NaiveDate)> = ranges
            .iter()
            .map(|&(start, end, ending)| match ending {
                Ending::Closed => (start, end),
                _ => (start, end.max(self.today)),
            })
            .collect();
        ranges
            .into_iter()
            .zip(month_names(&covered))
            .map(|((start, end, ending), month)| Period {
                start,
                end,
                ending,
                month,
            })
            .collect()
    }

    /// What the salary usually looks like, to tell the user how it is recognised.
    pub fn salary_habit(&self) -> Option<SalaryHabit> {
        let source = self.main_income.as_ref()?;
        let happened: Vec<_> = self.booked_by(self.today).cloned().collect();
        let starts = source.starts(&happened);
        let recent = &starts[starts.len().saturating_sub(RECENT)..];
        let amounts: Vec<i64> = recent.iter().map(|tx| tx.amount_minor).collect();
        let usual = median(&amounts).unwrap_or(source.expected_minor);
        let away = usual * i64::from(source.tolerance_pct) / 100;
        let arrivals: Vec<NaiveDate> = recent.iter().map(|tx| tx.booked_on).collect();
        Some(SalaryHabit {
            from_minor: usual - away,
            to_minor: usual + away,
            day: source.rhythm(&arrivals).day,
            arrivals,
        })
    }

    /// The days the main income opened a period on, oldest first.
    pub(super) fn arrival_dates(&self) -> Vec<NaiveDate> {
        let Some(source) = &self.main_income else {
            return Vec::new();
        };
        let happened: Vec<_> = self.booked_by(self.today).cloned().collect();
        source
            .starts(&happened)
            .iter()
            .map(|tx| tx.booked_on)
            .collect()
    }

    fn starts(&self) -> Vec<NaiveDate> {
        let mut first_day = self.booked_by(self.today).map(|tx| tx.booked_on).min();
        if first_day.is_none() && !self.plan.is_empty() {
            first_day = Some(self.today);
        }
        let Some(first_day) = first_day else {
            return Vec::new();
        };

        let arrivals = self.arrival_dates();
        let mut starts = match arrivals.first() {
            None => firsts_of_months(first_day, self.today),
            // What came before the first known salary is in calendar months. The
            // last of them runs on to the salary when it would be a stub.
            Some(&salary) if first_day < salary => {
                let last = salary - Days::new(HALF_MONTH);
                let mut starts = firsts_of_months(first_day.min(last), last);
                starts.extend(&arrivals);
                starts
            }
            Some(_) => arrivals,
        };

        for moved in &self.start_overrides {
            let near = moved.replaces.unwrap_or(moved.starts_on);
            let detected = starts
                .iter()
                .enumerate()
                .map(|(i, start)| (days_between(*start, near).unsigned_abs(), i))
                .filter(|(away, _)| *away < HALF_MONTH)
                .min();
            if let Some((_, i)) = detected {
                starts.remove(i);
            }
        }
        starts.extend(
            self.start_overrides
                .iter()
                .map(|moved| moved.starts_on)
                .filter(|start| *start <= self.today),
        );
        starts.sort_unstable();
        starts.dedup();
        // A first start moved forward leaves days before it with no period.
        if starts.first().is_none_or(|start| *start > first_day) {
            starts.insert(0, first_of_month(first_day));
        }
        starts
    }
}

fn first_of_month(date: NaiveDate) -> NaiveDate {
    date.with_day(1).expect("every month has a 1st")
}

fn firsts_of_months(from: NaiveDate, to: NaiveDate) -> Vec<NaiveDate> {
    let first = first_of_month(from);
    (0..)
        .map(|months| first + Months::new(months))
        .take_while(|start| *start <= to)
        .collect()
}

/// The last day of the calendar month `start` opens: its own, or the next one
/// when less than half a month is left of it.
fn calendar_end(start: NaiveDate) -> NaiveDate {
    let soonest = start + Days::new(HALF_MONTH);
    let next = first_of_month(soonest);
    day_before(if next >= soonest {
        next
    } else {
        next + Months::new(1)
    })
}

/// The 1st of the month with the most days in the range; the later one in a tie.
fn mostly_covered(start: NaiveDate, end: NaiveDate) -> NaiveDate {
    firsts_of_months(start, end.max(start))
        .into_iter()
        .max_by_key(|first| days_in(*first, start, end))
        .expect("the range holds at least `start`'s month")
}

/// How many days of the month that starts on `first` are in the range.
fn days_in(first: NaiveDate, start: NaiveDate, end: NaiveDate) -> i64 {
    let last = day_before(first + Months::new(1));
    (days_between(first.max(start), last.min(end)) + 1).max(0)
}

/// Two months this many days apart, or fewer, cover a period about equally.
const ABOUT_EQUAL_DAYS: i64 = 5;

/// The month each period (first and last day, oldest first) is named after: the
/// one it mostly covers. With a salary around the 16th that is nearly a draw,
/// and a day more or less would give two Decembers or skip a February; there,
/// the name that follows the period before wins.
fn month_names(periods: &[(NaiveDate, NaiveDate)]) -> Vec<NaiveDate> {
    let mut names: Vec<NaiveDate> = Vec::with_capacity(periods.len());
    for &(start, end) in periods {
        let most = mostly_covered(start, end);
        let follows = names
            .last()
            .map(|last| *last + Months::new(1))
            .filter(|next| {
                let days = days_in(*next, start, end);
                days > 0 && days_in(most, start, end) - days <= ABOUT_EQUAL_DAYS
            });
        names.push(follows.unwrap_or(most));
        if let Some(renamed) = make_room(&names, periods) {
            names = renamed;
        }
    }
    names
}

/// When the salary moves to an earlier day, the last name may be taken already:
/// the periods before it then move a month back, as far as needed. `None` when
/// the last name is free, or when one of them has no day in the month before
/// (two periods inside one month do share its name).
fn make_room(names: &[NaiveDate], periods: &[(NaiveDate, NaiveDate)]) -> Option<Vec<NaiveDate>> {
    let mut names = names.to_vec();
    let mut moved = false;
    for i in (1..names.len()).rev() {
        if names[i - 1] < names[i] {
            break;
        }
        let before = names[i] - Months::new(1);
        let (start, end) = periods[i - 1];
        if days_in(before, start, end) == 0 {
            return None;
        }
        names[i - 1] = before;
        moved = true;
    }
    moved.then_some(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::month::salary::MainIncome;
    use crate::month::testing::{credit, d, expense, normal};

    fn ranges(ledger: &Ledger) -> Vec<(String, String)> {
        ledger
            .periods()
            .iter()
            .map(|p| (p.start.to_string(), p.end.to_string()))
            .collect()
    }

    fn range(start: &str, end: &str) -> (String, String) {
        (start.to_owned(), end.to_owned())
    }

    #[test]
    fn the_salary_says_how_it_is_recognised() {
        let habit = normal().salary_habit().unwrap();
        assert_eq!((habit.from_minor, habit.to_minor), (183_750, 306_250));
        assert_eq!(habit.arrivals, [d("2026-10-28"), d("2026-11-27")]);
        assert_eq!(Ledger::new(d("2026-12-18")).salary_habit(), None);
    }

    fn paid_on(today: &str, arrivals: &[&str]) -> Ledger {
        let mut ledger = Ledger::new(d(today));
        ledger.txs = arrivals
            .iter()
            .map(|on| credit("Northwind Ltd", on, 245_000))
            .collect();
        let last = ledger.txs.last().unwrap();
        ledger.main_income = Some(MainIncome::confirm(last, &ledger.txs).unwrap());
        ledger
    }

    #[test]
    fn a_period_goes_from_one_salary_to_the_day_before_the_next() {
        let periods = normal().periods();
        let [november, december] = periods.as_slice() else {
            panic!("{periods:?}")
        };
        assert_eq!(
            (november.start, november.end),
            (d("2026-10-28"), d("2026-11-26"))
        );
        assert!(november.is_closed());
        assert_eq!(
            (december.start, december.end),
            (d("2026-11-27"), d("2026-12-26"))
        );
        assert!(!december.is_closed());
        assert_eq!(
            (december.day_number(d("2026-12-18")), december.len_days()),
            (22, 30)
        );
        assert_eq!(december.days_left(d("2026-12-18")), Some(9));
    }

    #[test]
    fn it_is_named_after_the_month_it_mostly_covers() {
        // Spec 04: 27 Nov – 26 Dec is December.
        let months: Vec<NaiveDate> = normal().periods().iter().map(|p| p.month).collect();
        assert_eq!(months, [d("2026-11-01"), d("2026-12-01")]);
        assert_eq!(
            mostly_covered(d("2026-12-02"), d("2027-01-01")),
            d("2026-12-01")
        );
        assert_eq!(
            mostly_covered(d("2026-11-16"), d("2026-12-15")),
            d("2026-12-01")
        );
    }

    /// The names of the months that start on these days; the last one is open.
    fn names(starts: &[NaiveDate]) -> Vec<String> {
        let periods: Vec<_> = starts
            .iter()
            .enumerate()
            .map(|(i, start)| {
                let end = starts
                    .get(i + 1)
                    .map_or(*start + Days::new(29), |next| day_before(*next));
                (*start, end)
            })
            .collect();
        month_names(&periods)
            .iter()
            .map(|month| month.format("%Y-%m").to_string())
            .collect()
    }

    #[test]
    fn a_salary_in_the_middle_of_the_month_never_repeats_a_name() {
        let starts = [
            "2026-06-16",
            "2026-07-16",
            "2026-08-16",
            "2026-09-16",
            "2026-10-16",
            "2026-11-16",
            "2026-12-16",
        ];
        assert_eq!(
            names(&starts.map(d)),
            [
                "2026-07", "2026-08", "2026-09", "2026-10", "2026-11", "2026-12", "2027-01"
            ]
        );
        let periods = paid_on("2026-12-16", &starts).periods();
        assert_eq!(periods.last().unwrap().month, d("2027-01-01"));
    }

    #[test]
    fn whatever_the_payday_each_month_has_the_next_name() {
        for payday in 0..31 {
            for (early, late) in [(0, 0), (2, 0), (0, 2), (1, 1)] {
                let starts: Vec<NaiveDate> = (0..36)
                    .map(|n| {
                        let first = d("2025-01-01") + Months::new(n);
                        let last = day_before(first + Months::new(1));
                        let day = (first + Days::new(payday)).min(last);
                        // Off the weekend, to the Friday before or the Monday after.
                        match n % 3 {
                            1 => day - Days::new(early),
                            2 => day + Days::new(late),
                            _ => day,
                        }
                    })
                    .collect();
                let got = names(&starts);
                let first = d(&format!("{}-01", got[0]));
                let expected: Vec<String> = (0..36)
                    .map(|n| (first + Months::new(n)).format("%Y-%m").to_string())
                    .collect();
                assert_eq!(got, expected, "payday {} -{early} +{late}", payday + 1);
            }
        }
    }

    #[test]
    fn a_payday_that_moves_back_renames_the_months_before_it() {
        let starts = ["2026-02-16", "2026-03-16", "2026-04-16"].map(d);
        assert_eq!(names(&starts), ["2026-03", "2026-04", "2026-05"]);
        let moved = ["2026-02-16", "2026-03-16", "2026-04-16", "2026-05-05"].map(d);
        assert_eq!(names(&moved), ["2026-02", "2026-03", "2026-04", "2026-05"]);
    }

    #[test]
    fn two_periods_inside_one_month_share_its_name() {
        let starts = ["2026-11-01", "2026-12-01", "2026-12-10", "2027-01-01"].map(d);
        assert_eq!(names(&starts), ["2026-11", "2026-12", "2026-12", "2027-01"]);
    }

    #[test]
    fn without_a_main_income_periods_are_calendar_months() {
        let mut ledger = Ledger::new(d("2026-12-18"));
        ledger.txs = vec![expense("2026-10-09", 100), expense("2026-12-04", 100)];
        assert_eq!(
            ranges(&ledger),
            [
                range("2026-10-01", "2026-10-31"),
                range("2026-11-01", "2026-11-30"),
                range("2026-12-01", "2026-12-31"),
            ]
        );
        let december = ledger.periods()[2];
        assert_eq!(december.ending, Ending::CalendarMonth);
        assert_eq!(december.days_left(ledger.today), Some(13));
    }

    #[test]
    fn no_data_no_period_and_a_plan_alone_opens_this_month() {
        let mut ledger = Ledger::new(d("2026-12-18"));
        assert_eq!(ledger.periods(), []);
        ledger.plan = normal().plan;
        assert_eq!(ranges(&ledger), [range("2026-12-01", "2026-12-31")]);
    }

    #[test]
    fn the_whole_history_gets_its_real_boundaries() {
        let mut ledger = paid_on("2026-12-18", &["2026-09-27", "2026-10-28", "2026-11-27"]);
        // Months before the first known salary stay calendar months.
        ledger.txs.push(expense("2026-08-12", 100));
        assert_eq!(
            ranges(&ledger),
            [
                range("2026-08-01", "2026-08-31"),
                range("2026-09-01", "2026-09-26"),
                range("2026-09-27", "2026-10-27"),
                range("2026-10-28", "2026-11-26"),
                range("2026-11-27", "2026-12-26"),
            ]
        );
    }

    #[test]
    fn a_calendar_stub_before_the_first_salary_joins_the_month_before() {
        let mut ledger = paid_on("2026-12-18", &["2026-12-02"]);
        ledger.txs.push(expense("2026-12-01", 85_000));
        assert_eq!(
            ranges(&ledger),
            [
                range("2026-11-01", "2026-12-01"),
                range("2026-12-02", "2027-01-01")
            ]
        );
    }

    #[test]
    fn a_late_salary_keeps_the_period_open_and_invents_nothing() {
        let arrivals = [
            "2026-06-27",
            "2026-07-28",
            "2026-08-27",
            "2026-09-26",
            "2026-10-27",
            "2026-11-27",
        ];
        let on = |today: &str| *paid_on(today, &arrivals).periods().last().unwrap();

        let waiting = on("2026-12-29");
        assert!(!waiting.is_late());
        assert_eq!(waiting.days_left(d("2026-12-29")), None);

        let late = on("2026-12-31");
        assert_eq!(late.start, d("2026-11-27"));
        assert!(late.is_late() && !late.is_closed());
        assert!(late.contains(d("2026-12-31")));
        assert_eq!(late.day_number(d("2026-12-31")), 35);
        assert_eq!(late.month, d("2026-12-01"));
    }

    #[test]
    fn a_salary_that_comes_late_starts_its_period_on_its_booked_date() {
        let ledger = paid_on("2027-01-05", &["2026-10-27", "2026-11-27", "2027-01-04"]);
        let periods = ranges(&ledger);
        assert_eq!(periods[1], range("2026-11-27", "2027-01-03"));
        assert_eq!(periods[2].0, "2027-01-04");
    }

    #[test]
    fn a_salary_booked_after_today_has_not_arrived() {
        let mut ledger = paid_on("2026-12-18", &["2026-10-27", "2026-11-27"]);
        ledger
            .txs
            .push(credit("Northwind Ltd", "2026-12-27", 245_000));
        assert_eq!(ledger.periods().len(), 2);
    }

    #[test]
    fn the_users_start_wins_over_the_detected_one() {
        let mut ledger = paid_on("2026-12-18", &["2026-10-28", "2026-11-27"]);
        ledger.start_overrides.push(StartOverride {
            starts_on: d("2026-12-01"),
            replaces: Some(d("2026-11-27")),
        });
        assert_eq!(
            ranges(&ledger),
            [
                range("2026-10-28", "2026-11-30"),
                range("2026-12-01", "2026-12-26")
            ]
        );
    }

    #[test]
    fn a_start_named_while_the_salary_is_late_outlives_its_arrival() {
        let mut ledger = paid_on("2027-01-02", &["2026-10-27", "2026-11-27"]);
        ledger.start_overrides.push(StartOverride {
            starts_on: d("2027-01-01"),
            replaces: None,
        });
        assert_eq!(ledger.periods().last().unwrap().start, d("2027-01-01"));
        // It comes on the 4th: ordinary income of the month already started.
        ledger.today = d("2027-01-10");
        ledger
            .txs
            .push(credit("Northwind Ltd", "2027-01-04", 245_000));
        let periods = ledger.periods();
        assert_eq!(periods.len(), 3);
        assert_eq!(periods[2].start, d("2027-01-01"));
    }

    #[test]
    fn a_start_can_be_moved_in_calendar_months_too() {
        let mut ledger = Ledger::new(d("2026-12-18"));
        ledger.txs = vec![expense("2026-11-09", 100)];
        ledger.start_overrides.push(StartOverride {
            starts_on: d("2026-11-28"),
            replaces: Some(d("2026-12-01")),
        });
        assert_eq!(
            ranges(&ledger),
            [
                range("2026-11-01", "2026-11-27"),
                range("2026-11-28", "2026-12-31")
            ]
        );
    }

    #[test]
    fn every_transaction_falls_in_exactly_one_period() {
        let mut ledger = paid_on("2026-12-18", &["2026-10-28", "2026-11-27"]);
        ledger.txs.push(expense("2026-10-27", 100));
        ledger.start_overrides.push(StartOverride {
            starts_on: d("2026-10-30"),
            replaces: Some(d("2026-10-28")),
        });
        let periods = ledger.periods();
        for tx in &ledger.txs {
            let holding = periods.iter().filter(|p| p.contains(tx.booked_on)).count();
            assert_eq!(holding, 1, "{tx:?} in {periods:?}");
        }
    }
}

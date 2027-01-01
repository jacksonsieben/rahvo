//! The items of the approved design (docs/design/recurring), in calendar months:
//! the car insurance, the website domain, the barber and the dentist.

use super::*;
use crate::month::Month;
use crate::month::plan::Skip;
use crate::month::spending::Analysis;
use crate::month::testing::{credit, d, expense, item_id, linked, saving};

use PlanItemType::{ExpectedIncome, Fixed, Saving, Variable};

fn rhythm(pace: Pace, on: &str, spread: bool) -> Rhythm {
    Rhythm {
        pace,
        on: d(on),
        spread,
    }
}

fn version(name: &str, from: &str, minor: i64, rhythm: Option<Rhythm>) -> PlanVersion {
    PlanVersion {
        applies_from: d(from),
        name: name.to_owned(),
        amount_minor: minor,
        due_day: None,
        active: true,
        categories: Vec::new(),
        account: None,
        before_plan: false,
        rhythm,
    }
}

fn item(name: &str, kind: PlanItemType, from: &str, minor: i64, rhythm: Rhythm) -> PlanItem {
    PlanItem {
        id: item_id(name),
        kind,
        versions: vec![version(name, from, minor, Some(rhythm))],
    }
}

/// Calendar months from January to `today`.
fn ledger(today: &str, plan: Vec<PlanItem>, txs: Vec<Tx>) -> Ledger {
    let mut ledger = Ledger::new(d(today));
    ledger.plan = plan;
    ledger.txs = txs;
    ledger.txs.push(credit("Someone", "2026-01-02", 100_000));
    ledger
}

fn car() -> PlanItem {
    let yearly = rhythm(Pace::Months(12), "2026-01-12", true);
    item("Car insurance", Fixed, "2026-01-01", 42_000, yearly)
}

fn domain() -> PlanItem {
    let yearly = rhythm(Pace::Months(12), "2026-03-14", true);
    item("Website domain", Fixed, "2026-01-01", 1_500, yearly)
}

fn barber() -> PlanItem {
    let about = rhythm(Pace::AboutWeeks(6, 8), "2026-06-05", false);
    item("Barber", Fixed, "2026-07-01", 2_200, about)
}

fn dentist() -> PlanItem {
    let once = rhythm(Pace::Once, "2026-12-21", false);
    item("Dentist", Fixed, "2026-12-01", 9_000, once)
}

fn month(ledger: &Ledger, number: u32) -> Month {
    let months = ledger.months();
    let mut of_year = months.into_iter();
    of_year
        .find(|month| month.period.month == d(&format!("2026-{number:02}-01")))
        .unwrap()
}

/// The line of the only item there is.
fn line(ledger: &Ledger, number: u32) -> Option<ItemLine> {
    month(ledger, number).cascade.items.pop()
}

/// What its line and its overrun take in each month up to `today`.
fn taken(ledger: &Ledger) -> Vec<(i64, i64)> {
    ledger
        .months()
        .iter()
        .map(|month| (month.cascade.fixed_minor, month.cascade.overrun_minor))
        .collect()
}

fn part_of(line: &ItemLine) -> Part {
    line.rhythm.as_ref().unwrap().part.unwrap()
}

fn first(ledger: &Ledger) -> ItemOutlook {
    ledger.outlook(13).items.remove(0)
}

/* ------------------------------------------------------------ the paces */

#[test]
fn a_pace_has_its_limits() {
    for right in [
        Pace::Months(2),
        Pace::Months(120),
        Pace::Weeks(1),
        Pace::AboutWeeks(6, 8),
        Pace::Once,
    ] {
        assert!(right.is_valid(), "{right:?}");
    }
    for wrong in [
        Pace::Months(1),
        Pace::Months(121),
        Pace::Weeks(0),
        Pace::Weeks(105),
        Pace::AboutWeeks(8, 8),
        Pace::AboutWeeks(0, 2),
        Pace::AboutWeeks(6, 105),
    ] {
        assert!(!wrong.is_valid(), "{wrong:?}");
    }
}

#[test]
fn from_three_months_apart_a_part_is_put_aside_by_default() {
    for (pace, spreads) in [
        (Pace::Months(2), false),
        (Pace::Months(3), true),
        (Pace::Months(12), true),
        (Pace::Weeks(6), false),
        (Pace::Weeks(13), true),
        (Pace::AboutWeeks(6, 8), false),
        (Pace::Once, false),
    ] {
        assert_eq!(pace.spreads(Fixed), spreads, "{pace:?}");
        assert_eq!(pace.spreads(Variable), spreads, "{pace:?}");
        assert!(!pace.spreads(Saving), "{pace:?}");
        assert!(!pace.may_spread(ExpectedIncome), "{pace:?}");
    }
    assert!(Pace::Weeks(6).may_spread(Fixed));
    assert!(!Pace::Once.may_spread(Fixed));
}

#[test]
fn a_day_the_month_does_not_have_is_its_last_one() {
    let quarterly = rhythm(Pace::Months(3), "2026-08-31", false);
    let plan = vec![item("Water", Fixed, "2026-08-01", 3_000, quarterly)];
    let outlook = first(&ledger("2026-08-02", plan, vec![]));
    let days: Vec<NaiveDate> = outlook.falls.iter().map(|(_, fall)| fall.on).collect();
    assert_eq!(
        days,
        [
            d("2026-08-31"),
            d("2026-11-30"),
            d("2027-02-28"),
            d("2027-05-31"),
            d("2027-08-31")
        ]
    );
    let at: Vec<usize> = outlook.falls.iter().map(|(at, _)| *at).collect();
    assert_eq!(at, [0, 3, 6, 9, 12]);
}

#[test]
fn every_few_weeks_counts_from_the_last_payment() {
    let six = rhythm(Pace::Weeks(6), "2026-10-05", false);
    let plan = vec![item("Cleaning", Fixed, "2026-10-01", 4_000, six)];
    // Before a payment, its date is the first one.
    let before = ledger("2026-10-01", plan.clone(), vec![]);
    assert_eq!(first(&before).next.unwrap().on, d("2026-10-05"));
    // Two days late: six weeks from then.
    let paid = vec![linked("Cleaning", "2026-10-07", 4_000)];
    let after = ledger("2026-10-08", plan, paid);
    let outlook = first(&after);
    assert_eq!(outlook.next.unwrap().on, d("2026-11-18"));
    assert_eq!(outlook.last_paid_on, Some(d("2026-10-07")));
}

#[test]
fn a_rhythm_shorter_than_a_month_comes_more_than_once_in_it() {
    let two = rhythm(Pace::Weeks(2), "2026-12-04", false);
    let plan = vec![item("Market", Fixed, "2026-12-01", 1_000, two)];
    let paid = vec![linked("Market", "2026-12-04", 1_200)];
    let open = ledger("2026-12-05", plan.clone(), paid.clone());
    let line = line(&open, 12).unwrap();
    // The 4th, the 18th; the next would be on 1 January.
    assert_eq!(line.planned_minor, 2_000);
    assert_eq!(line.counted_minor, 2_000);
    assert_eq!(line.over_minor, 200);
    assert_eq!(line.status, ItemStatus::Due);
    assert_eq!(line.due_on, Some(d("2026-12-18")));
    let falls = first(&open).falls;
    assert_eq!(falls[0].1.on, d("2026-12-04"));
    assert_eq!(falls[1].1.on, d("2026-12-18"));
    assert_eq!(falls[2], (1, falls[2].1));
}

#[test]
fn about_every_few_weeks_is_a_window_after_the_last_payment() {
    let paid = ["2026-07-17", "2026-09-04", "2026-10-30", "2026-12-16"]
        .map(|on| linked("Barber", on, 2_200))
        .to_vec();
    let ledger = ledger("2026-12-18", vec![barber()], paid);
    let next = first(&ledger).next.unwrap();
    assert_eq!((next.on, next.until), (d("2027-01-27"), d("2027-02-10")));
    let months: Vec<i64> = taken(&ledger)[6..].iter().map(|(line, _)| *line).collect();
    // August's window was open at its close: it stays reserved there, and the
    // payment of 4 September takes nothing more.
    assert_eq!(months, [2_200, 2_200, 0, 2_200, 0, 2_200]);
    assert_eq!(line(&ledger, 8).unwrap().status, ItemStatus::Moved);
    assert_eq!(line(&ledger, 9).unwrap().status, ItemStatus::Paid);
    assert_eq!(line(&ledger, 11), None, "nothing falls in November");
    assert_eq!(line(&ledger, 12).unwrap().status, ItemStatus::Paid);
}

#[test]
fn a_changed_rhythm_still_counts_from_the_last_payment() {
    let mut barber = barber();
    for (at, pace) in [
        ("2026-11-01", Pace::AboutWeeks(4, 5)),
        ("2026-12-01", Pace::Weeks(10)),
    ] {
        let same_date = Some(rhythm(pace, "2026-06-05", false));
        barber
            .versions
            .push(version("Barber", at, 2_200, same_date));
    }
    let paid = vec![linked("Barber", "2026-10-30", 2_200)];
    let november = ledger("2026-11-02", vec![barber.clone()], paid.clone());
    assert_eq!(first(&november).next.unwrap().on, d("2026-11-27"));
    let december = ledger("2026-12-02", vec![barber], paid);
    assert_eq!(first(&december).next.unwrap().on, d("2027-01-08"));
}

/* ------------------------------------------------- a part every month */

#[test]
fn a_part_is_put_aside_every_month_until_it_comes() {
    let paid = vec![linked("Car insurance", "2026-01-12", 42_000)];
    let ledger = ledger("2026-12-18", vec![car()], paid);
    let mut expected = vec![(42_000, 0)];
    expected.extend([(3_500, 0); 11]);
    assert_eq!(taken(&ledger), expected);
    let december = line(&ledger, 12).unwrap();
    assert_eq!(december.status, ItemStatus::PutAside);
    assert_eq!(december.due_on, Some(d("2027-01-12")));
    assert_eq!(
        part_of(&december),
        Part {
            minor: 3_500,
            put_aside_minor: 38_500,
            on: d("2027-01-12"),
            until: d("2027-01-12"),
        }
    );
    let outlook = first(&ledger);
    let next = outlook.next.unwrap();
    assert_eq!((next.amount_minor, next.put_aside_minor), (42_000, 38_500));
    assert_eq!(outlook.falls, [(1, next)]);
    assert_eq!(outlook.parts[..3], [3_500, 3_500, 3_500]);
}

#[test]
fn an_item_added_late_catches_up() {
    let yearly = rhythm(Pace::Months(12), "2027-03-14", true);
    let plan = vec![item("Website domain", Fixed, "2026-12-01", 1_500, yearly)];
    let ledger = ledger("2026-12-18", plan, vec![]);
    assert_eq!(part_of(&line(&ledger, 12).unwrap()).minor, 375);
    // December to March, then a twelfth every month.
    let parts = first(&ledger).parts;
    assert_eq!(parts[..6], [375, 375, 375, 375, 125, 125]);
}

#[test]
fn the_parts_add_up_to_the_cent() {
    let quarterly = rhythm(Pace::Months(3), "2026-03-10", true);
    let plan = vec![item("Water", Fixed, "2026-01-01", 1_000, quarterly)];
    let paid = vec![linked("Water", "2026-03-10", 1_000)];
    let ledger = ledger("2026-03-20", plan, paid);
    assert_eq!(taken(&ledger), [(333, 0), (333, 0), (334, 0)]);
}

#[test]
fn a_changed_amount_is_caught_up_with_the_periods_left() {
    let mut car = car();
    let changed = version(
        "Car insurance",
        "2026-11-01",
        48_000,
        car.versions[0].rhythm,
    );
    car.versions.push(changed);
    let paid = vec![linked("Car insurance", "2026-01-12", 42_000)];
    let ledger = ledger("2026-12-18", vec![car], paid);
    // 315.00 by October; 165.00 in three periods.
    assert_eq!(taken(&ledger)[9..], [(3_500, 0), (5_500, 0), (5_500, 0)]);
}

#[test]
fn what_was_put_aside_pays_and_only_the_rest_counts() {
    for (paid, june) in [
        (30_000, (5_000, 0)),
        // More than planned: the rest went above it.
        (33_000, (5_000, 3_000)),
        // Less: what was not used comes back.
        (20_000, (-5_000, 0)),
    ] {
        let half = rhythm(Pace::Months(6), "2026-06-20", true);
        let plan = vec![item("Insurance", Fixed, "2026-01-01", 30_000, half)];
        let txs = vec![linked("Insurance", "2026-06-20", paid)];
        let ledger = ledger("2026-06-25", plan, txs);
        let mut expected = vec![(5_000, 0); 5];
        expected.push(june);
        assert_eq!(taken(&ledger), expected, "{paid}");
        let line = line(&ledger, 6).unwrap();
        assert_eq!(line.status, ItemStatus::Paid);
        assert_eq!(line.actual_minor, paid);
        assert_eq!(line.rhythm.unwrap().before_minor, 25_000);
        // All of it, whenever it was put aside.
        let sum: i64 = taken(&ledger).iter().map(|(line, over)| line + over).sum();
        assert_eq!(sum, paid);
    }
}

#[test]
fn an_envelope_gives_back_what_is_left_at_close() {
    let half = rhythm(Pace::Months(6), "2026-06-20", true);
    let plan = vec![item("Trip", Variable, "2026-01-01", 30_000, half)];
    let txs = vec![
        linked("Trip", "2026-06-20", 10_000),
        linked("Trip", "2026-06-22", 8_000),
    ];
    let open = ledger("2026-06-25", plan.clone(), txs.clone());
    let june = line(&open, 6).unwrap();
    assert_eq!(june.counted_minor, 5_000);
    assert_eq!(june.rhythm.unwrap().to_come_minor, 12_000);
    let closed = ledger("2026-07-02", plan, txs);
    assert_eq!(line(&closed, 6).unwrap().counted_minor, -7_000);
}

/* --------------------------------------------- early, late, not at all */

#[test]
fn a_late_payment_is_still_of_its_date() {
    let paid = vec![linked("Website domain", "2026-04-02", 1_500)];
    let ledger = ledger("2026-12-18", vec![domain()], paid);
    let months = taken(&ledger);
    assert_eq!(months[..3], [(500, 0), (500, 0), (500, 0)]);
    assert_eq!(line(&ledger, 3).unwrap().status, ItemStatus::Moved);
    // April pays it with what was put aside, and begins the next one.
    assert_eq!(months[3], (125, 0));
    let december = line(&ledger, 12).unwrap();
    let part = part_of(&december);
    assert_eq!((part.minor, part.put_aside_minor), (125, 1_125));
    assert_eq!(part.on, d("2027-03-14"), "the next stays on its date");
}

#[test]
fn an_early_payment_is_of_the_next_date() {
    let paid = vec![
        linked("Car insurance", "2026-01-12", 42_000),
        linked("Car insurance", "2026-12-15", 42_000),
    ];
    let ledger = ledger("2026-12-18", vec![car()], paid);
    let december = line(&ledger, 12).unwrap();
    assert_eq!(december.status, ItemStatus::Paid);
    assert_eq!(
        december.counted_minor, 7_000,
        "385.00 less this month's 35.00"
    );
    assert_eq!(december.over_minor, 0);
    let outlook = first(&ledger);
    assert_eq!(outlook.next.unwrap().on, d("2028-01-12"));
    assert_eq!(outlook.falls, [(0, outlook.falls[0].1)]);
    // January has nothing of it; February begins the next.
    assert_eq!(outlook.parts[1..4], [0, 3_500, 3_500]);
}

#[test]
fn a_payment_fills_the_nearest_date() {
    let quarterly = rhythm(Pace::Months(3), "2026-03-10", false);
    let plan = vec![item("Water", Fixed, "2026-01-01", 1_000, quarterly)];
    // April 20 is nearer to 10 March, and 30 April to 10 June.
    for (on, next) in [("2026-04-20", "2026-06-10"), ("2026-04-30", "2026-03-10")] {
        let paid = vec![linked("Water", on, 1_000)];
        let ledger = ledger("2026-04-30", plan.clone(), paid);
        assert_eq!(first(&ledger).next.unwrap().on, d(next), "{on}");
    }
}

#[test]
fn not_paid_it_stays_expected_in_the_next_month() {
    let today = |day: &str, txs| ledger(day, vec![dentist()], txs);
    let before = today("2026-12-18", vec![]);
    let waiting = line(&before, 12).unwrap();
    assert_eq!(waiting.status, ItemStatus::Due);
    assert_eq!(waiting.counted_minor, 9_000);
    assert_eq!(month(&before, 12).missing().count(), 0);

    let late = today("2026-12-23", vec![]);
    assert_eq!(month(&late, 12).missing().count(), 1);

    // Closed: December keeps it reserved, January expects it and reserves nothing.
    let next = today("2027-01-05", vec![]);
    let months = next.months();
    let (december, january) = (&months[11], &months[12]);
    assert_eq!(december.cascade.fixed_minor, 9_000);
    assert_eq!(december.cascade.items[0].status, ItemStatus::Moved);
    let line = &january.cascade.items[0];
    assert_eq!(line.status, ItemStatus::Missing);
    assert_eq!(line.counted_minor, 0);
    assert_eq!(line.planned_minor, 9_000);
    assert_eq!(line.rhythm.as_ref().unwrap().before_minor, 9_000);
    assert_eq!(january.missing().count(), 1);

    let paid = today("2027-01-05", vec![linked("Dentist", "2027-01-04", 9_500)]);
    let january = paid.months().pop().unwrap();
    assert_eq!(january.cascade.fixed_minor, 0);
    assert_eq!(january.cascade.overrun_minor, 500);
    assert_eq!(january.missing().count(), 0);
}

#[test]
fn a_window_is_late_only_after_its_end() {
    // Last on 5 June: between 17 and 31 July.
    let on = |today| ledger(today, vec![barber()], vec![]);
    assert_eq!(line(&on("2026-07-25"), 7).unwrap().status, ItemStatus::Due);
    assert_eq!(line(&on("2026-07-31"), 7).unwrap().status, ItemStatus::Due);
    let august = on("2026-08-01");
    assert_eq!(line(&august, 7).unwrap().status, ItemStatus::Moved);
    assert_eq!(line(&august, 8).unwrap().status, ItemStatus::Missing);
    assert_eq!(month(&august, 8).cascade.fixed_minor, 0);
}

#[test]
fn a_variable_one_late_is_pointed_out_too() {
    let once = rhythm(Pace::Once, "2026-12-10", false);
    let plan = vec![item("Gifts", Variable, "2026-12-01", 5_000, once)];
    let ledger = ledger("2026-12-12", plan, vec![]);
    assert_eq!(month(&ledger, 12).missing().count(), 1);
}

#[test]
fn money_back_is_of_the_last_one_paid() {
    let paid = vec![
        linked("Car insurance", "2026-01-12", 42_000),
        linked("Car insurance", "2026-02-03", -2_000),
    ];
    let ledger = ledger("2026-02-10", vec![car()], paid);
    assert_eq!(taken(&ledger), [(42_000, 0), (1_500, 0)]);
}

/* ------------------------------------------------ skipped, ended, moved */

#[test]
fn skipping_gives_back_what_was_put_aside() {
    let half = rhythm(Pace::Months(6), "2026-06-20", true);
    let plan = vec![item("Insurance", Fixed, "2026-01-01", 30_000, half)];
    let mut ledger = ledger("2026-07-05", plan, vec![]);
    ledger.skips = vec![Skip {
        plan_item: item_id("Insurance"),
        day: d("2026-06-01"),
    }];
    assert_eq!(taken(&ledger)[4..], [(5_000, 0), (-25_000, 0), (5_000, 0)]);
    assert_eq!(line(&ledger, 6).unwrap().status, ItemStatus::Skipped);
    assert_eq!(first(&ledger).next.unwrap().on, d("2026-12-20"));
}

#[test]
fn not_this_time_waits_for_the_next_in_weeks() {
    let mut ledger = ledger("2026-07-25", vec![barber()], vec![]);
    ledger.skips = vec![Skip {
        plan_item: item_id("Barber"),
        day: d("2026-07-01"),
    }];
    assert_eq!(month(&ledger, 7).cascade.fixed_minor, 0);
    // Six to eight weeks from the middle of the window, 24 July.
    let next = first(&ledger).next.unwrap();
    assert_eq!((next.on, next.until), (d("2026-09-04"), d("2026-09-18")));
}

#[test]
fn ending_it_gives_back_what_was_put_aside() {
    let mut car = car();
    let mut end = version("Car insurance", "2026-06-01", 42_000, None);
    end.active = false;
    car.versions.push(end);
    let paid = vec![linked("Car insurance", "2026-01-12", 42_000)];
    let ledger = ledger("2026-07-05", vec![car], paid);
    // February to May put 140.00 aside.
    assert_eq!(taken(&ledger)[4..], [(3_500, 0), (-14_000, 0), (0, 0)]);
    let june = line(&ledger, 6).unwrap();
    assert_eq!(june.status, ItemStatus::Ended);
    assert_eq!(june.name, "Car insurance");
    assert_eq!(line(&ledger, 7), None);
    assert!(ledger.outlook(13).items.is_empty());
}

#[test]
fn coming_every_month_from_now_on_gives_it_back_too() {
    let mut car = car();
    car.versions
        .push(version("Car insurance", "2026-06-01", 4_000, None));
    let paid = vec![linked("Car insurance", "2026-01-12", 42_000)];
    let ledger = ledger("2026-07-05", vec![car], paid);
    // June closed without a payment; July still expects one.
    assert_eq!(taken(&ledger)[5..], [(-14_000, 0), (4_000, 0)]);
}

#[test]
fn moving_the_date_keeps_what_was_put_aside() {
    let half = rhythm(Pace::Months(6), "2026-06-20", true);
    let mut moved = item("Insurance", Fixed, "2026-01-01", 30_000, half);
    let later = rhythm(Pace::Months(6), "2026-08-10", true);
    moved
        .versions
        .push(version("Insurance", "2026-06-01", 30_000, Some(later)));
    let ledger = ledger("2026-06-25", vec![moved], vec![]);
    // 250.00 by May, and 50.00 in the three periods left.
    assert_eq!(taken(&ledger)[4..], [(5_000, 0), (1_666, 0)]);
    let falls = first(&ledger).falls;
    assert_eq!(falls[0].1.on, d("2026-08-10"));
    assert_eq!(falls[1].1.on, d("2027-02-10"), "the ones after it move too");
}

#[test]
fn a_one_off_moved_on_is_reserved_where_it_falls() {
    let mut dentist = dentist();
    let january = rhythm(Pace::Once, "2027-01-15", false);
    dentist
        .versions
        .push(version("Dentist", "2026-12-15", 9_000, Some(january)));
    let ledger = ledger("2026-12-23", vec![dentist], vec![]);
    assert_eq!(month(&ledger, 12).cascade.fixed_minor, 0);
    let outlook = first(&ledger);
    assert_eq!(outlook.falls.len(), 1);
    assert_eq!(outlook.falls[0].0, 1);
}

#[test]
fn a_one_off_added_after_its_date_is_in_this_month() {
    let once = rhythm(Pace::Once, "2026-11-20", false);
    let plan = vec![item("Dentist", Fixed, "2026-12-01", 9_000, once)];
    let ledger = ledger("2026-12-18", plan, vec![]);
    assert_eq!(month(&ledger, 12).cascade.fixed_minor, 9_000);
}

#[test]
fn a_calendar_date_before_the_plan_is_the_last_time() {
    let yearly = rhythm(Pace::Months(12), "2026-01-12", true);
    let plan = vec![item("Car insurance", Fixed, "2026-12-01", 42_000, yearly)];
    let ledger = ledger("2026-12-18", plan, vec![]);
    let december = line(&ledger, 12).unwrap();
    assert_eq!(december.status, ItemStatus::PutAside);
    assert_eq!(part_of(&december).on, d("2027-01-12"));
}

#[test]
fn a_one_off_leaves_the_plan_once_settled() {
    let open = ledger("2026-12-18", vec![dentist()], vec![]);
    assert!(open.finished().is_empty());
    let paid = vec![linked("Dentist", "2026-12-17", 9_000)];
    let paid = ledger("2026-12-18", vec![dentist()], paid);
    assert_eq!(paid.finished(), HashSet::from([item_id("Dentist")]));
    assert!(paid.outlook(13).items.is_empty());
    assert_eq!(month(&paid, 12).cascade.fixed_minor, 9_000);
    let mut skipped = open;
    skipped.skips = vec![Skip {
        plan_item: item_id("Dentist"),
        day: d("2026-12-01"),
    }];
    assert_eq!(skipped.finished().len(), 1);
    assert_eq!(month(&skipped, 12).cascade.fixed_minor, 0);
}

/* ------------------------------------------------------ the other types */

#[test]
fn money_expected_now_and_then_is_never_counted_before_it_comes() {
    let yearly = rhythm(Pace::Months(12), "2026-12-20", false);
    let plan = vec![item("Bonus", ExpectedIncome, "2026-12-01", 50_000, yearly)];
    let ledger = ledger("2026-12-18", plan, vec![]);
    let december = month(&ledger, 12);
    assert_eq!(december.cascade.income_minor, 0);
    assert_eq!(
        december.cascade.free_now_minor,
        december.cascade.carried_minor.unwrap()
    );
    assert_eq!(december.cascade.items[0].status, ItemStatus::Envelope);
    assert_eq!(december.missing().count(), 0);
}

#[test]
fn a_saving_now_and_then_is_planned_in_its_month() {
    let quarterly = rhythm(Pace::Months(3), "2026-10-05", false);
    let plan = vec![item("Deposit", Saving, "2026-10-01", 20_000, quarterly)];
    let paid = vec![Tx {
        plan_item: Some(item_id("Deposit")),
        ..saving("2026-10-06", 20_000)
    }];
    let ledger = ledger("2026-12-18", plan, paid);
    let saved: Vec<i64> = ledger.months()[9..]
        .iter()
        .map(|month| month.cascade.saving_minor)
        .collect();
    assert_eq!(saved, [20_000, 0, 0]);
}

#[test]
fn before_the_plan_only_what_was_paid_counts() {
    let mut car = car();
    car.versions[0].before_plan = true;
    let paid = vec![linked("Car insurance", "2026-01-12", 42_000)];
    let ledger = ledger("2026-03-10", vec![car], paid);
    assert_eq!(taken(&ledger), [(42_000, 0), (0, 0), (0, 0)]);
}

/* ------------------------------------------------ coming up, the year */

#[test]
fn what_falls_next_month_is_said_in_the_last_days() {
    let all = |today: &str| {
        let paid = vec![linked("Car insurance", "2026-01-12", 42_000)];
        let mut cheap = dentist();
        cheap.id = item_id("Cheap");
        cheap.versions[0].amount_minor = 4_999;
        cheap.versions[0].rhythm = Some(rhythm(Pace::Once, "2027-01-20", false));
        ledger(today, vec![car(), cheap], paid).outlook(2)
    };
    let said = |today| {
        let outlook = all(today);
        outlook
            .coming_up(d(today))
            .map(|(item, fall)| (item.name.clone(), fall.on, fall.put_aside_minor))
            .collect::<Vec<_>>()
    };
    assert_eq!(said("2026-12-21"), []);
    let car = ("Car insurance".to_owned(), d("2027-01-12"), 38_500);
    assert_eq!(said("2026-12-22"), [car]);
    assert_eq!(all("2026-12-02").coming_next().count(), 2);
}

#[test]
fn the_projection_counts_what_is_still_to_be_paid() {
    let half = rhythm(Pace::Months(6), "2026-06-20", true);
    let mut plan = vec![item("Insurance", Fixed, "2026-01-01", 30_000, half)];
    let quarterly = rhythm(Pace::Months(3), "2026-07-15", true);
    plan.push(item("Water", Fixed, "2026-06-01", 3_000, quarterly));
    let mut ledger = ledger("2026-06-10", plan, vec![expense("2026-06-02", 1_000)]);
    let projected = |ledger: &Ledger| Analysis::new(ledger, |_| true).projection().unwrap();
    let close = projected(&ledger).close.unwrap();
    // All of the insurance, and nothing of the water: a part is not spent.
    assert_eq!(close.fixed_to_come_minor, 30_000);
    // Free is what June keeps then: it put 50.00 and 15.00 aside.
    let june = month(&ledger, 6).cascade;
    assert_eq!(june.fixed_minor, 5_000 + 1_500);
    ledger.txs.push(linked("Insurance", "2026-06-11", 30_000));
    ledger.today = d("2026-06-11");
    assert_eq!(projected(&ledger).close.unwrap().fixed_to_come_minor, 0);
    assert_eq!(
        month(&ledger, 6).cascade.free_now_minor,
        june.free_now_minor
    );
}

#[test]
fn each_payment_is_in_the_month_it_falls_in() {
    let quarterly = rhythm(Pace::Months(3), "2026-07-15", true);
    let plan = vec![item("Water", Fixed, "2026-06-01", 3_000, quarterly)];
    let ledger = ledger("2026-06-10", plan, vec![]);
    let outlook = ledger.outlook(7);
    let falls: Vec<i64> = (0..7)
        .map(|at| ledger.planned(Fixed, &outlook.periods[at], &outlook, at))
        .collect();
    assert_eq!(falls, [0, 3_000, 0, 0, 3_000, 0, 0]);
}

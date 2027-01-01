use super::*;
use crate::month::Tx;
use crate::month::plan::{PlanItem, PlanVersion, Skip};
use crate::month::salary::MainIncome;
use crate::month::testing::{credit, d, expense, in_instalments, item_id, linked, normal, saving};

fn projection(ledger: &Ledger) -> Projection {
    Analysis::new(ledger, |_| true).projection().unwrap()
}

fn item(name: &str, kind: PlanItemType, amount_minor: i64) -> PlanItem {
    PlanItem {
        id: item_id(name),
        kind,
        versions: vec![PlanVersion {
            applies_from: d("2026-01-01"),
            name: name.to_owned(),
            amount_minor,
            due_day: None,
            active: true,
            categories: Vec::new(),
            account: None,
            before_plan: false,
            rhythm: None,
        }],
    }
}

/// Examples 3 and 4 of the spec, with a salary on the 1st: 12 June, `closed`
/// months before it, each with 1 800 in, 150 kept and 160 unplanned after day 12.
fn june(closed: u32) -> Ledger {
    use PlanItemType::{Fixed, Saving, Variable};
    let mut ledger = Ledger::new(d("2026-06-12"));
    ledger.plan = vec![
        item("Rent", Fixed, 70_000),
        item("Gym", Fixed, 3_000),
        item("Food", Variable, 20_000),
        item("Jar", Saving, 15_000),
    ];
    for month in (6 - closed)..6 {
        let on = |day: u32| format!("2026-{month:02}-{day:02}");
        ledger.txs.extend([
            credit("Northwind Ltd", &on(1), 180_000),
            linked("Rent", &on(2), 70_000),
            linked("Gym", &on(3), 3_000),
            linked("Food", &on(20), 20_000),
            Tx {
                plan_item: Some(item_id("Jar")),
                ..saving(&on(2), 15_000)
            },
            expense(&on(12), 1_000),
            expense(&on(13), 6_000),
            expense(&on(28), 10_000),
        ]);
    }
    ledger.txs.extend([
        credit("Northwind Ltd", "2026-06-01", 180_000),
        linked("Rent", "2026-06-02", 70_000),
        linked("Food", "2026-06-05", 15_000),
        expense("2026-06-08", 9_600),
    ]);
    ledger.main_income = Some(MainIncome {
        payer: ledger.txs[0].payer.clone(),
        expected_minor: 180_000,
        tolerance_pct: 25,
        expected_day: 1,
        window_days: 1,
        confirmed_on: d("2026-06-01"),
    });
    ledger
}

#[test]
fn a_period_is_projected_to_its_close() {
    let ledger = june(5);
    let close = projection(&ledger).close.unwrap();
    assert_eq!(close.method, Method::Usual);
    assert_eq!(close.spent_so_far_minor, 94_600);
    assert_eq!(close.fixed_to_come_minor, 3_000);
    assert_eq!(close.variable_to_come_minor, 5_000);
    assert_eq!(close.unplanned_to_come_minor, 16_000);
    assert_eq!(close.spent_minor, 118_600);
    assert_eq!(close.saving_to_come_minor, 15_000);
}

/// "What the cascade would show with those actuals."
#[test]
fn free_at_close_is_what_the_month_would_say_then() {
    let mut ledger = june(5);
    let close = projection(&ledger).close.unwrap();
    ledger.txs.extend([
        linked("Gym", "2026-06-14", 3_000),
        linked("Food", "2026-06-20", 5_000),
        Tx {
            plan_item: Some(item_id("Jar")),
            ..saving("2026-06-20", 15_000)
        },
        expense("2026-06-25", 16_000),
    ]);
    ledger.today = d("2026-06-30");
    let month = ledger.months().pop().unwrap();
    assert_eq!(close.free_minor, month.cascade.free_now_minor);
    let analysis = Analysis::new(&ledger, |_| true);
    let lines = analysis.lines_of(analysis.periods.len() - 1);
    assert_eq!(close.spent_minor, lines.spent_minor);
    assert_eq!(lines.kept_minor, 15_000);
}

#[test]
fn with_few_closed_periods_the_pace_of_this_one_goes_on() {
    let close = projection(&june(2)).close.unwrap();
    assert_eq!(close.method, Method::Pace);
    // 96.00 ÷ 12 days × 18 days left.
    assert_eq!(close.unplanned_to_come_minor, 14_400);
    assert_eq!(projection(&june(3)).close.unwrap().method, Method::Usual);
}

#[test]
fn the_partial_first_period_says_nothing_about_what_is_usual() {
    let mut ledger = june(3);
    // March's salary and first bills are not known: the history starts on the 12th.
    ledger
        .txs
        .retain(|tx| !(d("2026-03-01")..d("2026-03-12")).contains(&tx.booked_on));
    assert_eq!(projection(&ledger).close.unwrap().method, Method::Pace);
}

#[test]
fn nothing_is_projected_before_the_fifth_day() {
    let mut ledger = june(5);
    ledger.today = d("2026-06-04");
    let early = projection(&ledger);
    assert_eq!(early.close, None);
    assert_eq!(early.year.projected, None);
    assert_eq!(early.year.started, 6);
    ledger.today = d("2026-06-05");
    assert!(projection(&ledger).close.is_some());
}

#[test]
fn without_an_end_date_nothing_after_today_is_assumed() {
    let mut ledger = june(5);
    ledger.today = d("2026-06-30");
    assert_eq!(projection(&ledger).close.unwrap().method, Method::Usual);
    for day in ["2026-07-01", "2026-07-09"] {
        ledger.today = d(day);
        let close = projection(&ledger).close.unwrap();
        assert_eq!(close.method, Method::NoEndDate, "{day}");
        assert_eq!(close.unplanned_to_come_minor, 0);
        assert_eq!(close.free_minor, close.free_now_minor);
        // The plan is still to come.
        assert_eq!(close.fixed_to_come_minor, 3_000);
    }
}

#[test]
fn a_skipped_item_and_an_overspent_envelope_have_nothing_to_come() {
    let mut ledger = june(5);
    ledger.skips.push(Skip {
        plan_item: item_id("Gym"),
        day: d("2026-06-12"),
    });
    ledger.txs.push(linked("Food", "2026-06-10", 9_000));
    let close = projection(&ledger).close.unwrap();
    assert_eq!(close.fixed_to_come_minor, 0);
    assert_eq!(close.variable_to_come_minor, 0);
}

#[test]
fn money_back_outside_the_plan_is_not_expected_again() {
    let mut ledger = june(0);
    ledger.txs.push(expense("2026-06-09", -30_000));
    let close = projection(&ledger).close.unwrap();
    assert_eq!(close.unplanned_to_come_minor, 0);
}

#[test]
fn the_year_adds_what_closed_this_one_at_close_and_the_ones_to_come() {
    let year = projection(&june(5)).year;
    assert_eq!((year.year, year.started, year.to_come), (2026, 6, 6));
    assert_eq!((year.start, year.end), (d("2026-01-01"), d("2026-12-31")));
    // Each closed month: 930 planned and 170 unplanned.
    let closed = Lines {
        came_in_minor: 5 * 180_000,
        spent_minor: 5 * 110_000,
        kept_minor: 5 * 15_000,
    };
    let open = Lines {
        came_in_minor: 180_000,
        spent_minor: 94_600,
        kept_minor: 0,
    };
    assert_eq!(year.so_far, closed + open);
    let projected = year.projected.unwrap();
    assert_eq!(
        projected.to_come,
        Lines {
            came_in_minor: 6 * 180_000,
            spent_minor: 6 * 110_000,
            kept_minor: 6 * 15_000,
        }
    );
    let at_close = Lines {
        came_in_minor: 180_000,
        spent_minor: 118_600,
        kept_minor: 15_000,
    };
    assert_eq!(projected.lines, closed + at_close + projected.to_come);
}

#[test]
fn the_year_follows_the_plan_set_for_later() {
    let mut ledger = june(5);
    let before = projection(&ledger).year.projected.unwrap().to_come;
    let mut dearer = ledger.plan[0].versions[0].clone();
    dearer.applies_from = d("2026-10-01");
    dearer.amount_minor += 1_000;
    ledger.plan[0].versions.push(dearer);
    ledger
        .plan
        .push(item("Child benefit", PlanItemType::ExpectedIncome, 5_000));
    // The salary itself, planned: it is not counted twice.
    ledger
        .plan
        .push(item("Salary", PlanItemType::ExpectedIncome, 180_000));
    ledger.txs[0].plan_item = Some(item_id("Salary"));
    let after = projection(&ledger).year.projected.unwrap().to_come;
    // October, November and December.
    assert_eq!(after.spent_minor, before.spent_minor + 3_000);
    assert_eq!(after.came_in_minor, before.came_in_minor + 30_000);
}

#[test]
fn the_last_arrivals_say_what_comes_in() {
    let mut ledger = june(5);
    for tx in &mut ledger.txs {
        if tx.flow == crate::flow::Flow::Income && tx.booked_on >= d("2026-05-01") {
            tx.amount_minor = 200_000;
        }
    }
    let to_come = projection(&ledger).year.projected.unwrap().to_come;
    assert_eq!(to_come.came_in_minor, 6 * 200_000);
}

#[test]
fn without_a_main_income_only_the_last_period_of_a_year_projects_it() {
    let mut ledger = june(5);
    ledger.main_income = None;
    let found = projection(&ledger);
    assert!(found.close.is_some());
    assert_eq!(found.year.projected, None);
    assert_eq!(found.year.end, d("2026-12-31"));

    let mut december = normal();
    december.main_income = None;
    let year = projection(&december).year;
    assert_eq!((year.started, year.to_come), (3, 0));
    assert_eq!(year.projected.unwrap().to_come, Lines::default());
}

#[test]
fn a_year_is_the_periods_named_after_its_months() {
    // December's salary comes in November, so the year ends on 26 December.
    let year = projection(&normal()).year;
    assert_eq!((year.year, year.started, year.to_come), (2026, 2, 0));
    assert_eq!((year.start, year.end), (d("2026-10-28"), d("2026-12-26")));
}

#[test]
fn nothing_to_project_without_a_period() {
    let ledger = Ledger::new(d("2026-06-12"));
    assert_eq!(Analysis::new(&ledger, |_| true).projection(), None);
}

#[test]
fn instalments_to_come_are_expected_in_their_periods() {
    let mut ledger = june(5);
    let before = projection(&ledger);
    in_instalments(
        &mut ledger,
        &[
            ("2026-06-10", 5_000),
            ("2026-06-27", 5_000),
            ("2026-07-27", 5_000),
            ("2026-08-27", 5_000),
            ("2027-01-27", 5_000),
        ],
    );
    let after = projection(&ledger);
    let (was, close) = (before.close.unwrap(), after.close.unwrap());
    assert_eq!(close.spent_so_far_minor, was.spent_so_far_minor + 5_000);
    assert_eq!(close.fixed_to_come_minor, was.fixed_to_come_minor + 5_000);
    assert_eq!(close.unplanned_to_come_minor, was.unplanned_to_come_minor);
    assert_eq!(close.free_now_minor, was.free_now_minor - 10_000);
    let to_come = |projection: &Projection| projection.year.projected.unwrap().to_come;
    assert_eq!(
        to_come(&after).spent_minor,
        to_come(&before).spent_minor + 10_000
    );
}

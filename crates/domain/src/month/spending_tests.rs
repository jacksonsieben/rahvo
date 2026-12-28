use super::*;
use crate::category::{Categories, Mark, Own};
use crate::month::testing::{credit, d, expense, linked, normal, over, saving};

const GROCERIES: CategoryId = CategoryId::BuiltIn("groceries");
const EATING_OUT: CategoryId = CategoryId::BuiltIn("eating_out");
const HOUSING: CategoryId = CategoryId::BuiltIn("housing");
const RENT: CategoryId = CategoryId::BuiltIn("rent");

fn on(category: CategoryId, tx: Tx) -> Tx {
    Tx {
        category: Some(category),
        ..tx
    }
}

fn all(ledger: &Ledger) -> Analysis<'_> {
    Analysis::new(ledger, |_| true)
}

fn last(ledger: &Ledger) -> Spending {
    let analysis = all(ledger);
    analysis.spending(analysis.periods.len() - 1)
}

fn of(spending: &Spending, category: Option<CategoryId>) -> &CategorySpending {
    spending
        .categories
        .iter()
        .find(|found| found.category == category)
        .unwrap()
}

fn order(spending: &Spending) -> Vec<(Option<CategoryId>, i64)> {
    spending
        .categories
        .iter()
        .map(|category| (category.category, category.spent_minor))
        .collect()
}

/// Example 1 of the spec, in a calendar month.
#[test]
fn one_period_where_it_went() {
    let mut ledger = Ledger::new(d("2026-12-26"));
    let transfer = |tx: Tx| Tx {
        flow: Flow::Transfer,
        ..tx
    };
    ledger.txs = vec![
        credit("Northwind Ltd", "2026-12-01", 180_000),
        on(RENT, expense("2026-12-02", 70_000)),
        on(GROCERIES, expense("2026-12-03", 6_240)),
        on(GROCERIES, expense("2026-12-10", 4_810)),
        on(GROCERIES, expense("2026-12-17", 5_500)),
        on(GROCERIES, expense("2026-12-18", -1_200)),
        transfer(expense("2026-12-05", 50_000)),
        transfer(credit("Alex", "2026-12-05", 50_000)),
        saving("2026-12-06", 15_000),
        expense("2026-12-07", 320),
    ];
    let spending = last(&ledger);
    assert_eq!(spending.came_in_minor(), 180_000);
    assert_eq!(spending.spent_minor, 84_470 + 1_200);
    assert_eq!(spending.kept_minor, 15_000);
    assert_eq!(spending.left_minor(), 79_330);
    assert_eq!(
        order(&spending),
        [
            (Some(HOUSING), 70_000),
            (Some(GROCERIES), 15_350),
            (None, 320)
        ]
    );
    assert_eq!(of(&spending, Some(HOUSING)).parts, [(RENT, 70_000)]);
    assert_eq!(of(&spending, Some(GROCERIES)).parts, []);
    assert_eq!(of(&spending, Some(GROCERIES)).transactions.len(), 4);
}

/// Spec 06, "What counts": the two screens never disagree.
#[test]
fn it_adds_up_to_the_lines_of_the_month() {
    let mut ledger = over();
    // Money back on a bill, an unlinked saving, and its other side.
    ledger.txs.push(Tx {
        flow: Flow::Income,
        ..linked("Rent", "2026-12-10", -1_000)
    });
    ledger.txs.push(saving("2026-12-11", 2_500));
    ledger.txs.push(Tx {
        on_savings_account: true,
        ..saving("2026-12-11", -2_500)
    });
    // Taken out of savings, said by the side that left and by the one that arrived.
    for amount in [-4_000, 1_500] {
        ledger.txs.push(Tx {
            flow: Flow::Transfer,
            taken_from_savings: true,
            saved_into: None,
            ..expense("2026-12-12", -amount)
        });
    }
    let last = ledger.months().pop().unwrap().cascade;
    assert_eq!(last.taken_from_savings_minor, 5_500);
    for ledger in [normal(), ledger] {
        let analysis = all(&ledger);
        for (index, month) in ledger.months().iter().enumerate() {
            let spending = analysis.spending(index);
            let actual = |kind| -> i64 {
                month
                    .cascade
                    .items_of(kind)
                    .map(|item| item.actual_minor)
                    .sum()
            };
            assert_eq!(spending.came_in_minor(), month.cascade.income_minor);
            assert_eq!(
                spending.spent_minor,
                actual(PlanItemType::Fixed)
                    + actual(PlanItemType::Variable)
                    + month.cascade.unplanned_minor
            );
            assert_eq!(
                spending.kept_minor,
                actual(PlanItemType::Saving) + month.cascade.other_saving_minor
                    - month.cascade.taken_from_savings_minor
            );
            // The trend and the year say the same.
            let lines = analysis.lines_of(index);
            assert_eq!(lines.spent_minor, spending.spent_minor);
            assert_eq!(lines.kept_minor, spending.kept_minor);
            let by_category: i64 = spending.categories.iter().map(|c| c.spent_minor).sum();
            assert_eq!(by_category, spending.spent_minor);
        }
    }
}

#[test]
fn income_is_split_by_its_source() {
    let spending = last(&normal());
    assert_eq!(spending.main_income_minor, 245_000);
    assert_eq!(spending.other_income_minor, 4_500);
    assert_eq!(spending.income.len(), 2);
}

#[test]
fn no_category_is_never_hidden_and_a_refunded_one_sorts_last() {
    let mut ledger = Ledger::new(d("2026-12-20"));
    ledger.txs = vec![
        on(GROCERIES, expense("2026-12-01", 1_000)),
        on(EATING_OUT, expense("2026-12-02", -500)),
    ];
    assert_eq!(
        order(&last(&ledger)),
        [
            (Some(GROCERIES), 1_000),
            (None, 0),
            (Some(EATING_OUT), -500)
        ]
    );
}

#[test]
fn a_parent_adds_up_its_children_and_its_own() {
    let gym = Uuid::from_u128(1 << 64);
    let mut ledger = Ledger::new(d("2026-12-20"));
    ledger.categories = Categories {
        own: vec![Own {
            id: gym,
            name: "Gym".to_owned(),
            kind: CategoryKind::Expense,
            parent: Some(HOUSING),
            mark: Mark::Square,
            archived: false,
            merged: None,
        }],
        ..Categories::default()
    };
    ledger.txs = vec![
        on(RENT, expense("2026-12-01", 1_000)),
        on(HOUSING, expense("2026-12-02", 300)),
        on(CategoryId::Own(gym), expense("2026-12-03", 700)),
    ];
    let spending = last(&ledger);
    let housing = of(&spending, Some(HOUSING));
    assert_eq!(housing.spent_minor, 2_000);
    assert_eq!(
        housing.parts,
        [(RENT, 1_000), (CategoryId::Own(gym), 700), (HOUSING, 300)]
    );
}

/// Example 2 of the spec: day 12, with the six months before it.
fn eating_out(by_day_12: &[i64], so_far: i64) -> Ledger {
    let mut ledger = Ledger::new(d("2026-12-12"));
    let first = 12 - by_day_12.len();
    for (at, spent) in by_day_12.iter().enumerate() {
        let month = first + at;
        ledger.txs.extend([
            on(EATING_OUT, expense(&format!("2026-{month:02}-01"), 0)),
            on(EATING_OUT, expense(&format!("2026-{month:02}-12"), *spent)),
            // After day 12: not usual yet by then.
            on(EATING_OUT, expense(&format!("2026-{month:02}-13"), 40_000)),
        ]);
    }
    ledger
        .txs
        .push(on(EATING_OUT, expense("2026-12-10", so_far)));
    ledger
}

const SIX: [i64; 6] = [7_000, 8_500, 9_000, 9_500, 11_000, 6_000];

#[test]
fn an_open_period_is_compared_at_the_same_day() {
    let spending = last(&eating_out(&SIX, 18_000));
    let found = of(&spending, Some(EATING_OUT));
    assert_eq!(found.usual_minor, Some(8_750));
    assert!(found.above_usual);
    assert_eq!(spending.usual_minor, Some(8_750));
    // The open one is the last of six, so far.
    assert_eq!(
        found.recent_minor,
        [48_500, 49_000, 49_500, 51_000, 46_000, 18_000]
    );
    assert_eq!(of(&spending, None).usual_minor, Some(0));

    let little = last(&eating_out(&SIX, 13_700));
    assert!(!of(&little, Some(EATING_OUT)).above_usual);
}

#[test]
fn a_closed_period_is_compared_whole() {
    let ledger = eating_out(&SIX, 18_000);
    let analysis = all(&ledger);
    let november = analysis.spending(analysis.periods.len() - 2);
    // The five before it: 47, 48.5, 49, 49.5 and 51 thousand.
    assert_eq!(november.usual_minor, Some(49_000));
    assert_eq!(november.spent_minor, 46_000);
}

#[test]
fn nothing_is_usual_before_three_closed_periods() {
    let spending = last(&eating_out(&[7_000, 8_000], 90_000));
    assert_eq!(spending.usual_minor, None);
    assert_eq!(spending.usual_needs, 1);
    assert!(!of(&spending, Some(EATING_OUT)).above_usual);
    assert_eq!(last(&eating_out(&SIX, 1)).usual_needs, 0);
}

#[test]
fn a_first_period_without_its_start_is_partial_and_in_no_usual() {
    let mut ledger = eating_out(&[7_000, 8_000, 9_000], 1_000);
    assert_eq!(last(&ledger).usual_minor, Some(8_000));
    // Nothing on 1 September any more: the history starts on the 12th.
    ledger.txs.remove(0);
    let analysis = all(&ledger);
    let partial: Vec<bool> = analysis
        .periods
        .iter()
        .map(|period| analysis.is_partial(period))
        .collect();
    assert_eq!(partial, [true, false, false, false]);
    assert_eq!(analysis.spending(3).usual_minor, None);
    assert_eq!(analysis.spending(3).usual_needs, 1);
}

#[test]
fn only_the_transactions_looked_at_count() {
    let ledger = eating_out(&SIX, 18_000);
    let kept = ledger.txs.last().unwrap().id;
    let analysis = Analysis::new(&ledger, |tx| tx.id == kept);
    let spending = analysis.spending(analysis.periods.len() - 1);
    assert_eq!(spending.spent_minor, 18_000);
    // The periods stay; before the first of these there is no history.
    assert_eq!(analysis.periods.len(), 7);
    assert_eq!(spending.usual_needs, 3);
}

#[test]
fn names_add_up_whatever_their_case() {
    let named = |name: &str, minor| (name.to_owned(), minor);
    assert_eq!(
        by_name([
            named("Corner Market", 500),
            named("Blue Cafe", 900),
            named("CORNER MARKET", 600)
        ]),
        [named("Corner Market", 1_100), named("Blue Cafe", 900)]
    );
}

#[test]
fn several_periods_add_up_and_have_no_usual() {
    let ledger = eating_out(&SIX, 18_000);
    let analysis = all(&ledger);
    let last = analysis.periods.len() - 1;
    let added = analysis.added_up(last - 2..=last);
    assert_eq!(added.spent_minor, 51_000 + 46_000 + 18_000);
    let one_by_one: Lines = (last - 2..=last).map(|at| analysis.lines_of(at)).sum();
    assert_eq!(added.lines(), one_by_one);
    assert_eq!((added.usual_minor, added.usual_needs), (None, 0));
    let eating = of(&added, Some(EATING_OUT));
    assert_eq!(eating.usual_minor, None);
    assert!(!eating.above_usual && !eating.below_usual);
    assert_eq!(eating.transactions.len(), 7);
    assert_eq!(eating.recent_minor.len(), 6);
}

#[test]
fn a_category_is_below_its_usual_by_more_than_a_little() {
    let below = |so_far| {
        let spending = last(&eating_out(&SIX, so_far));
        of(&spending, Some(EATING_OUT)).below_usual
    };
    // Usually 87.50.
    assert!(below(7_750));
    assert!(!below(7_751));
    assert!(!below(0));
    // "No category" is something to fill in, not a habit.
    let mut ledger = eating_out(&SIX, 18_000);
    for tx in &mut ledger.txs {
        tx.category = None;
    }
    ledger.txs.last_mut().unwrap().amount_minor = -100;
    assert!(!of(&last(&ledger), None).below_usual);
}

#[test]
fn the_trend_is_the_last_twelve_periods() {
    let ledger = eating_out(&SIX, 18_000);
    let analysis = all(&ledger);
    let trend = analysis.trend();
    let spent: Vec<i64> = trend.iter().map(|one| one.lines.spent_minor).collect();
    assert_eq!(
        spent,
        [47_000, 48_500, 49_000, 49_500, 51_000, 46_000, 18_000]
    );
    assert_eq!(
        trend[6].categories,
        [(Some(EATING_OUT), 18_000, true), (None, 0, false)]
    );
    // Of whole periods, though the open one is on day 12.
    assert_eq!(analysis.usual_whole(), Some(48_750));
    assert_eq!(all(&eating_out(&[1, 2], 3)).usual_whole(), None);

    let mut long = Ledger::new(d("2026-12-12"));
    long.txs = vec![expense("2025-06-01", 100), expense("2026-12-01", 200)];
    assert_eq!(all(&long).trend().len(), TREND);
    assert_eq!(all(&long).trend()[0].index, 7);
}

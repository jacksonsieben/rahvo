//! The months of the approved design (docs/design/month), as a ledger.

use std::sync::atomic::{AtomicU64, Ordering};

use chrono::NaiveDate;
use uuid::Uuid;

use super::plan::{PlanItem, PlanItemType, PlanVersion};
use super::salary::{MainIncome, Payer};
use super::{Ledger, Tx};
use crate::flow::Flow;

pub fn d(date: &str) -> NaiveDate {
    date.parse().unwrap()
}

fn tx(on: &str, amount_minor: i64, flow: Flow, payer: &str) -> Tx {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    Tx {
        id: Uuid::from_u128(NEXT.fetch_add(1, Ordering::Relaxed).into()),
        booked_on: d(on),
        amount_minor,
        flow,
        plan_item: None,
        category: None,
        on_savings_account: false,
        on_meal_card: false,
        taken_from_savings: false,
        saved_into: None,
        payer: Payer {
            name: Some(payer.to_owned()),
            ..Payer::default()
        },
    }
}

/// The account [`unnamed`] credits are on.
pub const CURRENT_ACCOUNT: Uuid = Uuid::from_u128(0xacc0);

/// A credit whose bank names no payer: only its description says what it is.
pub fn unnamed(description: &str, on: &str, amount_minor: i64) -> Tx {
    Tx {
        payer: Payer {
            description: Some(description.to_owned()),
            account: Some(CURRENT_ACCOUNT),
            ..Payer::default()
        },
        ..credit("", on, amount_minor)
    }
}

pub fn credit(payer: &str, on: &str, amount_minor: i64) -> Tx {
    tx(on, amount_minor, Flow::Income, payer)
}

/// Money out; a negative amount is a refund.
pub fn expense(on: &str, spent_minor: i64) -> Tx {
    tx(on, -spent_minor, Flow::Expense, "A shop")
}

pub fn saving(on: &str, saved_minor: i64) -> Tx {
    tx(on, -saved_minor, Flow::Saving, "Alex")
}

pub fn item_id(name: &str) -> Uuid {
    let mut bytes = [0xff; 16];
    for (byte, letter) in bytes.iter_mut().zip(name.bytes()) {
        *byte = letter;
    }
    Uuid::from_bytes(bytes)
}

/// A payment of a plan item.
pub fn linked(item: &str, on: &str, paid_minor: i64) -> Tx {
    Tx {
        plan_item: Some(item_id(item)),
        ..expense(on, paid_minor)
    }
}

fn plan() -> Vec<PlanItem> {
    use PlanItemType::{Fixed, Saving, Variable};
    [
        ("Rent", Fixed, 85_000, Some(1)),
        ("Electricity and water", Fixed, 14_000, Some(3)),
        ("Phone", Fixed, 2_500, Some(5)),
        ("Transport pass", Fixed, 5_500, Some(8)),
        ("Gym", Fixed, 3_500, Some(15)),
        ("Streaming", Fixed, 1_500, Some(18)),
        ("Home insurance", Fixed, 12_000, Some(22)),
        ("Wise Jar", Saving, 20_000, Some(28)),
        ("Emergency fund", Saving, 10_000, Some(20)),
        ("Groceries", Variable, 40_000, None),
        ("Eating out", Variable, 12_000, None),
        ("Transport", Variable, 6_000, None),
        ("Personal", Variable, 8_000, None),
    ]
    .into_iter()
    .map(|(name, kind, amount_minor, due_day)| PlanItem {
        id: item_id(name),
        kind,
        versions: vec![PlanVersion {
            applies_from: d("2026-10-01"),
            name: name.to_owned(),
            amount_minor,
            due_day,
            active: true,
            categories: Vec::new(),
            account: None,
            before_plan: false,
            rhythm: None,
        }],
    })
    .collect()
}

/// 18 December 2026, day 22 of 30: €112.70 free now. November closed at −€80.00.
pub fn normal() -> Ledger {
    let mut ledger = Ledger::new(d("2026-12-18"));
    ledger.plan = plan();
    ledger.txs = vec![
        // November: 28 Oct to 26 Nov. The €35.00 of the design's October come as
        // income, so November is the first month here.
        credit("Northwind Ltd", "2026-10-28", 245_000),
        credit("Marketplace", "2026-10-30", 3_500),
        linked("Wise Jar", "2026-10-29", 20_000),
        linked("Rent", "2026-11-01", 85_000),
        linked("Electricity and water", "2026-11-03", 14_000),
        linked("Phone", "2026-11-05", 2_500),
        linked("Transport pass", "2026-11-08", 5_500),
        linked("Streaming", "2026-11-18", 1_500),
        linked("Emergency fund", "2026-11-20", 10_000),
        linked("Home insurance", "2026-11-22", 12_000),
        linked("Groceries", "2026-11-12", 45_500),
        linked("Eating out", "2026-11-14", 14_150),
        linked("Transport", "2026-11-15", 4_130),
        linked("Personal", "2026-11-16", 5_100),
        expense("2026-11-06", 22_000),
        expense("2026-11-13", 9_640),
        expense("2026-11-17", 2_280),
        expense("2026-11-21", 3_200),
        // December, up to the 18th.
        credit("Northwind Ltd", "2026-11-27", 245_000),
        credit("Marketplace", "2026-12-09", 4_500),
        linked("Wise Jar", "2026-11-28", 20_000),
        linked("Rent", "2026-12-01", 85_000),
        linked("Electricity and water", "2026-12-03", 13_240),
        linked("Phone", "2026-12-05", 2_500),
        linked("Transport pass", "2026-12-08", 5_500),
        linked("Gym", "2026-12-15", 3_500),
        linked("Streaming", "2026-12-18", 1_500),
        linked("Groceries", "2026-12-02", 14_000),
        linked("Groceries", "2026-12-14", 12_830),
        linked("Eating out", "2026-12-12", 14_150),
        linked("Transport", "2026-12-10", 2_200),
        linked("Personal", "2026-12-11", 3_500),
        expense("2026-12-04", 1_890),
        expense("2026-12-07", 2_400),
        expense("2026-12-12", 3_900),
        expense("2026-12-16", 650),
    ];
    ledger.main_income = Some(MainIncome {
        payer: ledger.txs[0].payer.clone(),
        expected_minor: 245_000,
        tolerance_pct: 25,
        expected_day: 27,
        window_days: 1,
        confirmed_on: d("2026-11-27"),
    });
    ledger
}

/// 22 December, after a car repair and a heavy fortnight: −€113.50.
pub fn over() -> Ledger {
    let mut ledger = normal();
    ledger.today = d("2026-12-22");
    ledger.txs.extend([
        linked("Home insurance", "2026-12-22", 12_000),
        linked("Emergency fund", "2026-12-20", 10_000),
        linked("Groceries", "2026-12-20", 17_790),
        linked("Transport", "2026-12-20", 1_600),
        linked("Personal", "2026-12-20", 2_700),
        expense("2026-12-19", 18_000),
    ]);
    ledger
}

/// Counts a card purchase of these amounts in instalments, one on each day: the
/// ones up to today happened.
pub fn in_instalments(ledger: &mut Ledger, all: &[(&str, i64)]) {
    for (on, minor) in all {
        let one = expense(on, *minor);
        if one.booked_on <= ledger.today {
            ledger.instalments.insert(one.id);
            ledger.txs.push(one);
        } else {
            ledger.to_come.push(one);
        }
    }
}

//! Paying a credit card (spec 07, "Paying the statement").

use chrono::NaiveDate;

use super::{
    Account, Card, Pool, Question, Reason, Rejection, Review, Total, Tx, Why,
    examples::{BPI, account, id, pair, to, tx},
    rule::{Action, Payee, Rule, Way},
};

const GOLD: u128 = 20;
const STORE: u128 = 21;

fn d(day: &str) -> NaiveDate {
    day.parse().unwrap()
}

/// A card that closed December at 400.00 and November at 350.00.
fn card(n: u128, synced: bool) -> Account {
    let total = |month: &str, closes_on: &str, total_minor| Total {
        month: d(month),
        closes_on: d(closes_on),
        total_minor,
    };
    Account {
        card: Some(Card {
            pays_from: Some(id(BPI)),
            payer_pct: 20,
            total_pct: 20,
            closed: vec![
                total("2026-11-01", "2026-11-27", 35_000),
                total("2026-12-01", "2026-12-27", 40_000),
            ],
            since: d("2026-10-01"),
        }),
        ..account(n, "EUR", None, synced)
    }
}

fn pool(cards: Vec<Account>, txs: Vec<Tx>) -> Pool {
    let mut accounts = vec![account(BPI, "EUR", None, true)];
    accounts.extend(cards);
    Pool {
        accounts,
        txs,
        today: d("2027-01-20"),
        ..Pool::default()
    }
}

fn paid(n: u32, on: &str, minor: i64) -> Tx {
    Tx {
        description: "PAG CARTAO GOLD".to_owned(),
        ..tx(n, BPI, on, -minor)
    }
}

fn change(pool: &mut Pool, change: impl Fn(&mut Card)) {
    for account in &mut pool.accounts {
        if let Some(card) = &mut account.card {
            change(card);
        }
    }
}

#[test]
fn the_usual_payment_is_paired_without_asking() {
    let mut pool = pool(
        vec![card(GOLD, true)],
        vec![
            paid(1, "2027-01-08", 40_000),
            tx(2, GOLD, "2027-01-09", 40_000),
        ],
    );
    let found = pool.matched();
    assert_eq!(found.transfers, [pair(1, 2, 95, None)]);
    assert!(found.questions.is_empty());
    let (pct, reasons) = pool.reasons(id(101), id(102)).unwrap();
    assert_eq!(pct, 95);
    let of = |why, pct| Reason { why, pct };
    assert_eq!(
        reasons,
        [
            of(Why::SameAmount, 40),
            of(Why::DaysApart(1), 15),
            of(Why::PaysCard, 20),
            of(Why::StatementTotal(d("2026-12-01")), 20),
        ]
    );

    change(&mut pool, |card| card.pays_from = None);
    let unsure = pair(1, 2, 75, Some(Review::Unsure));
    assert_eq!(pool.matched().transfers, [unsure]);
    // Each user may change what the signals are worth.
    change(&mut pool, |card| card.total_pct = 30);
    assert_eq!(pool.matched().transfers, [pair(1, 2, 85, None)]);
}

#[test]
fn only_the_last_closed_statement_counts() {
    // On its closing day the statement is still open: this pays the one before.
    for (on, minor, pct) in [
        ("2026-12-27", 35_000, 95),
        ("2026-12-27", 40_000, 75),
        ("2026-12-28", 40_000, 95),
        ("2026-12-28", 35_000, 75),
        ("2026-11-20", 35_000, 75),
    ] {
        let before = (d(on) - chrono::Days::new(1)).to_string();
        let pool = pool(
            vec![card(GOLD, true)],
            vec![paid(1, &before, minor), tx(2, GOLD, on, minor)],
        );
        let found = pool.matched().transfers;
        assert_eq!(found[0].confidence_pct, pct, "{minor} on {on}");
    }
}

#[test]
fn a_payment_booked_after_the_window_is_asked_about() {
    let mut late = pool(
        vec![card(GOLD, true)],
        vec![
            paid(1, "2027-01-08", 40_000),
            tx(2, GOLD, "2027-01-15", 40_000),
        ],
    );
    let found = late.matched();
    assert!(found.transfers.is_empty(), "never on its own");
    let [Question::Pair { choices, none, .. }] = found.questions.as_slice() else {
        panic!("{:?}", found.questions);
    };
    assert_eq!(none, &[(id(101), id(102))]);
    assert_eq!((choices[0].confidence_pct, choices[0].apart), (80, 7));

    late.rejections = vec![Rejection::Pair {
        debit: id(101),
        debit_account: id(BPI),
        credit: id(102),
        credit_account: id(GOLD),
    }];
    assert!(late.matched().questions.is_empty());

    // The same amount alone says nothing.
    late.rejections.clear();
    change(&mut late, |card| {
        card.pays_from = None;
        card.closed.clear();
    });
    assert!(late.matched().questions.is_empty());
}

#[test]
fn a_card_that_shows_no_payments_is_asked_about_once() {
    let mut pool = pool(
        vec![card(STORE, false), card(GOLD, false)],
        vec![
            paid(1, "2026-12-08", 35_000),
            paid(2, "2027-01-08", 40_000),
            tx(3, BPI, "2027-01-09", -2_000),
            // Before anyone knew of the cards.
            paid(4, "2026-09-08", 1_000),
        ],
    );
    let found = pool.matched();
    assert!(found.transfers.is_empty(), "an expense until answered");
    assert_eq!(
        found.questions,
        [Question::CardPayment {
            debits: vec![id(102), id(101)],
            cards: vec![id(GOLD), id(STORE)],
        }]
    );

    // "It paid Gold, always."
    pool.rules = vec![Rule {
        id: id(1),
        account: id(BPI),
        way: Way::Out,
        payee: Payee::new(None, Some("PAG CARTAO GOLD")).unwrap(),
        action: Action::TransferWith(id(GOLD)),
    }];
    let found = pool.matched();
    assert!(found.questions.is_empty());
    let mut sent: Vec<_> = found.transfers.iter().map(|one| one.sides).collect();
    sent.sort_by_key(|sides| format!("{sides:?}"));
    let expected = [to(1, GOLD, 100, None), to(2, GOLD, 100, None)].map(|one| one.sides);
    assert_eq!(sent, expected, "not the one from before the card");

    // "It isn't a card payment."
    pool.rules.clear();
    pool.rejections = [101, 102]
        .into_iter()
        .flat_map(|debit| {
            [GOLD, STORE].map(|card| Rejection::OneSided {
                tx: id(debit),
                account: id(card),
            })
        })
        .collect();
    assert!(pool.matched().questions.is_empty());
}

#[test]
fn without_a_card_account_nothing_is_asked() {
    let pool = pool(vec![], vec![paid(1, "2027-01-08", 40_000)]);
    let found = pool.matched();
    assert!(found.transfers.is_empty());
    assert!(found.questions.is_empty());
}

#[test]
fn a_synced_card_shows_its_payments_so_a_debit_alone_is_not_asked_about() {
    let pool = pool(vec![card(GOLD, true)], vec![paid(1, "2027-01-08", 40_000)]);
    assert!(pool.matched().questions.is_empty());
}

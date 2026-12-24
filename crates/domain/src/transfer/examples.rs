//! The examples of spec 03, in its order, and what they leave open. Accounts,
//! people and IBANs are invented.

use chrono::{DateTime, NaiveDate};
use uuid::Uuid;

use super::{Account, Conversion, Pool, Rejection, Review, Sides, Transfer, Tx, rates::Rate};

pub(super) const BPI: u128 = 1;
pub(super) const ACTIVO: u128 = 2;
pub(super) const WISE_EUR: u128 = 3;
pub(super) const WISE_BRL: u128 = 4;
pub(super) const JAR: u128 = 5;
pub(super) const CAIXA_BR: u128 = 6;

pub(super) const BPI_IBAN: &str = "PT50 0000 0001";
pub(super) const ACTIVO_IBAN: &str = "PT50 0000 0002";
pub(super) const FRIEND_IBAN: &str = "PT50 0000 9999";
pub(super) const CAIXA_IBAN: &str = "BR00 0000 7777";

pub(super) fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

pub(super) fn d(day: &str) -> NaiveDate {
    day.parse().unwrap()
}

pub(super) fn account(n: u128, currency: &str, iban: Option<&str>, synced: bool) -> Account {
    Account {
        id: id(n),
        currency: currency.to_owned(),
        iban: iban.map(str::to_owned),
        seen_from: synced.then(|| d("2026-01-01")),
        tracked: true,
        card: None,
    }
}

/// The spec's accounts, on 10 December, without a transaction.
pub(super) fn pool() -> Pool {
    Pool {
        accounts: vec![
            account(BPI, "EUR", Some(BPI_IBAN), true),
            account(ACTIVO, "EUR", Some(ACTIVO_IBAN), true),
            account(WISE_EUR, "EUR", None, true),
            account(WISE_BRL, "BRL", None, true),
            account(JAR, "EUR", None, true),
            account(CAIXA_BR, "BRL", Some(CAIXA_IBAN), false),
        ],
        own_names: vec!["Alex Doe".to_owned()],
        today: d("2026-12-10"),
        ..Pool::default()
    }
}

/// Transaction `n`; the bank reported them in this order.
pub(super) fn tx(n: u32, account: u128, on: &str, amount_minor: i64) -> Tx {
    Tx {
        id: id(100 + u128::from(n)),
        account: id(account),
        booked_on: d(on),
        value_on: None,
        amount_minor,
        description: String::new(),
        counterparty_name: None,
        counterparty_iban: None,
        conversion: Conversion::default(),
        references: Vec::new(),
        seen_at: DateTime::from_timestamp(n.into(), 0).unwrap(),
    }
}

pub(super) fn with_iban(tx: Tx, iban: &str) -> Tx {
    Tx {
        counterparty_iban: Some(iban.to_owned()),
        ..tx
    }
}

pub(super) fn named(tx: Tx, name: &str) -> Tx {
    Tx {
        counterparty_name: Some(name.to_owned()),
        ..tx
    }
}

pub(super) fn pair(
    debit: u128,
    credit: u128,
    confidence_pct: u32,
    review: Option<Review>,
) -> Transfer {
    Transfer {
        sides: Sides::Pair {
            debit: id(100 + debit),
            credit: id(100 + credit),
        },
        confidence_pct,
        review,
        rule: None,
    }
}

pub(super) fn to(
    debit: u128,
    account: u128,
    confidence_pct: u32,
    review: Option<Review>,
) -> Transfer {
    Transfer {
        sides: Sides::To {
            debit: id(100 + debit),
            account: id(account),
        },
        confidence_pct,
        review,
        rule: None,
    }
}

fn from(credit: u128, account: u128) -> Transfer {
    Transfer {
        sides: Sides::From {
            credit: id(100 + credit),
            account: id(account),
        },
        confidence_pct: 95,
        review: None,
        rule: None,
    }
}

/// What is found, which must not depend on the order the data came in.
fn found(pool: &Pool) -> Vec<Transfer> {
    let found = pool.matched().transfers;
    let mut turned = pool.clone();
    turned.txs.reverse();
    turned.accounts.reverse();
    let mut again = turned.matched().transfers;
    let key = |t: &Transfer| format!("{t:?}");
    let mut sorted = found.clone();
    sorted.sort_by_key(key);
    again.sort_by_key(key);
    assert_eq!(sorted, again, "the order of the data changed the result");
    found
}

fn plain_case() -> Pool {
    Pool {
        txs: vec![
            with_iban(tx(1, BPI, "2026-12-02", -50_000), ACTIVO_IBAN),
            with_iban(tx(2, ACTIVO, "2026-12-02", 50_000), BPI_IBAN),
        ],
        ..pool()
    }
}

#[test]
fn example_1_the_plain_case() {
    assert_eq!(found(&plain_case()), [pair(1, 2, 100, None)]);
}

#[test]
fn example_2_two_equal_transfers_on_the_same_day() {
    let credit = |n| named(tx(n, WISE_EUR, "2026-12-05", 5_000), "DOE, ALEX");
    let mut pool = Pool {
        txs: vec![
            tx(1, BPI, "2026-12-05", -5_000),
            tx(2, BPI, "2026-12-05", -5_000),
            credit(3),
            credit(4),
        ],
        ..pool()
    };
    // Twins: not ambiguous, only not sure enough. In the bank's order.
    let unsure = Some(Review::Unsure);
    assert_eq!(
        found(&pool),
        [pair(1, 3, 70, unsure), pair(2, 4, 70, unsure)]
    );

    // Sure enough, twins count without asking.
    for tx in &mut pool.txs[..2] {
        tx.counterparty_iban = Some(ACTIVO_IBAN.to_owned());
    }
    for tx in &mut pool.txs[2..] {
        tx.account = id(ACTIVO);
    }
    assert_eq!(found(&pool), [pair(1, 3, 100, None), pair(2, 4, 100, None)]);
}

#[test]
fn example_3_two_equal_amounts_and_one_is_not_a_transfer() {
    let mut pool = Pool {
        txs: vec![
            named(
                with_iban(tx(1, BPI, "2026-12-05", -5_000), FRIEND_IBAN),
                "Rui",
            ),
            tx(2, BPI, "2026-12-05", -5_000),
            tx(3, WISE_EUR, "2026-12-05", 5_000),
        ],
        ..pool()
    };
    assert_eq!(found(&pool), [pair(2, 3, 60, Some(Review::Unsure))]);

    // Without the friend's IBAN both fit as well, and they are no twins.
    pool.txs[0].counterparty_iban = None;
    assert_eq!(found(&pool), [pair(1, 3, 60, Some(Review::Ambiguous))]);
}

#[test]
fn example_4_the_transfer_that_arrives_days_later() {
    let debit = with_iban(tx(1, BPI, "2026-11-27", -100_000), ACTIVO_IBAN);
    let mut pool = Pool {
        txs: vec![debit],
        today: d("2026-11-27"),
        ..pool()
    };
    assert_eq!(found(&pool), [to(1, ACTIVO, 90, None)]);
    pool.today = d("2026-12-02");
    assert_eq!(found(&pool), [to(1, ACTIVO, 90, None)]);
    pool.today = d("2026-12-03");
    let overdue = to(1, ACTIVO, 90, Some(Review::NotArrived));
    assert_eq!(found(&pool), [overdue]);

    pool.txs
        .push(with_iban(tx(2, ACTIVO, "2026-12-01", 100_000), BPI_IBAN));
    assert_eq!(found(&pool), [pair(1, 2, 100, None)]);
}

fn across_currencies() -> Pool {
    let mut pool = Pool {
        txs: vec![
            tx(1, WISE_EUR, "2026-12-08", -20_000),
            tx(2, WISE_BRL, "2026-12-08", 123_640),
        ],
        ..pool()
    };
    pool.rates
        .add(d("2026-12-08"), "BRL", Rate::parse("6.2").unwrap());
    pool
}

#[test]
fn example_5_across_currencies() {
    // By the reference rate alone it is asked once.
    let mut pool = across_currencies();
    assert_eq!(found(&pool), [pair(1, 2, 50, Some(Review::Unsure))]);

    // The two balances of one profile carry the same reference.
    for tx in &mut pool.txs {
        tx.references = vec!["BALANCE-0042".to_owned()];
    }
    assert_eq!(found(&pool), [pair(1, 2, 100, None)]);
}

#[test]
fn example_6_to_an_external_own_account() {
    let mut pool = Pool {
        txs: vec![with_iban(
            tx(1, WISE_BRL, "2026-12-10", -300_000),
            CAIXA_IBAN,
        )],
        ..pool()
    };
    assert_eq!(found(&pool), [to(1, CAIXA_BR, 95, None)]);
    // It never arrives anywhere Rahvo looks, however long ago it was.
    pool.today = d("2027-06-01");
    assert_eq!(found(&pool), [to(1, CAIXA_BR, 95, None)]);

    // Not declared, it is an expense.
    pool.accounts.retain(|account| account.id != id(CAIXA_BR));
    assert_eq!(found(&pool), []);
}

#[test]
fn example_7_undo() {
    let mut pool = plain_case();
    pool.rejections.push(Rejection::Pair {
        debit: id(101),
        debit_account: id(BPI),
        credit: id(102),
        credit_account: id(ACTIVO),
    });
    // Nor is the debit then on its way to the account its IBAN names.
    assert_eq!(found(&pool), []);

    pool.rejections.clear();
    assert_eq!(found(&pool), [pair(1, 2, 100, None)]);
}

/* ------------------------------------------- what the examples leave open */

#[test]
fn after_an_undo_the_other_candidates_are_offered() {
    let mut pool = plain_case();
    pool.txs
        .push(with_iban(tx(3, ACTIVO, "2026-12-03", 50_000), BPI_IBAN));
    // A day later and as sure: which one is it?
    assert_eq!(found(&pool)[0], pair(1, 2, 100, Some(Review::Ambiguous)));
    pool.rejections.push(Rejection::Pair {
        debit: id(101),
        debit_account: id(BPI),
        credit: id(102),
        credit_account: id(ACTIVO),
    });
    assert_eq!(found(&pool), [pair(1, 3, 100, None)]);
}

#[test]
fn money_that_went_elsewhere_is_no_pair_with_what_arrives_there() {
    let mut pool = plain_case();
    pool.rejections.push(Rejection::OneSided {
        tx: id(101),
        account: id(ACTIVO),
    });
    assert_eq!(found(&pool), []);
}

#[test]
fn money_in_from_an_external_own_account_is_a_transfer() {
    let mut pool = Pool {
        txs: vec![with_iban(
            tx(1, WISE_BRL, "2026-12-10", 300_000),
            CAIXA_IBAN,
        )],
        ..pool()
    };
    assert_eq!(found(&pool), [from(1, CAIXA_BR)]);
    pool.rejections.push(Rejection::OneSided {
        tx: id(101),
        account: id(CAIXA_BR),
    });
    assert_eq!(found(&pool), []);

    // A synced account would have shown the money leaving.
    pool.rejections.clear();
    pool.txs = vec![with_iban(tx(1, ACTIVO, "2026-12-10", 50_000), BPI_IBAN)];
    assert_eq!(found(&pool), []);
}

#[test]
fn what_an_account_never_showed_is_not_missing() {
    // The bank gave ActivoBank's history only from December on.
    let mut pool = Pool {
        txs: vec![
            with_iban(tx(1, BPI, "2026-06-02", -50_000), ACTIVO_IBAN),
            with_iban(tx(2, BPI, "2026-06-20", 7_000), ACTIVO_IBAN),
        ],
        ..pool()
    };
    pool.accounts[1].seen_from = Some(d("2026-12-01"));
    assert_eq!(found(&pool), [to(1, ACTIVO, 95, None), from(2, ACTIVO)]);
}

#[test]
fn the_window_goes_from_a_day_before_to_five_after() {
    for (on, expected) in [
        ("2026-11-30", None),
        ("2026-12-01", Some(45 + 60)),
        ("2026-12-02", Some(60 + 60)),
        ("2026-12-07", Some(45 + 60)),
        ("2026-12-08", None),
    ] {
        let mut pool = plain_case();
        pool.txs[1].booked_on = d(on);
        let paired = found(&pool)
            .iter()
            .any(|t| matches!(t.sides, Sides::Pair { .. }));
        assert_eq!(paired, expected.is_some(), "{on}");
    }
    // The value dates decide when both have one.
    let mut pool = plain_case();
    pool.txs[1].booked_on = d("2026-12-09");
    for tx in &mut pool.txs {
        tx.value_on = Some(d("2026-12-02"));
    }
    assert_eq!(found(&pool), [pair(1, 2, 100, None)]);
}

#[test]
fn each_signal_has_its_weight() {
    let base = || Pool {
        txs: vec![
            tx(1, BPI, "2026-12-02", -50_000),
            tx(2, ACTIVO, "2026-12-02", 50_000),
        ],
        ..pool()
    };
    let score = |change: &dyn Fn(&mut Vec<Tx>)| {
        let mut pool = base();
        change(&mut pool.txs);
        found(&pool).first().map(|t| t.confidence_pct)
    };
    assert_eq!(score(&|_| {}), Some(60));
    assert_eq!(score(&|t| t[1].booked_on = d("2026-12-03")), Some(55));
    assert_eq!(score(&|t| t[1].booked_on = d("2026-12-05")), Some(50));
    // Below a half it is not suggested.
    assert_eq!(score(&|t| t[1].booked_on = d("2026-12-06")), None);
    let iban = |iban: &str| Some(iban.to_owned());
    assert_eq!(
        score(&|t| t[0].counterparty_iban = iban(ACTIVO_IBAN)),
        Some(90)
    );
    assert_eq!(
        score(&|t| t[1].counterparty_iban = iban(BPI_IBAN)),
        Some(90)
    );
    // A collection IBAN is a penalty, not the end of it.
    assert_eq!(
        score(&|t| {
            t[0].counterparty_iban = iban(FRIEND_IBAN);
            t[1].counterparty_iban = iban(BPI_IBAN);
        }),
        Some(60)
    );
    // Another account of one's own is no penalty.
    assert_eq!(
        score(&|t| t[0].counterparty_iban = iban(CAIXA_IBAN)),
        Some(60)
    );
    assert_eq!(
        score(&|t| t[0].counterparty_name = Some("alex DOE".into())),
        Some(70)
    );
    assert_eq!(score(&|t| t[0].description = "TRF 0042".into()), Some(65));
}

#[test]
fn the_same_currency_matches_to_the_cent_and_never_in_one_account() {
    let mut pool = plain_case();
    pool.txs[1].amount_minor = 49_950;
    assert_eq!(found(&pool), [to(1, ACTIVO, 90, Some(Review::NotArrived))]);

    let mut pool = plain_case();
    for tx in &mut pool.txs {
        tx.account = id(BPI);
        tx.counterparty_iban = None;
    }
    assert_eq!(found(&pool), []);
}

#[test]
fn what_the_provider_says_of_the_exchange_comes_before_the_reference_rate() {
    let paired = |conversion: Conversion, on_debit: bool| {
        let mut pool = across_currencies();
        // By the reference rate, 1 236.40 BRL is about 200 EUR.
        pool.txs[usize::from(!on_debit)].conversion = conversion;
        !found(&pool).is_empty()
    };
    let rate = |unit: &str, rate: &str| Conversion {
        rate: Some((unit.to_owned(), Rate::parse(rate).unwrap())),
        instructed: None,
    };
    let asked = |currency: &str, minor| Conversion {
        rate: None,
        instructed: Some((currency.to_owned(), minor)),
    };
    for on_debit in [true, false] {
        assert!(paired(rate("EUR", "6.19"), on_debit));
        assert!(paired(rate("BRL", "0.1615"), on_debit));
        assert!(!paired(rate("EUR", "5"), on_debit));
        assert!(!paired(rate("BRL", "0.25"), on_debit));
        // About neither of the two currencies: the reference rate decides.
        assert!(paired(rate("USD", "0.9"), on_debit));
    }
    assert!(paired(asked("BRL", 123_640), true));
    assert!(!paired(asked("BRL", 200_000), true));
    assert!(paired(asked("EUR", 20_000), false));

    // With no rate at all there is no telling.
    let mut pool = across_currencies();
    pool.rates = Default::default();
    assert_eq!(found(&pool), []);
}

#[test]
fn balances_that_share_an_iban_are_told_apart_by_currency() {
    let mut pool = pool();
    for index in [2, 3] {
        pool.accounts[index].iban = Some("BE00 0000 0003".to_owned());
    }
    pool.txs = vec![with_iban(
        tx(1, BPI, "2026-12-09", -1_000),
        "BE00 0000 0003",
    )];
    assert_eq!(found(&pool), [to(1, WISE_EUR, 90, None)]);
    // Its own IBAN is not another account.
    pool.accounts.remove(3);
    pool.txs[0].account = id(WISE_EUR);
    assert_eq!(found(&pool), []);
}

#[test]
fn a_transaction_is_in_one_transfer_at_most() {
    // Ten a day, all alike but for their day, over months.
    let mut pool = pool();
    let start = d("2024-01-01");
    for n in 0..1_000 {
        let on = (start + chrono::Days::new((n / 10).into())).to_string();
        pool.txs.push(tx(2 * n, BPI, &on, -5_000));
        pool.txs.push(tx(2 * n + 1, JAR, &on, 5_000));
    }
    let mut seen = std::collections::HashSet::new();
    for transfer in pool.matched().transfers {
        let Sides::Pair { debit, credit } = transfer.sides else {
            panic!("no IBAN here")
        };
        assert!(seen.insert(debit) && seen.insert(credit));
    }
    assert_eq!(seen.len(), 2_000);
}

#[test]
fn an_untracked_account_is_still_the_other_side() {
    let with_tracked = |bpi, activo| {
        let mut pool = Pool {
            txs: vec![
                tx(1, BPI, "2026-12-02", -50_000),
                tx(2, ACTIVO, "2026-12-02", 50_000),
            ],
            ..pool()
        };
        pool.accounts[0].tracked = bpi;
        pool.accounts[1].tracked = activo;
        pool.matched()
    };
    let asked = with_tracked(true, true);
    assert_eq!(asked.questions.len(), 1);
    assert_eq!(with_tracked(true, false), asked);
    // Neither side counts in the month: found, but nobody is asked.
    let apart = with_tracked(false, false);
    assert_eq!(apart.transfers, asked.transfers);
    assert_eq!(apart.questions, []);
}

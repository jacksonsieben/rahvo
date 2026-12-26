//! Rules, and what is asked (spec 03, "The review queue"). The accounts and
//! people are the ones of `examples`.

use uuid::Uuid;

use super::{
    Pool, Question, Rejection, Review, Sides, Transfer, Tx,
    examples::*,
    rule::{Action, Payee, Rule, Way},
};

const TOP_UP: &str = "Top-up 0512";

fn t(n: u128) -> Uuid {
    id(100 + n)
}

fn described(tx: Tx, description: &str) -> Tx {
    Tx {
        description: description.to_owned(),
        ..tx
    }
}

fn rule(n: u128, description: &str, action: Action) -> Rule {
    Rule {
        id: id(n),
        account: id(BPI),
        way: Way::Out,
        payee: Payee::new(None, Some(description)).unwrap(),
        action,
    }
}

fn ruled(sides: Sides, by: u128, review: Option<Review>) -> Transfer {
    Transfer {
        sides,
        confidence_pct: 100,
        review,
        rule: Some(id(by)),
    }
}

/// 50 from BPI to Wise, by amount and day only.
fn top_up() -> Pool {
    Pool {
        txs: vec![
            described(tx(1, BPI, "2026-12-05", -5_000), TOP_UP),
            tx(2, WISE_EUR, "2026-12-05", 5_000),
        ],
        ..pool()
    }
}

fn two_sides() -> Sides {
    Sides::Pair {
        debit: t(1),
        credit: t(2),
    }
}

#[test]
fn a_rule_pairs_without_asking() {
    let mut pool = top_up();
    assert_eq!(pool.matched().questions.len(), 1);
    pool.rules = vec![rule(1, "Top-up", Action::TransferWith(id(WISE_EUR)))];
    let matched = pool.matched();
    assert_eq!(matched.transfers, [ruled(two_sides(), 1, None)]);
    assert_eq!(matched.questions, []);

    // The rule is about money out of its own account only.
    pool.rules[0].account = id(ACTIVO);
    assert_eq!(pool.matched().questions.len(), 1);
}

#[test]
fn a_rule_looks_for_the_credit_only_on_its_account() {
    let mut pool = top_up();
    pool.rules = vec![rule(1, "Top-up", Action::TransferWith(id(ACTIVO)))];
    let on_its_way = Sides::To {
        debit: t(1),
        account: id(ACTIVO),
    };
    assert_eq!(pool.matched().transfers, [ruled(on_its_way, 1, None)]);
    // Too late, it is asked about even so.
    pool.today = d("2026-12-11");
    let late = pool.matched();
    assert_eq!(
        late.transfers,
        [ruled(on_its_way, 1, Some(Review::NotArrived))]
    );
    assert_eq!(late.questions.len(), 1);
    // An account where nothing is seen has nothing to wait for.
    pool.rules[0].action = Action::TransferWith(id(CAIXA_BR));
    assert_eq!(pool.matched().transfers[0].review, None);
}

#[test]
fn the_first_rule_that_fits_decides() {
    let mut pool = top_up();
    let never = rule(1, "Top-up", Action::NeverTransfer);
    let transfer = rule(2, "Top-up", Action::TransferWith(id(WISE_EUR)));
    pool.rules = vec![never.clone(), transfer.clone()];
    assert_eq!(pool.matched(), super::Matched::default());
    pool.rules = vec![transfer, never];
    assert_eq!(pool.matched().transfers, [ruled(two_sides(), 2, None)]);
}

#[test]
fn a_rule_leaves_alone_what_the_user_said_is_no_transfer() {
    let mut pool = top_up();
    pool.rules = vec![rule(1, "Top-up", Action::TransferWith(id(WISE_EUR)))];
    pool.rejections = vec![Rejection::Pair {
        debit: t(1),
        debit_account: id(BPI),
        credit: t(2),
        credit_account: id(WISE_EUR),
    }];
    assert_eq!(pool.matched(), super::Matched::default());
}

#[test]
fn a_rule_knows_the_money_the_next_time() {
    let next = described(tx(9, BPI, "2027-01-04", -7_000), "TOP-UP 0401");
    let other = described(tx(9, BPI, "2027-01-04", -7_000), "Card top");
    let by_text = Payee::of(&top_up().txs[0]).unwrap();
    assert_eq!(by_text, Payee::Description("Top-up".to_owned()));
    assert!(by_text.fits(&next));
    assert!(!by_text.fits(&other));

    let named = with_iban(other, FRIEND_IBAN);
    let by_iban = Payee::of(&named).unwrap();
    assert_eq!(by_iban, Payee::Iban("PT5000009999".to_owned()));
    assert!(by_iban.fits(&named));
    assert!(!by_iban.fits(&next));
    assert_eq!(Payee::of(&described(next, "0401")), None);
}

#[test]
fn twins_are_one_question() {
    let pool = Pool {
        txs: vec![
            tx(1, BPI, "2026-12-05", -5_000),
            tx(2, BPI, "2026-12-05", -5_000),
            tx(3, WISE_EUR, "2026-12-05", 5_000),
            tx(4, WISE_EUR, "2026-12-05", 5_000),
        ],
        ..pool()
    };
    let questions = pool.matched().questions;
    let [
        Question::Pair {
            ambiguous: false,
            choices,
            none,
        },
    ] = questions.as_slice()
    else {
        panic!("{questions:?}");
    };
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].pairs, [(t(1), t(3)), (t(2), t(4))]);
    // "No" is about every way to pair them, or they would be asked again.
    assert_eq!(none.len(), 4);
}

#[test]
fn an_ambiguous_pair_shows_what_else_fits() {
    let pool = Pool {
        txs: vec![
            described(tx(1, BPI, "2026-12-05", -5_000), "Dinner"),
            described(tx(2, BPI, "2026-12-05", -5_000), "Wallet"),
            tx(3, WISE_EUR, "2026-12-05", 5_000),
        ],
        ..pool()
    };
    let questions = pool.matched().questions;
    let [
        Question::Pair {
            ambiguous: true,
            choices,
            none,
        },
    ] = questions.as_slice()
    else {
        panic!("{questions:?}");
    };
    let pairs: Vec<_> = choices.iter().map(|choice| choice.pairs.clone()).collect();
    assert_eq!(pairs, [[(t(1), t(3))], [(t(2), t(3))]]);
    assert_eq!(none.len(), 2);
}

#[test]
fn money_that_never_arrived_offers_what_did() {
    let mut pool = Pool {
        txs: vec![
            with_iban(tx(1, BPI, "2026-11-20", -10_000), ACTIVO_IBAN),
            // Another amount, too early, after a fee, and late but whole.
            tx(2, ACTIVO, "2026-11-22", 4_000),
            tx(3, ACTIVO, "2026-11-10", 10_000),
            tx(4, ACTIVO, "2026-11-23", 9_900),
            tx(5, ACTIVO, "2026-12-01", 10_000),
        ],
        ..pool()
    };
    let asked = Question::NotArrived {
        debit: t(1),
        account: id(ACTIVO),
        credits: vec![t(5), t(4)],
    };
    assert_eq!(pool.matched().questions, std::slice::from_ref(&asked));

    // "Wait longer": on its way again until that day has gone by.
    pool.waits.insert(t(1), pool.today);
    let waiting = pool.matched();
    assert_eq!(waiting.questions, []);
    assert_eq!(waiting.transfers, [to(1, ACTIVO, 90, None)]);
    pool.today = pool.today.succ_opt().unwrap();
    assert_eq!(pool.matched().questions, [asked]);
}

#[test]
fn an_unknown_account_in_ones_own_name_is_asked_about_once() {
    const UNKNOWN: &str = "PT50 0000 0000 0000 1234";
    let sent = |n, on| named(with_iban(tx(n, BPI, on, -20_000), UNKNOWN), "ALEX DOE");
    let mut pool = Pool {
        txs: vec![
            sent(1, "2026-12-01"),
            sent(2, "2026-12-03"),
            named(
                with_iban(tx(3, BPI, "2026-12-04", -900), FRIEND_IBAN),
                "Rui",
            ),
        ],
        ..pool()
    };
    let iban = "PT500000000000001234";
    assert_eq!(
        pool.matched().questions,
        [Question::OwnAccount {
            iban: iban.to_owned(),
            debits: vec![t(2), t(1)],
        }]
    );

    let mut declared = pool.clone();
    declared
        .accounts
        .push(account(7, "EUR", Some(UNKNOWN), false));
    assert_eq!(
        declared.matched().transfers,
        [to(1, 7, 95, None), to(2, 7, 95, None)]
    );
    assert_eq!(declared.matched().questions, []);

    pool.declined_ibans = vec![iban.to_owned()];
    assert_eq!(pool.matched(), super::Matched::default());
}

/* ------------------------------------------- savings no bank tells about */

const POUPEUP: u128 = 7;

/// A rule about money of ACTIVO that says `text`, and PoupeUp on the other side.
fn savings_rule(n: u128, way: Way, text: &str) -> Rule {
    Rule {
        account: id(ACTIVO),
        way,
        ..rule(n, text, Action::TransferWith(id(POUPEUP)))
    }
}

/// Money put aside in PoupeUp and taken back from it. The bank tells nothing of
/// that account, which is kept by hand, and gives no IBAN.
fn savings() -> Pool {
    let mut pool = Pool {
        txs: vec![
            described(tx(1, ACTIVO, "2026-12-01", -20_000), "TRF P PoupeUp Ferias"),
            described(tx(2, ACTIVO, "2026-12-05", 5_000), "TRF DE PoupeUp Ferias"),
            described(tx(3, ACTIVO, "2026-12-06", -5_000), "TRF P Rui"),
            described(tx(4, ACTIVO, "2026-12-07", 7_000), "TRF DE Rui"),
        ],
        ..pool()
    };
    pool.accounts.push(account(POUPEUP, "EUR", None, false));
    pool
}

fn put_aside() -> Sides {
    Sides::To {
        debit: t(1),
        account: id(POUPEUP),
    }
}

fn taken_back() -> Sides {
    Sides::From {
        credit: t(2),
        account: id(POUPEUP),
    }
}

#[test]
fn a_rule_goes_both_ways() {
    let mut pool = savings();
    // Nothing of it is suspected, nor asked.
    assert_eq!(pool.matched(), super::Matched::default());
    pool.rules = vec![
        savings_rule(1, Way::Out, "TRF P PoupeUp*"),
        savings_rule(2, Way::In, "TRF DE PoupeUp*"),
    ];
    let matched = pool.matched();
    assert_eq!(
        matched.transfers,
        [ruled(put_aside(), 1, None), ruled(taken_back(), 2, None)]
    );
    assert_eq!(matched.questions, []);

    // One that would fit both ways is only about its own.
    pool.rules = vec![savings_rule(1, Way::In, "TRF * PoupeUp*")];
    assert_eq!(pool.matched().transfers, [ruled(taken_back(), 1, None)]);

    // "Not this one."
    pool.rejections = vec![Rejection::OneSided {
        tx: t(2),
        account: id(POUPEUP),
    }];
    assert_eq!(pool.matched(), super::Matched::default());
}

#[test]
fn a_rule_about_money_in_finds_where_it_left() {
    let mut pool = top_up();
    pool.txs[1].description = "Money added".to_owned();
    let money_in = |action| Rule {
        account: id(WISE_EUR),
        way: Way::In,
        ..rule(1, "Money added", action)
    };
    pool.rules = vec![money_in(Action::TransferWith(id(BPI)))];
    assert_eq!(pool.matched().transfers, [ruled(two_sides(), 1, None)]);
    pool.rules = vec![money_in(Action::NeverTransfer)];
    assert_eq!(pool.matched(), super::Matched::default());
}

#[test]
fn what_the_person_says_comes_before_the_rules() {
    let mut pool = savings();
    pool.rules = vec![savings_rule(1, Way::Out, "TRF P PoupeUp*")];
    pool.said = [(t(1), id(POUPEUP)), (t(2), id(POUPEUP))].into();
    // No other side to find: it stays as the person said it, not as a rule does.
    assert_eq!(pool.matched(), super::Matched::default());
}

#[test]
fn the_other_side_of_what_the_person_said_is_found() {
    let mut pool = top_up();
    let both = super::Matched {
        said: vec![(t(1), t(2))],
        ..super::Matched::default()
    };
    // Said of the debit, even after a "no" to this very pair.
    pool.said = [(t(1), id(WISE_EUR))].into();
    assert_eq!(pool.matched(), both);
    pool.rejections = vec![Rejection::Pair {
        debit: t(1),
        debit_account: id(BPI),
        credit: t(2),
        credit_account: id(WISE_EUR),
    }];
    assert_eq!(pool.matched(), both);
    // Said of the credit.
    pool.said = [(t(2), id(BPI))].into();
    assert_eq!(pool.matched().said, [(t(2), t(1))]);
    // Not there yet: nothing is asked, and it is found once it is.
    pool.said = [(t(1), id(WISE_EUR))].into();
    let credit = pool.txs.pop().unwrap();
    assert_eq!(pool.matched(), super::Matched::default());
    pool.txs.push(credit);
    assert_eq!(pool.matched(), both);
    // In another account, it is no other side.
    pool.said = [(t(1), id(ACTIVO))].into();
    assert_eq!(pool.matched(), super::Matched::default());
}

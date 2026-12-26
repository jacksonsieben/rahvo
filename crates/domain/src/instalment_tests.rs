use super::interest::{RATE_MAX, TAX_MAX};
use super::*;
use crate::card::{Moves, Owed, Statement, Status, Terms, owed, statements};

fn day(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

/// Closes on the 27th.
fn calendar() -> Calendar {
    Calendar {
        terms: Some(Terms {
            closing_day: 27,
            due_day: 10,
        }),
        moves: Moves::new(),
    }
}

fn bought(n: u128, on: &str, amount_minor: i64, description: &str) -> Purchase {
    Purchase {
        id: Uuid::from_u128(n),
        on: day(on),
        booked_on: day(on),
        amount_minor,
        description: description.to_owned(),
        counterparty: None,
    }
}

const PLAN: Uuid = Uuid::from_u128(0xabc0_0000);

fn split(count: u32, total_minor: i64, first: &str) -> Plan {
    Plan {
        id: PLAN,
        transaction: Uuid::from_u128(1),
        split: Some(Split {
            count,
            total_minor,
            first: day(first),
            interest: None,
        }),
        ended: None,
        corrections: BTreeMap::new(),
    }
}

fn by_lines(n: u128) -> Plan {
    Plan {
        split: None,
        transaction: Uuid::from_u128(n),
        ..split(2, 0, "2026-10-01")
    }
}

fn of(plans: &[Plan], purchases: &[Purchase], today: &str) -> Instalments {
    Instalments::of(plans, &HashSet::new(), purchases, &calendar(), day(today))
}

/// Of each instalment: its number, its day, its amount and its state.
fn all(worked: &Worked) -> Vec<(u32, String, i64, State)> {
    let one = |i: &Instalment| (i.number, i.on.to_string(), i.amount_minor, i.state);
    worked.instalments.iter().map(one).collect()
}

fn laptop() -> Purchase {
    bought(1, "2026-10-02", -60_000, "Laptop")
}

#[test]
fn a_split_purchase_is_billed_one_instalment_a_statement() {
    use State::*;
    let plan = split(6, 60_000, "2026-10-01");
    let found = of(&[plan], &[laptop()], "2026-12-18");
    let laptop = &found.plans[0];
    assert_eq!(laptop.plan, Some(PLAN));
    assert_eq!(laptop.count(), 6);
    assert_eq!(
        all(laptop),
        [
            (1, "2026-10-27".to_owned(), 10_000, Billed),
            (2, "2026-11-27".to_owned(), 10_000, Billed),
            (3, "2026-12-27".to_owned(), 10_000, Open),
            (4, "2027-01-27".to_owned(), 10_000, ToCome),
            (5, "2027-02-27".to_owned(), 10_000, ToCome),
            (6, "2027-03-27".to_owned(), 10_000, ToCome),
        ]
    );
    let ahead: i64 = laptop.ahead().map(|one| one.amount_minor).sum();
    assert_eq!(ahead, 40_000);
    assert!(found.found.is_empty());
}

#[test]
fn the_rounding_difference_is_on_the_first_and_interest_is_inside() {
    let plan = split(3, 62_000, "2026-11-01");
    let found = of(&[plan], &[laptop()], "2026-10-02");
    let amounts: Vec<i64> = found.plans[0]
        .instalments
        .iter()
        .map(|one| one.amount_minor)
        .collect();
    assert_eq!(amounts, [20_668, 20_666, 20_666]);
    assert_eq!(found.plans[0].purchase_minor, Some(60_000));
}

#[test]
fn a_plan_that_ends_bills_the_rest_on_that_statement() {
    use State::*;
    let plan = Plan {
        ended: Some(day("2026-12-01")),
        ..split(6, 60_000, "2026-10-01")
    };
    let found = of(&[plan], &[laptop()], "2026-12-18");
    let billed: Vec<(u32, i64, State)> = all(&found.plans[0])
        .into_iter()
        .map(|(number, _, minor, state)| (number, minor, state))
        .collect();
    assert_eq!(
        billed,
        [
            (1, 10_000, Billed),
            (2, 10_000, Billed),
            (3, 40_000, Open),
            (4, 0, Dropped),
            (5, 0, Dropped),
            (6, 0, Dropped),
        ]
    );
}

#[test]
fn the_statement_bills_the_instalment_and_not_the_purchase() {
    let plan = split(6, 60_000, "2026-10-01");
    let found = of(&[plan], &[laptop()], "2026-12-28");
    let whole = |n, on: &str, amount_minor| Line {
        id: Uuid::from_u128(n),
        on: day(on),
        amount_minor,
        kind: LineKind::Purchase,
    };
    let lines = [
        whole(1, "2026-10-02", -60_000),
        whole(2, "2026-12-03", -5_000),
    ];
    let terms = calendar().terms.unwrap();
    let statements = statements(
        terms,
        &Moves::new(),
        &found.billed(&lines),
        day("2026-12-28"),
    );
    let totals: Vec<i64> = statements
        .iter()
        .map(|one| one.purchases_minor + one.instalments_minor)
        .collect();
    assert_eq!(totals, [10_000, 10_000, 15_000, 10_000]);
    let december = &statements[2];
    assert_eq!((december.purchases, december.instalments), (1, 1));
    assert_eq!(december.status, Status::Due);
    let laptop = &december.lines[1];
    assert_eq!(laptop.id, Uuid::from_u128(1), "it says where it came from");
    assert_eq!(
        laptop.kind,
        LineKind::Instalment {
            plan: PLAN,
            number: 3
        }
    );
}

#[test]
fn an_instalment_follows_a_moved_closing_date() {
    let mut calendar = calendar();
    let december = day("2026-12-01");
    calendar.moves.insert(december, day("2026-12-28"));
    let plan = split(6, 60_000, "2026-10-01");
    let none = HashSet::new();
    let found = Instalments::of(&[plan], &none, &[laptop()], &calendar, day("2026-12-28"));
    let third = found.plans[0].instalments[2];
    assert_eq!(third.on, day("2026-12-28"));
    assert_eq!(third.state, State::Open);
}

#[test]
fn the_banks_own_lines_are_found() {
    use State::*;
    let lines = [
        bought(1, "2026-11-05", -4_001, "CURSO ONLINE 01/04"),
        bought(2, "2026-12-05", -4_000, "CURSO ONLINE 02/04"),
        bought(3, "2026-12-06", -4_000, "OUTRA LOJA 02/04"),
        bought(4, "2026-12-07", -900, "Bakery"),
    ];
    let found = of(&[], &lines[..2], "2026-12-18").found;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "CURSO ONLINE");
    assert_eq!(found[0].transaction, Uuid::from_u128(2));
    assert_eq!(found[0].total_minor, 16_001);
    let expected = [
        (1, "2026-11-05".to_owned(), 4_001, Billed),
        (2, "2026-12-05".to_owned(), 4_000, Billed),
        (3, "2027-01-05".to_owned(), 4_000, ToCome),
        (4, "2027-02-05".to_owned(), 4_000, ToCome),
    ];
    assert_eq!(all(&found[0]), expected);

    // Said yes to one of them, it is a plan with both.
    let planned = of(&[by_lines(1)], &lines, "2026-12-18");
    assert_eq!(all(&planned.plans[0]), expected);
    assert_eq!(
        planned.found.len(),
        1,
        "the other shop is still asked about"
    );
    let numbered = planned.of_line();
    assert_eq!(numbered[&Uuid::from_u128(2)], (PLAN, 2));
}

#[test]
fn a_later_line_joins_its_plan() {
    let mut lines = vec![bought(1, "2026-12-05", -4_000, "CURSO ONLINE 02/04")];
    let unseen = of(&[by_lines(1)], &lines, "2026-12-18");
    assert_eq!(unseen.plans[0].instalments[0].state, State::Unseen);
    // A day before the usual one, in another month.
    lines.push(bought(2, "2027-01-04", -4_000, "Curso Online 03/04"));
    let joined = of(&[by_lines(1)], &lines, "2027-01-10");
    assert!(joined.found.is_empty());
    let ids = [Uuid::from_u128(1), Uuid::from_u128(2)];
    assert_eq!(joined.plans[0].transactions(), ids);
    assert_eq!(joined.plans[0].instalments[3].on, day("2027-02-04"));
}

#[test]
fn two_purchases_alike_are_two_plans() {
    let lines = [
        bought(1, "2026-11-05", -4_000, "LOJA 01/03"),
        bought(2, "2026-11-05", -4_000, "LOJA 01/03"),
        bought(3, "2026-12-05", -4_000, "LOJA 02/03"),
        bought(4, "2026-12-05", -4_000, "LOJA 02/03"),
    ];
    let found = of(&[], &lines, "2026-12-18").found;
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|one| one.transactions().len() == 2));
}

#[test]
fn ended_the_lines_to_come_are_not_expected() {
    let plan = Plan {
        ended: Some(day("2027-01-01")),
        ..by_lines(1)
    };
    let lines = [bought(1, "2026-12-05", -4_000, "CURSO 02/04")];
    let worked = &of(&[plan], &lines, "2026-12-18").plans[0];
    assert_eq!(worked.ahead().count(), 0);
    assert_eq!(worked.instalments[2].state, State::Dropped);
}

#[test]
fn a_no_covers_the_ones_after_it_too() {
    let lines = [
        bought(1, "2026-11-05", -4_000, "LOJA 01/03"),
        bought(2, "2026-12-05", -4_000, "LOJA 02/03"),
    ];
    let declined = HashSet::from([Uuid::from_u128(1)]);
    let all = Instalments::of(&[], &declined, &lines, &calendar(), day("2026-12-18"));
    assert!(all.found.is_empty());
    assert_eq!(all.declined[0].transactions().len(), 2);
}

#[test]
fn a_date_or_a_purchase_already_paid_is_not_asked_about() {
    for (on, description) in [
        ("2026-12-05", "LOJA 05/12"),
        ("2026-12-08", "LOJA 05/12"),
        ("2026-12-05", "SPOTIFY 12/26"),
        ("2026-12-05", "LOJA 04/04"),
        ("2026-06-05", "LOJA 03/04"),
    ] {
        let lines = [bought(1, on, -4_000, description)];
        let found = of(&[], &lines, "2026-12-18").found;
        assert!(found.is_empty(), "{description} on {on}");
    }
    // With another number beside it, it is no date.
    let lines = [
        bought(1, "2026-11-05", -4_000, "LOJA 04/12"),
        bought(2, "2026-12-05", -4_000, "LOJA 05/12"),
    ];
    assert!(of(&[], &lines[1..], "2026-12-18").found.is_empty());
    assert_eq!(of(&[], &lines, "2026-12-18").found.len(), 1);
}

#[test]
fn what_a_line_says() {
    let read = |text: &str| tail(text).map(|t| (t.before.to_owned(), t.number, t.count));
    let is = |name: &str, number, count| Some((name.to_owned(), number, count));
    assert_eq!(read("LOJA X 03/06"), is("LOJA X", 3, 6));
    assert_eq!(read("LOJA PARC 03/06"), is("LOJA", 3, 6));
    assert_eq!(read("LOJA PARC03/06"), is("LOJA", 3, 6));
    assert_eq!(read("LOJA (3/6)"), is("LOJA", 3, 6));
    assert_eq!(read("Loja - parcela 3 de 6."), is("Loja", 3, 6));
    assert_eq!(read("Shop instalment 10 of 12"), is("Shop", 10, 12));
    assert_eq!(read("3/6"), is("", 3, 6));
    for text in [
        "",
        "LOJA",
        "LOJA 7",
        "LOJA 07/06",
        "LOJA 0/6",
        "LOJA 1/1",
        "LOJA 03/2026",
        "LOJA 2026/03/06",
        "LOJA 10,03/06",
        "24/7 LOJA",
        "TABLE FOR 2 PARK 6",
        "Café 3 dê 6",
    ] {
        assert_eq!(read(text), None, "{text}");
    }
}

#[test]
fn the_counterparty_names_the_plan() {
    let mut line = bought(1, "2026-12-05", -4_000, "Compra parcelada 02/04");
    line.counterparty = Some("Curso Online".to_owned());
    let found = of(&[], &[line], "2026-12-18").found;
    assert_eq!(found[0].name, "Curso Online");
}

#[test]
fn the_first_one_is_on_the_purchases_statement_or_soon_after() {
    let months = first_months(&calendar(), day("2026-10-28"));
    assert_eq!(
        months,
        [day("2026-11-01"), day("2026-12-01"), day("2027-01-01")]
    );
    // Without its days, a statement is a calendar month.
    let none = Calendar::default();
    assert_eq!(none.month_on(day("2026-10-28")), day("2026-10-01"));
    assert_eq!(none.closes_on(day("2026-11-01")), day("2026-11-30"));
}

/* ------------------------------------------------------ a fixed payment */

/// 9.9% a year, and 4% of tax on it.
fn activo() -> Interest {
    Interest::new(9_900, 4_000).unwrap()
}

fn fixed(purchase: u128, count: u32, cost_minor: i64) -> Plan {
    Plan {
        id: Uuid::from_u128(PLAN.as_u128() + (purchase << 8)),
        transaction: Uuid::from_u128(purchase),
        split: Some(Split {
            count,
            total_minor: cost_minor,
            first: day("2026-12-01"),
            interest: Some(activo()),
        }),
        ended: None,
        corrections: BTreeMap::new(),
    }
}

fn sofa() -> Purchase {
    bought(1, "2026-12-02", -73_000, "Sofa")
}

/// Of each instalment: what it asks for, its capital, its interest and its tax.
fn parts(worked: &Worked) -> Vec<(i64, i64, i64, i64)> {
    let one = |one: &Instalment| {
        let charges = one.charges.unwrap();
        let (interest, tax) = (charges.interest.amount_minor, charges.tax.amount_minor);
        (one.amount_minor, one.capital_minor, interest, tax)
    };
    worked.instalments.iter().map(one).collect()
}

/// What the statements make of these lines.
fn billed(
    found: &Instalments,
    lines: &[Purchase],
    paid: &[(&str, i64)],
    on: &str,
) -> Vec<Statement> {
    let line = |id, on, amount_minor, kind| Line {
        id,
        on,
        amount_minor,
        kind,
    };
    let bought = lines
        .iter()
        .map(|one| line(one.id, one.on, one.amount_minor, LineKind::Purchase));
    let paid = paid
        .iter()
        .map(|(on, minor)| line(Uuid::from_u128(999), day(on), *minor, LineKind::Payment));
    let all: Vec<Line> = bought.chain(paid).collect();
    let terms = calendar().terms.unwrap();
    statements(terms, &Moves::new(), &found.billed(&all), day(on))
}

#[test]
fn a_fixed_payment_has_more_capital_each_month() {
    let found = of(&[fixed(1, 3, 73_000)], &[sofa()], "2026-12-18");
    let sofa = &found.plans[0];
    assert_eq!(
        parts(sofa),
        [
            (24_752, 24_126, 602, 24),
            (24_752, 24_333, 403, 16),
            (24_751, 24_541, 202, 8),
        ]
    );
    assert_eq!(sofa.total_minor, 74_255);
    assert_eq!(sofa.purchase_minor, Some(73_000));
}

#[test]
fn a_fixed_payment_pays_off_the_purchase_whatever_the_rate() {
    for (rate, tax) in [(1, 0), (9_900, 4_000), (180_000, 0), (RATE_MAX, TAX_MAX)] {
        for count in [2, 3, 12, 99] {
            for cost in [1, 99, 73_000, 99_999_999] {
                let mut plan = fixed(1, count, cost);
                plan.split.as_mut().unwrap().interest = Interest::new(rate, tax);
                let purchase = bought(1, "2026-12-02", -cost, "Sofa");
                let found = of(&[plan], &[purchase], "2026-12-18");
                let all = &found.plans[0].instalments;
                let what = format!("{cost} in {count} at {rate} and {tax}");
                let capital: i64 = all.iter().map(|one| one.capital_minor).sum();
                assert_eq!(capital, cost, "{what}");
                assert!(all.iter().all(|one| one.capital_minor >= 0), "{what}");
            }
        }
    }
    assert_eq!(Interest::new(0, 4_000), None);
    assert_eq!(Interest::new(RATE_MAX + 1, 0), None);
    assert_eq!(Interest::new(9_900, TAX_MAX + 1), None);
}

/// Three purchases in 3, and what the bank wrote on the statement that bills
/// their first instalments.
fn three() -> (Vec<Plan>, Vec<Purchase>) {
    let plans = vec![
        fixed(1, 3, 73_000),
        fixed(2, 3, 30_000),
        fixed(3, 3, 45_000),
    ];
    let lines = vec![
        sofa(),
        bought(2, "2026-12-03", -30_000, "Lamp"),
        bought(3, "2026-12-04", -45_000, "Desk"),
        // Charged once, for splitting them.
        bought(10, "2026-12-05", -103, "IMP DO SELO S/PAG FRAC"),
        bought(11, "2026-12-05", -42, "IMP DO SELO S/PAG FRAC"),
        bought(12, "2026-12-05", -63, "IMP DO SELO S/PAG FRAC"),
        // The bank's own rounding: a cent more than the first should be.
        bought(20, "2026-12-27", -371, "JUROS PAG FRAC"),
        bought(21, "2026-12-27", -248, "JUROS PAG FRAC"),
        bought(22, "2026-12-27", -603, "JUROS PAG FRAC"),
        bought(30, "2026-12-27", -10, "IMP DO SELO S/JUROS"),
        bought(31, "2026-12-27", -15, "IMP DO SELO S/JUROS"),
        bought(32, "2026-12-27", -24, "IMP DO SELO S/JUROS"),
        bought(40, "2026-12-20", -2_000, "Bakery"),
    ];
    (plans, lines)
}

#[test]
fn the_banks_lines_of_interest_are_of_the_purchase_they_match() {
    let (plans, lines) = three();
    let found = of(&plans, &lines, "2026-12-28");
    let said = |at: usize| {
        let charges = found.plans[at].instalments[0].charges.unwrap();
        [charges.interest, charges.tax].map(|one| (one.transaction.unwrap().as_u128(), one.by_hand))
    };
    assert_eq!(said(0), [(22, false), (32, false)]);
    assert_eq!(said(1), [(21, false), (30, false)]);
    assert_eq!(said(2), [(20, false), (31, false)]);
    // The month asks for the same: a cent more of interest is one less of capital.
    assert_eq!(parts(&found.plans[0])[0], (24_752, 24_125, 603, 24));
    // The next ones have no line yet.
    let next = found.plans[0].instalments[1].charges.unwrap();
    assert_eq!(next.interest.transaction, None);
    assert_eq!(next.interest.amount_minor, 403);
}

#[test]
fn a_statement_of_fixed_payments_paid_in_full_leaves_nothing() {
    let (plans, lines) = three();
    let found = of(&plans, &lines, "2027-01-20");
    // Three payments, the tax charged once and the bakery.
    let payments: i64 = [73_000, 30_000, 45_000]
        .iter()
        .map(|cost| activo().payment(*cost, 3))
        .sum();
    let asked = payments + 103 + 42 + 63 + 2_000;
    let all = billed(&found, &lines, &[("2027-01-08", asked)], "2027-01-20");
    let december = &all[0];
    assert_eq!(december.total_minor, asked);
    assert_eq!(december.instalments_minor, payments);
    assert_eq!((december.instalments, december.purchases), (3, 4));
    assert_eq!(december.status, Status::Paid);
    assert_eq!(december.left_minor(), 0);
    assert_eq!(all[1].carried_minor, 0);
}

/// What is owed when all the lines, and the payments, are in the balance.
fn owed_on(lines: &[Purchase], paid: &[(&str, i64)], today: &str, from_bank: bool) -> Owed {
    let found = of(&[fixed(1, 3, 73_000)], lines, today);
    let all = billed(&found, lines, paid, today);
    let balance = lines.iter().map(|line| line.amount_minor).sum::<i64>()
        + paid.iter().map(|(_, amount)| amount).sum::<i64>();
    owed(balance, from_bank, &all, found.to_come(), day(today))
}

#[test]
fn the_interest_of_the_statements_to_come_is_not_owed_yet() {
    let charged = [
        sofa(),
        bought(20, "2026-12-27", -602, "JUROS PAG FRAC"),
        bought(21, "2026-12-27", -24, "IMP DO SELO S/JUROS"),
    ];
    let paid = [("2027-01-08", 24_752)];
    for from_bank in [true, false] {
        // The first is on the open statement, with its interest or without a line
        // of it yet.
        for (lines, today) in [(&charged[..1], "2026-12-10"), (&charged[..], "2026-12-27")] {
            let owed = owed_on(lines, &[], today, from_bank);
            assert_eq!(owed.open_minor, 24_752, "{today}");
            assert_eq!(owed.to_come_minor, 24_333 + 24_541);
            assert_eq!(owed.total_minor, 73_000 + 626);
        }
        // Paid, the second is: 24,333 and 419 of interest and tax.
        let owed = owed_on(&charged, &paid, "2027-01-20", from_bank);
        assert_eq!((owed.closed_minor, owed.open_minor), (0, 24_752));
        assert_eq!(owed.to_come_minor, 24_541);
        assert_eq!(owed.total_minor, 24_752 + 24_541);
    }
    // On a card kept by hand nobody wrote the interest of the first.
    let by_hand = owed_on(&charged[..1], &paid, "2027-01-20", false);
    assert_eq!(by_hand.total_minor, 24_752 + 24_541);
    // A bank that counts only what it billed says that nothing is owed.
    let found = of(&[fixed(1, 3, 73_000)], &charged, "2027-01-20");
    let all = billed(&found, &charged, &paid, "2027-01-20");
    let owed = owed(0, true, &all, found.to_come(), day("2027-01-20"));
    assert_eq!(owed.total_minor, 24_752 + 24_541);
}

#[test]
fn a_line_that_is_no_charge_of_an_instalment_stays_a_line() {
    for (on, amount, what) in [
        ("2026-12-27", -602, "Juros Bar"),
        ("2026-12-27", -900, "JUROS DE MORA"),
        ("2026-12-28", -602, "JUROS PAG FRAC"),
        ("2026-12-27", -24, "IMP DO SELO S/PAG FRAC"),
        ("2026-12-27", -602, "Bakery"),
    ] {
        let lines = [sofa(), bought(2, on, amount, what)];
        let found = of(&[fixed(1, 3, 73_000)], &lines, "2026-12-28");
        let is_one = found.plans[0].charge_lines().count() == 1;
        // The bar says it and costs just that: there is no telling it apart.
        assert_eq!(is_one, what == "Juros Bar", "{what} {on}");
    }
}

#[test]
fn the_user_says_which_line_it_is() {
    let lines = [
        sofa(),
        bought(2, "2026-12-27", -602, "JUROS PAG FRAC"),
        bought(3, "2026-12-29", -750, "Encargos"),
    ];
    let mut plan = fixed(1, 3, 73_000);
    let said = Correction {
        interest: Some(Uuid::from_u128(3)),
        ..Correction::default()
    };
    plan.corrections.insert(1, said);
    let found = of(&[plan.clone()], &lines, "2026-12-30");
    let first = found.plans[0].instalments[0];
    let interest = first.charges.unwrap().interest;
    assert_eq!(interest.transaction, Some(Uuid::from_u128(3)));
    assert!(interest.by_hand);
    assert_eq!((first.amount_minor, first.capital_minor), (24_752, 23_972));
    // The other is a line of the statement again.
    let statement = &billed(&found, &lines, &[], "2026-12-30")[0];
    assert_eq!(statement.total_minor, 24_752 + 602);

    // A purchase that is split itself is no charge, nor is a line that is gone.
    for id in [1, 77] {
        let line = Some(Uuid::from_u128(id));
        plan.corrections.get_mut(&1).unwrap().interest = line;
        let found = of(&[plan.clone()], &lines, "2026-12-30");
        let interest = found.plans[0].instalments[0].charges.unwrap().interest;
        assert_eq!(interest.transaction, Some(Uuid::from_u128(2)));
    }
}

fn with_capital(mut plan: Plan, said: &[(u32, i64)]) -> Plan {
    for (number, capital) in said {
        plan.corrections.entry(*number).or_default().capital_minor = Some(*capital);
    }
    plan
}

#[test]
fn a_capital_set_by_hand_leaves_its_difference_to_the_last() {
    let capitals = |plan: Plan| -> Vec<i64> {
        let found = of(&[plan], &[sofa()], "2026-12-18");
        let all = found.plans[0].instalments.iter();
        all.map(|one| one.capital_minor).collect()
    };
    let plan = || fixed(1, 3, 73_000);
    // The second has the interest of what is then owed.
    assert_eq!(
        capitals(with_capital(plan(), &[(1, 24_000)])),
        [24_000, 24_332, 24_668]
    );
    assert_eq!(
        capitals(with_capital(plan(), &[(3, 25_000)])),
        [24_126, 23_874, 25_000]
    );
    let whole = [(1, 24_000), (2, 24_000), (3, 25_000)];
    assert_eq!(
        capitals(with_capital(plan(), &whole)),
        [24_000, 24_000, 25_000]
    );
    assert_eq!(
        capitals(with_capital(plan(), &[(1, 73_000)])),
        [73_000, 0, 0]
    );
    // In equal parts too.
    let mut even = with_capital(plan(), &[(1, 25_000)]);
    even.split.as_mut().unwrap().interest = None;
    assert_eq!(capitals(even), [25_000, 24_333, 23_667]);
}

#[test]
fn what_a_capital_may_be() {
    let worked = |plan: Plan| of(&[plan], &[sofa()], "2026-12-18").plans.remove(0);
    let plan = || fixed(1, 3, 73_000);
    let first = worked(with_capital(plan(), &[(1, 24_000)]));
    assert!(first.may_have(1, 0));
    assert!(first.may_have(1, 73_000));
    assert!(!first.may_have(1, 73_001));
    assert!(!first.may_have(1, -1));
    assert!(first.may_have(2, 49_000));
    assert!(!first.may_have(2, 49_001));
    assert!(!first.may_have(4, 100));
    // With all the others set, it can only be the rest.
    let two = worked(with_capital(plan(), &[(1, 24_000), (2, 24_000)]));
    assert!(two.may_have(3, 25_000));
    assert!(!two.may_have(3, 24_999));
    // The one it ends at has the rest, and the ones after it nothing.
    let ended = worked(Plan {
        ended: Some(day("2027-01-01")),
        ..plan()
    });
    assert!(ended.may_have(1, 20_000));
    assert!(!ended.may_have(2, 20_000));
    assert!(!ended.may_have(3, 20_000));
}

#[test]
fn a_fixed_payment_paid_off_early_has_the_interest_until_then() {
    let plan = Plan {
        ended: Some(day("2027-01-01")),
        ..with_capital(fixed(1, 3, 73_000), &[(3, 1_000)])
    };
    let found = of(&[plan], &[sofa()], "2026-12-18");
    let all = &found.plans[0].instalments;
    assert_eq!(
        (all[1].capital_minor, all[1].amount_minor),
        (48_874, 49_293)
    );
    assert_eq!((all[2].amount_minor, all[2].state), (0, State::Dropped));
    assert_eq!(all[2].charges, None);
}

#[test]
fn a_line_of_interest_is_never_asked_about_as_an_instalment() {
    let lines = [
        sofa(),
        bought(2, "2026-12-27", -602, "JUROS PAG FRAC 01/03"),
    ];
    let found = of(&[fixed(1, 3, 73_000)], &lines, "2026-12-28");
    assert!(found.found.is_empty());
    assert_eq!(found.plans[0].transactions(), [1, 2].map(Uuid::from_u128));
}

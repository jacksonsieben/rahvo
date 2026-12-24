use super::*;
use crate::card::{Moves, Status, Terms, statements};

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
        }),
        ended: None,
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

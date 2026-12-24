use std::collections::HashSet;

use super::{
    rule::{Amounts, Conditions, Days, Place, Rule, Side, overtaken, place},
    *,
};
use crate::{
    category::{Mark, Merged, Own, Refused},
    record::Invalid,
};

const GROCERIES: CategoryId = CategoryId::BuiltIn("groceries");
const SHOPPING: CategoryId = CategoryId::BuiltIn("shopping");
const TRANSPORT: CategoryId = CategoryId::BuiltIn("transport");
const EATING_OUT: CategoryId = CategoryId::BuiltIn("eating_out");
const SALARY: CategoryId = CategoryId::BuiltIn("salary");

const MARKET_IBAN: &str = "PT50 0000 0000 0000 0000 0000 1";

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

/// A payment of 10.00 in December, on day `n`, that also gives it its id.
fn paid(n: u32, name: &str) -> Tx {
    Tx {
        id: id(n.into()),
        account: id(1000),
        booked_on: NaiveDate::from_ymd_opt(2026, 12, n).unwrap(),
        amount_minor: -1_000,
        currency: "EUR".to_owned(),
        description: String::new(),
        counterparty_name: (!name.is_empty()).then(|| name.to_owned()),
        counterparty_iban: None,
        merchant_code: None,
        flow: Flow::Expense,
        chosen: None,
    }
}

impl Tx {
    fn is(mut self, category: CategoryId) -> Self {
        self.chosen = Some(category);
        self
    }
    fn to(mut self, iban: &str) -> Self {
        self.counterparty_iban = Some(iban.to_owned());
        self
    }
    fn says(mut self, description: &str) -> Self {
        self.description = description.to_owned();
        self
    }
    fn code(mut self, code: &str) -> Self {
        self.merchant_code = Some(code.to_owned());
        self
    }
    fn of(mut self, amount_minor: i64) -> Self {
        self.amount_minor = amount_minor;
        self.flow = Flow::by_default(amount_minor);
        self
    }
}

fn payee(name: &str) -> Conditions {
    Conditions {
        payee: Some(name.to_owned()),
        ..Conditions::default()
    }
}

fn rule(n: u128, when: Conditions, category: CategoryId) -> Rule {
    Rule {
        id: id(n),
        when: when.check().unwrap(),
        category,
    }
}

fn none() -> Categories {
    Categories::default()
}

fn own(n: u128, archived: bool, into: Option<CategoryId>) -> Categories {
    Categories {
        own: vec![Own {
            id: id(n),
            name: "Mine".to_owned(),
            kind: CategoryKind::Expense,
            parent: None,
            mark: Mark::Half,
            archived,
            merged: into.map(|into| Merged {
                into,
                children: Default::default(),
            }),
        }],
        hidden: HashSet::new(),
    }
}

/// What the last of these gets.
fn last(categories: &Categories, rules: &[Rule], txs: &[Tx]) -> Option<(CategoryId, By)> {
    let wanted = txs.last().unwrap().id;
    assign(categories, rules, txs)
        .into_iter()
        .find(|assigned| assigned.tx == wanted)
        .map(|assigned| (assigned.category, assigned.by))
}

fn suggested(txs: &[Tx]) -> Option<(CategoryId, Suggestion)> {
    match last(&none(), &[], txs)? {
        (category, By::Suggestion(suggestion)) => Some((category, suggestion)),
        other => panic!("{other:?}"),
    }
}

/* ----------------------------------------------------------- suggestions */

#[test]
fn the_same_iban_three_times_is_accepted() {
    let mut txs: Vec<Tx> = (1..=3)
        .map(|n| paid(n, "Market").to(MARKET_IBAN).is(GROCERIES))
        .collect();
    txs.push(paid(9, "Another name").to("pt5000000000000000000000 1"));
    let expected = Suggestion {
        confidence_pct: 90,
        accepted: true,
        reason: Reason::Iban,
        similar: 3,
    };
    assert_eq!(suggested(&txs), Some((GROCERIES, expected)));
    // In whatever order they come.
    txs.rotate_left(1);
    let all = assign(&none(), &[], &txs);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].by, By::Suggestion(expected));
}

#[test]
fn a_merchant_code_alone_only_asks() {
    let expected = Suggestion {
        confidence_pct: 50,
        accepted: false,
        reason: Reason::MerchantCode,
        similar: 0,
    };
    assert_eq!(
        suggested(&[paid(9, "Blue Cafe").code("5814")]),
        Some((EATING_OUT, expected))
    );
    // Money in is no meal.
    assert_eq!(
        suggested(&[paid(9, "Blue Cafe").code("5814").of(1_000)]),
        None
    );
}

#[test]
fn two_categories_for_one_name_suggest_nothing() {
    let txs = [
        paid(1, "Corner Shop").is(GROCERIES),
        paid(2, "Corner Shop").is(SHOPPING),
        paid(9, "Corner Shop"),
    ];
    assert_eq!(suggested(&txs), None);
}

#[test]
fn one_answer_is_asked_again_and_three_are_not_enough_by_name() {
    let mut txs = vec![paid(1, "Pingo Lda").is(GROCERIES), paid(9, "PINGO, S.A.")];
    let (category, suggestion) = suggested(&txs).unwrap();
    assert_eq!((category, suggestion.confidence_pct), (GROCERIES, 60));
    assert!(!suggestion.accepted);
    txs.insert(0, paid(2, "Pingo").is(GROCERIES));
    txs.insert(0, paid(3, "Pingo").is(GROCERIES));
    let (_, suggestion) = suggested(&txs).unwrap();
    assert_eq!((suggestion.confidence_pct, suggestion.similar), (80, 3));
    assert!(!suggestion.accepted);
    // With the bank saying the same it is sure.
    let sure = txs.pop().unwrap().code("5411");
    txs.push(sure);
    let (_, suggestion) = suggested(&txs).unwrap();
    assert_eq!(
        (suggestion.confidence_pct, suggestion.accepted),
        (100, true)
    );
    assert_eq!(suggestion.reason, Reason::Name);
}

#[test]
fn what_only_rules_said_is_asked() {
    let rules = [rule(1, payee("Market"), GROCERIES)];
    let mut txs: Vec<Tx> = (1..=3).map(|n| paid(n, "Market").to(MARKET_IBAN)).collect();
    txs.push(paid(9, "Renamed").to(MARKET_IBAN));
    let Some((GROCERIES, By::Suggestion(suggestion))) = last(&none(), &rules, &txs) else {
        panic!("not suggested");
    };
    assert_eq!(
        (suggestion.confidence_pct, suggestion.accepted),
        (90, false)
    );
}

#[test]
fn a_suggestion_never_leads_to_another() {
    let txs = [
        paid(1, "Blue Cafe").code("5814"),
        paid(2, "Blue Cafe").code("5814"),
        paid(9, "Blue Cafe"),
    ];
    assert_eq!(suggested(&txs), None);
}

#[test]
fn the_same_words_say_little_and_nothing_about_another_payee() {
    let card = |n| paid(n, "").says(&format!("CARD PAYMENT 0{n} DEC 4411"));
    let mut txs = vec![card(1).is(SHOPPING), card(2).is(SHOPPING), card(9)];
    assert_eq!(suggested(&txs), None);
    txs.insert(0, card(3).is(SHOPPING));
    let (_, suggestion) = suggested(&txs).unwrap();
    assert_eq!(suggestion.confidence_pct, 60);
    assert_eq!(suggestion.reason, Reason::Description);

    let named = |n: u32, name| paid(n, name).says("Card payment");
    let mut txs: Vec<Tx> = (1..=3).map(|n| named(n, "Shoes").is(SHOPPING)).collect();
    txs.push(named(9, "Bakery"));
    assert_eq!(suggested(&txs), None);
}

#[test]
fn the_history_says_more_than_the_code_unless_it_is_unsure() {
    let mut txs = vec![paid(1, "Store").is(SHOPPING), paid(9, "Store").code("5411")];
    assert_eq!(suggested(&txs).unwrap().0, SHOPPING);
    txs.insert(1, paid(2, "Store").is(TRANSPORT));
    let (category, suggestion) = suggested(&txs).unwrap();
    assert_eq!(
        (category, suggestion.reason),
        (GROCERIES, Reason::MerchantCode)
    );
}

#[test]
fn an_archived_or_hidden_category_is_not_suggested() {
    let mine = CategoryId::Own(id(77));
    let txs = [paid(1, "Club").is(mine), paid(9, "Club")];
    assert!(last(&own(77, false, None), &[], &txs).is_some());
    assert_eq!(last(&own(77, true, None), &[], &txs), None);
    // One merged into another is that one.
    let merged = own(77, true, Some(SHOPPING));
    assert_eq!(last(&merged, &[], &txs).unwrap().0, SHOPPING);

    let mut hidden = none();
    hidden.hidden.insert("eating_out");
    assert_eq!(last(&hidden, &[], &[paid(9, "Cafe").code("5814")]), None);
}

#[test]
fn a_transfer_gets_none_and_says_nothing() {
    let mut moved = paid(1, "Me").is(SHOPPING);
    moved.flow = Flow::Transfer;
    assert_eq!(suggested(&[moved.clone(), paid(9, "Me")]), None);
    moved.chosen = None;
    let rules = [rule(1, payee("Me"), SHOPPING)];
    assert_eq!(last(&none(), &rules, &[moved]), None);
}

/* ----------------------------------------------------------------- rules */

#[test]
fn the_first_rule_that_fits_wins_and_never_over_the_user() {
    let above = Conditions {
        amount: Some(Amounts {
            currency: "eur".to_owned(),
            above_minor: Some(1_500),
            below_minor: None,
        }),
        ..payee("Bolt")
    };
    let rules = [
        rule(1, above, EATING_OUT),
        rule(2, payee("Bolt"), TRANSPORT),
    ];
    let get = |tx: Tx| last(&none(), &rules, &[tx]);
    assert_eq!(
        get(paid(1, "Bolt").of(-1_501)),
        Some((EATING_OUT, By::Rule(id(1))))
    );
    assert_eq!(
        get(paid(1, "bolt").of(-1_500)),
        Some((TRANSPORT, By::Rule(id(2))))
    );
    let mut real = paid(1, "Bolt").of(-9_000);
    real.currency = "BRL".to_owned();
    assert_eq!(get(real), Some((TRANSPORT, By::Rule(id(2)))));
    assert_eq!(get(paid(1, "Bolt").is(SHOPPING)), None);
}

#[test]
fn a_rule_only_sets_what_the_money_can_be() {
    let rules = [rule(1, payee("Northwind"), SALARY)];
    let get = |tx: Tx| last(&none(), &rules, &[tx]);
    assert!(get(paid(1, "Northwind").of(200_000)).is_some());
    assert_eq!(get(paid(1, "Northwind")), None);
    // Money back on a purchase is still about spending.
    let mut refund = paid(1, "Shoes").of(1_000);
    refund.flow = Flow::Expense;
    let rules = [rule(1, payee("Shoes"), SHOPPING)];
    assert!(last(&none(), &rules, &[refund]).is_some());

    let out = |category| {
        Conditions {
            side: Some(Side::Out),
            ..payee("X")
        }
        .check_category(&none(), category)
    };
    assert_eq!(out(SHOPPING), Ok(()));
    assert_eq!(out(SALARY), Err(Refused::WrongKind));
    assert_eq!(out(CategoryId::Own(id(5))), Err(Refused::NotFound));
}

#[test]
fn each_condition_has_to_hold() {
    let tx = paid(28, "City Rail, Lda")
        .to(MARKET_IBAN)
        .says("CARD 28 DEC Ticket Online 000123");
    let only = Conditions::default;
    let holds = [
        payee("city rail"),
        Conditions {
            description: Some("ticket online".into()),
            ..only()
        },
        Conditions {
            description: Some("card ticket".into()),
            ..only()
        },
        Conditions {
            description: Some("rail".into()),
            ..only()
        },
        Conditions {
            iban: Some(MARKET_IBAN.to_lowercase()),
            ..only()
        },
        Conditions {
            account: Some(id(1000)),
            ..only()
        },
        Conditions {
            side: Some(Side::Out),
            ..payee("City Rail")
        },
        Conditions {
            days: Some(Days { from: 27, to: 3 }),
            ..only()
        },
    ];
    for when in holds {
        assert!(when.clone().check().unwrap().fits(&tx), "{when:?}");
    }
    let fails = [
        payee("City"),
        Conditions {
            description: Some("online ticket".into()),
            ..only()
        },
        Conditions {
            iban: Some("PT51".into()),
            ..only()
        },
        Conditions {
            account: Some(id(1)),
            ..only()
        },
        Conditions {
            side: Some(Side::In),
            ..payee("City Rail")
        },
        Conditions {
            days: Some(Days { from: 1, to: 27 }),
            ..only()
        },
        Conditions {
            account: Some(id(1)),
            ..payee("City Rail")
        },
    ];
    for when in fails {
        assert!(!when.clone().check().unwrap().fits(&tx), "{when:?}");
    }
}

#[test]
fn a_rule_has_to_say_which_transactions() {
    let only = Conditions::default;
    let amounts = |above, below| Conditions {
        amount: Some(Amounts {
            currency: "EUR".to_owned(),
            above_minor: above,
            below_minor: below,
        }),
        ..only()
    };
    for (when, why) in [
        (only(), Invalid::RuleEmpty),
        (
            Conditions {
                side: Some(Side::Out),
                ..only()
            },
            Invalid::RuleEmpty,
        ),
        (amounts(None, None), Invalid::RuleEmpty),
        (payee(" "), Invalid::RuleEmpty),
        (payee("--"), Invalid::RuleInvalid),
        (
            Conditions {
                description: Some("ab".into()),
                ..only()
            },
            Invalid::RuleInvalid,
        ),
        (amounts(Some(200), Some(200)), Invalid::AmountInvalid),
        (amounts(Some(-1), None), Invalid::AmountInvalid),
        (
            Conditions {
                days: Some(Days { from: 0, to: 3 }),
                ..only()
            },
            Invalid::RuleDaysInvalid,
        ),
    ] {
        assert_eq!(when.clone().check(), Err(why), "{when:?}");
    }
}

#[test]
fn the_offer_knows_the_next_one_by_the_surest_thing() {
    let tx = paid(5, "Market")
        .to(MARKET_IBAN)
        .says("CARD 05 DEC Market 0012");
    let offer = Conditions::of(&tx).unwrap();
    assert_eq!(offer.iban.as_deref(), Some("PT50000000000000000000001"));
    assert_eq!(offer.payee, None);
    let named = Tx {
        counterparty_iban: None,
        ..tx
    };
    assert_eq!(Conditions::of(&named), Some(payee("Market")));
    let described = Tx {
        counterparty_name: None,
        ..named
    };
    assert_eq!(
        Conditions::of(&described).unwrap().description.as_deref(),
        Some("CARD Market")
    );
    assert_eq!(Conditions::of(&paid(5, "").says("0012")), None);
}

#[test]
fn an_offered_rule_holds_for_its_transaction() {
    let tx = paid(5, "Bolt").says("Bolt ride");
    let ride = Conditions {
        description: Some("ride".to_owned()),
        ..Conditions::default()
    };
    let rules = [
        rule(1, payee("Market"), GROCERIES),
        rule(2, ride.clone(), TRANSPORT),
        rule(3, payee("BOLT, Lda"), TRANSPORT),
    ];
    let put =
        |rules: &[Rule], when: &Conditions, category| place(&none(), rules, when, category, &[&tx]);
    assert_eq!(
        put(&rules, &payee("Bolt"), EATING_OUT),
        Place::Instead(id(3))
    );
    assert_eq!(
        put(&rules[..2], &payee("Bolt"), EATING_OUT),
        Place::Before(id(2))
    );
    // It says the same already, or is about other money.
    assert_eq!(put(&rules[..2], &payee("Bolt"), TRANSPORT), Place::Last);
    assert_eq!(put(&rules, &payee("Bolt"), SALARY), Place::Last);
}

#[test]
fn a_rule_that_another_decides_before_says_so() {
    let rules = [
        rule(1, payee("Bolt"), TRANSPORT),
        rule(
            2,
            Conditions {
                side: Some(Side::Out),
                ..payee("Bolt")
            },
            EATING_OUT,
        ),
    ];
    let txs = [
        paid(1, "Bolt"),
        paid(2, "Bolt"),
        paid(3, "Bolt").is(SHOPPING),
    ];
    let found = overtaken(&none(), &rules, &txs);
    assert_eq!(found.get(&id(2)), Some(&2));
    assert_eq!(found.get(&id(1)), None);
}

#[test]
fn a_rule_with_one_more_condition_is_narrower() {
    let wide = payee("Bolt");
    let above = |minor| Conditions {
        amount: Some(Amounts {
            currency: "EUR".to_owned(),
            above_minor: Some(minor),
            below_minor: None,
        }),
        ..payee("bolt")
    };
    assert!(above(1_500).narrows(&wide));
    assert!(above(2_000).narrows(&above(1_500)));
    assert!(!above(1_500).narrows(&above(2_000)));
    assert!(!wide.narrows(&above(1_500)));
    assert!(!payee("BOLT Lda").narrows(&wide));
    assert!(!payee("Lumo").narrows(&wide));
}

/* ---------------------------------------------------------------- groups */

#[test]
fn payments_are_grouped_by_payee() {
    let mut saved = paid(7, "Jar");
    saved.flow = Flow::Saving;
    let txs = [
        paid(1, "Kiosk, Lda"),
        paid(2, "").says("0099"),
        paid(3, "KIOSK"),
        paid(4, "Bookshop"),
        paid(5, "Kiosk").of(500),
        saved,
    ];
    let found = groups(&txs);
    let days: Vec<Vec<u128>> = found
        .iter()
        .map(|group| group.txs.iter().map(|tx| tx.id.as_u128()).collect())
        .collect();
    assert_eq!(days, [vec![3, 1], vec![5], vec![4], vec![2]]);
    assert_eq!(found[0].rule, Some(payee("KIOSK")));
    assert_eq!(found[1].kind, CategoryKind::Income);
    assert_eq!(found[3].rule, None);
}

#[test]
fn a_legal_form_is_no_part_of_a_name() {
    for name in [
        "Example, Lda.",
        "EXAMPLE S.A.",
        "Example Unipessoal Lda",
        "éxample GmbH",
    ] {
        assert_eq!(name_key(name).as_deref(), Some("example"), "{name}");
    }
    assert_eq!(name_key("SA").as_deref(), Some("sa"));
    assert_eq!(name_key(" - "), None);
}

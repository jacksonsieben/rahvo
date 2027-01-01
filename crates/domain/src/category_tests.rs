use super::*;
use crate::month::{
    plan::PlanVersion,
    testing::{d, expense, item_id, normal},
};

const EN: Language = Language::English;

fn key(key: &str) -> CategoryId {
    CategoryId::BuiltIn(BuiltIn::find(key).unwrap().key)
}

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn mine(n: u128) -> CategoryId {
    CategoryId::Own(id(n))
}

fn own(n: u128, name: &str, parent: Option<CategoryId>) -> Own {
    Own {
        id: id(n),
        name: name.to_owned(),
        kind: Expense,
        parent,
        mark: Mark::Half,
        archived: false,
        merged: None,
    }
}

/// Pets, with Food and Vet inside; Hobbies; and Gym inside Health.
fn categories() -> Categories {
    Categories {
        own: vec![
            own(1, "Pets", None),
            own(2, "Food", Some(mine(1))),
            own(3, "Vet", Some(mine(1))),
            own(4, "Hobbies", None),
            own(5, "Gym", Some(key("health"))),
        ],
        hidden: HashSet::new(),
    }
}

fn into(target: CategoryId, children: ChildrenGo) -> Merged {
    Merged {
        into: target,
        children,
    }
}

fn merge(categories: &mut Categories, source: u128, merged: Merged) {
    categories.check_merge(id(source), merged, EN).unwrap();
    let own = categories
        .own
        .iter_mut()
        .find(|own| own.id == id(source))
        .unwrap();
    own.archived = true;
    own.merged = Some(merged);
}

#[test]
fn the_built_in_list_is_one_level_of_one_kind_with_names_of_its_own() {
    let keys: HashSet<&str> = BUILT_IN.iter().map(|category| category.key).collect();
    assert_eq!(keys.len(), BUILT_IN.len());
    for language in [EN, Language::BrazilianPortuguese] {
        let names: HashSet<&str> = BUILT_IN.iter().map(|c| c.name(language)).collect();
        assert_eq!(names.len(), BUILT_IN.len());
    }
    for (at, category) in BUILT_IN.iter().enumerate() {
        // A key is never taken for one of the user's.
        assert!(category.key.parse::<Uuid>().is_err());
        if let Some(parent) = category.parent {
            let before = BUILT_IN[..at].iter().find(|c| c.key == parent).unwrap();
            assert_eq!(before.kind, category.kind);
            assert_eq!(before.mark, category.mark);
            assert_eq!(before.parent, None);
        }
    }
}

#[test]
fn what_is_stored_and_sent_is_stable() {
    for kind in CategoryKind::ALL {
        assert_eq!(CategoryKind::parse(kind.as_str()), Some(kind));
    }
    for mark in Mark::ALL {
        assert_eq!(Mark::parse(mark.as_str()), Some(mark));
    }
    for category in [key("rent"), mine(7)] {
        assert_eq!(CategoryId::parse(&category.to_string()), Some(category));
    }
    assert_eq!(CategoryId::parse("nothing"), None);
}

#[test]
fn the_language_comes_from_its_tag() {
    for (tag, language) in [
        ("en", EN),
        ("pt-BR", Language::BrazilianPortuguese),
        ("PT", Language::BrazilianPortuguese),
        ("de", EN),
        ("", EN),
    ] {
        assert_eq!(Language::of(tag), language, "{tag}");
    }
}

#[test]
fn only_income_and_spending_take_a_category_of_their_kind() {
    let categories = categories();
    let rent = key("rent");
    assert_eq!(categories.counted(rent, Flow::Expense), Some(rent));
    for flow in [Flow::Income, Flow::Transfer, Flow::Saving, Flow::Ignored] {
        assert_eq!(categories.counted(rent, flow), None);
    }
    let salary = key("salary");
    assert_eq!(categories.counted(salary, Flow::Income), Some(salary));
    assert_eq!(categories.counted(salary, Flow::Expense), None);
    assert_eq!(categories.counted(mine(99), Flow::Expense), None);
}

#[test]
fn a_name_is_free_unless_a_built_in_or_a_neighbour_has_it() {
    let categories = categories();
    let check = |name: &str, parent, language, moving| {
        categories.check_place(name, Expense, parent, language, moving)
    };
    assert_eq!(check("Food", None, EN, None), Ok(()));
    assert_eq!(
        check("food", Some(mine(1)), EN, None),
        Err(Refused::NameTaken)
    );
    assert_eq!(check("PETS", None, EN, None), Err(Refused::NameTaken));
    // Its own name is no obstacle to itself.
    assert_eq!(check("PETS", None, EN, Some(id(1))), Ok(()));
    // Built-in names, in the language the user sees.
    assert_eq!(check("groceries", None, EN, None), Err(Refused::NameTaken));
    assert_eq!(
        check("Rent", Some(mine(1)), EN, None),
        Err(Refused::NameTaken)
    );
    assert_eq!(check("Mercado", None, EN, None), Ok(()));
    let pt = Language::BrazilianPortuguese;
    assert_eq!(check("saúde", None, pt, None), Err(Refused::NameTaken));
}

#[test]
fn a_category_goes_one_level_deep_inside_its_own_kind() {
    let mut categories = categories();
    categories.own[3].archived = true;
    let check = |kind, parent, moving| categories.check_place("New", kind, parent, EN, moving);
    assert_eq!(check(Expense, Some(key("health")), None), Ok(()));
    assert_eq!(check(Expense, Some(mine(1)), None), Ok(()));
    for parent in [
        key("rent"),   // a child
        key("salary"), // of the other kind
        mine(2),       // a child
        mine(4),       // archived
        mine(99),      // nobody's
    ] {
        let refused = check(Expense, Some(parent), None);
        assert_eq!(refused, Err(Refused::ParentInvalid), "{parent}");
    }
    // Pets has children; it can't go inside itself either.
    let moved = check(Expense, Some(key("health")), Some(id(1)));
    assert_eq!(moved, Err(Refused::HasChildren));
    let moved = check(Expense, Some(mine(1)), Some(id(1)));
    assert_eq!(moved, Err(Refused::ParentInvalid));
    assert_eq!(check(Expense, None, Some(id(1))), Ok(()));
}

#[test]
fn a_child_is_drawn_and_hidden_with_its_parent() {
    let mut categories = categories();
    assert_eq!(categories.mark(mine(5)), Some(Mark::Circle));
    assert_eq!(categories.mark(mine(2)), Some(Mark::Half));
    categories.hidden.insert("housing");
    assert!(categories.is_hidden(key("rent")));
    categories.hidden.insert("health");
    // The user's own stays in reach.
    assert!(!categories.is_hidden(mine(5)));
}

#[test]
fn a_family_is_a_parent_with_its_children() {
    let categories = categories();
    assert_eq!(
        categories.family(mine(1)),
        HashSet::from([mine(1), mine(2), mine(3)])
    );
    assert!(categories.family(key("health")).contains(&mine(5)));
    assert_eq!(categories.family(mine(2)), HashSet::from([mine(2)]));
}

#[test]
fn a_merged_category_counts_as_the_one_it_went_into() {
    let mut categories = categories();
    merge(&mut categories, 4, into(mine(1), ChildrenGo::TopLevel));
    assert_eq!(categories.counted(mine(4), Flow::Expense), Some(mine(1)));
    // On and on.
    merge(
        &mut categories,
        1,
        into(key("leisure"), ChildrenGo::UnderTarget),
    );
    assert_eq!(categories.resolve(mine(4)), key("leisure"));
    assert_eq!(categories.parent(mine(2)), Some(key("leisure")));
    assert_eq!(categories.mark(mine(2)), Some(Mark::Ring));
    assert!(categories.family(key("leisure")).contains(&mine(3)));
    assert!(!categories.family(key("leisure")).contains(&mine(1)));
    // Undone, everything is where it was.
    categories.own[0].merged = None;
    assert_eq!(categories.resolve(mine(4)), mine(1));
    assert_eq!(categories.parent(mine(2)), Some(mine(1)));
}

#[test]
fn the_children_of_a_merged_category_may_go_to_the_top() {
    let mut categories = categories();
    // Even into one of them.
    merge(&mut categories, 1, into(mine(2), ChildrenGo::TopLevel));
    assert_eq!(categories.parent(mine(2)), None);
    assert_eq!(categories.parent(mine(3)), None);
}

#[test]
fn a_merge_stays_in_its_kind_and_one_level_deep() {
    let mut categories = categories();
    let check = |categories: &Categories, source, target, children| {
        categories.check_merge(id(source), into(target, children), EN)
    };
    let top = ChildrenGo::TopLevel;
    let under = ChildrenGo::UnderTarget;
    assert_eq!(check(&categories, 4, key("rent"), top), Ok(()));
    assert_eq!(check(&categories, 4, mine(99), top), Err(Refused::NotFound));
    for (source, target, children) in [
        (4, mine(4), top),
        (4, key("salary"), top),
        (1, key("rent"), under),
    ] {
        let refused = check(&categories, source, target, children);
        assert_eq!(refused, Err(Refused::MergeInvalid), "{source} {target}");
    }
    // A child whose name is taken where it would go.
    categories.own[3].name = "Vet".to_owned();
    assert_eq!(
        check(&categories, 1, key("health"), top),
        Err(Refused::NameTaken)
    );
    categories.own[3].archived = true;
    assert_eq!(
        check(&categories, 1, mine(4), under),
        Err(Refused::MergeInvalid)
    );
}

fn item(name: &str, versions: &[(&str, bool, &[CategoryId])]) -> PlanItem {
    PlanItem {
        id: item_id(name),
        kind: PlanItemType::Variable,
        versions: versions
            .iter()
            .map(|(from, active, categories)| PlanVersion {
                applies_from: d(from),
                name: name.to_owned(),
                amount_minor: 10_000,
                due_day: None,
                active: *active,
                categories: categories.to_vec(),
                account: None,
                before_plan: false,
                rhythm: None,
            })
            .collect(),
    }
}

#[test]
fn a_covered_category_counts_against_its_item_in_the_months_it_is_covered() {
    let mut ledger = normal();
    ledger.categories = categories();
    ledger.plan = vec![
        item(
            "Food",
            &[
                ("2026-10-01", true, &[]),
                ("2026-11-27", true, &[key("groceries")]),
            ],
        ),
        item("Car", &[("2026-10-01", true, &[key("transport")])]),
        item("Fuel", &[("2026-10-01", true, &[key("fuel")])]),
    ];
    let mut spend = |on: &str, category| {
        let mut tx = expense(on, 1_000);
        tx.category = Some(category);
        ledger.txs.push(tx.clone());
        tx.id
    };
    let november = spend("2026-11-10", key("groceries"));
    let december = spend("2026-12-10", key("groceries"));
    let bus = spend("2026-12-10", key("public_transport"));
    let fuel = spend("2026-12-10", key("fuel"));
    let gym = spend("2026-12-10", mine(5));
    let linked = spend("2026-12-10", key("groceries"));
    ledger.txs.last_mut().unwrap().plan_item = Some(item_id("Car"));

    let found = ledger.items_by_category();
    assert_eq!(found.get(&november), None);
    assert_eq!(found.get(&december), Some(&item_id("Food")));
    assert_eq!(found.get(&bus), Some(&item_id("Car")));
    assert_eq!(found.get(&fuel), Some(&item_id("Fuel")));
    assert_eq!(found.get(&gym), None);
    // What it is linked to stands.
    assert_eq!(found.get(&linked), None);
}

#[test]
fn a_month_adds_up_each_category() {
    let mut ledger = normal();
    ledger.categories = categories();
    for (on, spent) in [
        ("2026-11-10", 700),
        ("2026-12-10", 1_000),
        ("2026-12-11", -250),
        // Not yet.
        ("2026-12-24", 5_000),
    ] {
        let mut tx = expense(on, spent);
        tx.category = Some(mine(5));
        ledger.txs.push(tx);
    }
    let periods = ledger.periods();
    let totals = ledger.category_totals(&periods[1]);
    assert_eq!(totals, HashMap::from([(mine(5), 750)]));
}

#[test]
fn coverage_follows_a_merge_unless_the_target_has_its_own() {
    let mut categories = categories();
    let plan = [
        item("Fun", &[("2026-10-01", true, &[mine(4), key("gifts")])]),
        item("Trips", &[("2026-12-20", true, &[key("leisure")])]),
    ];
    let period = &normal().periods()[1];
    merge(
        &mut categories,
        4,
        into(key("leisure"), ChildrenGo::TopLevel),
    );
    let coverage = categories.coverage(&plan[..1], period);
    let item = |coverage: &Coverage, id| coverage.item(&categories, id);
    assert_eq!(item(&coverage, key("leisure")), Some(item_id("Fun")));
    // Its children too.
    assert_eq!(item(&coverage, key("travel")), Some(item_id("Fun")));

    let earlier = [plan[0].clone(), {
        let mut trips = plan[1].clone();
        trips.versions[0].applies_from = d("2026-11-27");
        trips
    }];
    let coverage = categories.coverage(&earlier, period);
    assert_eq!(item(&coverage, key("leisure")), Some(item_id("Trips")));
    // So the first no longer says it covers it.
    let now = |plan: &[PlanItem]| categories.covered_now(plan, item_id("Fun"), 0);
    assert_eq!(now(&plan[..1]), [key("leisure"), key("gifts")]);
    assert_eq!(now(&earlier), [key("gifts")]);
}

#[test]
fn a_category_covered_by_two_items_at_once_is_found() {
    let categories = categories();
    let twice = |a: &[(&str, bool, &[CategoryId])], b: &[(&str, bool, &[CategoryId])]| {
        let plan = [item("One", a), item("Two", b)];
        categories.covered_twice(&plan, item_id("One"))
    };
    let housing = key("housing");
    let rent = key("rent");
    let found = |id| HashSet::from([(id, item_id("Two"))]);
    let october = "2026-10-01";
    let december = "2026-12-01";
    let same = twice(&[(october, true, &[rent])], &[(october, true, &[rent])]);
    assert_eq!(same, found(rent));
    // A parent covers its children, either way round.
    let parent = twice(&[(october, true, &[housing])], &[(october, true, &[rent])]);
    assert_eq!(parent, found(housing));
    let child = twice(&[(october, true, &[rent])], &[(october, true, &[housing])]);
    assert_eq!(child, found(rent));
    // One after the other is not twice.
    let handed_over = twice(
        &[(october, true, &[rent]), (december, true, &[])],
        &[(december, true, &[rent])],
    );
    assert_eq!(handed_over, HashSet::new());
    let ended = twice(&[(october, true, &[rent])], &[(october, false, &[rent])]);
    assert_eq!(ended, HashSet::new());
    let siblings = twice(
        &[(october, true, &[rent])],
        &[(october, true, &[key("utilities")])],
    );
    assert_eq!(siblings, HashSet::new());
}

#[test]
fn a_saving_covers_no_category() {
    assert_eq!(CategoryKind::covered_by(PlanItemType::Saving), None);
    assert_eq!(
        CategoryKind::covered_by(PlanItemType::ExpectedIncome),
        Some(Income)
    );
}

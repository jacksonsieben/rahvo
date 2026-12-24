//! The user's rules about categories (docs/spec/05-categories.md, "Rules").
//! What they do is in `rahvo_domain::categorise::rule`. The rules about
//! transfers are others ([`crate::rules`]), and run first.
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/category-rules?today=` | the user's rules, in the order they apply |
//! | `POST /api/category-rules?at=` | adds one, after the others or in that place |
//! | `PUT /api/category-rules/{id}` | changes one, in its place |
//! | `DELETE /api/category-rules/{id}` | removes one, with what it set |
//! | `PUT /api/category-rules/order` | puts them in another order |
//! | `POST /api/category-rules/preview?today=` | what a change would do; nothing is kept |
//!
//! Every change works all the categories out again, closed months too.

use std::collections::{HashMap, HashSet};

use api_types::category as api;
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post, put},
};
use rahvo_domain::{
    categorise::{
        Tx,
        rule::{Amounts, Conditions, Days, Place, Rule, Side, overtaken},
    },
    category::{Categories, CategoryId},
};
use serde::Deserialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    cards,
    categories::{self, id_of, known},
    categorise::{self, changed, choose, count, recompute},
    json::{JsonBody, PathParam, QueryParams},
    month::{
        Today,
        load::{self as ledger, unexpected},
        view,
    },
    transfers::lock,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/category-rules", get(list).post(add))
        .route("/api/category-rules/order", put(order))
        .route("/api/category-rules/preview", post(preview))
        .route("/api/category-rules/{id}", put(change).delete(remove))
}

/* ---------------------------------------------------------------- reading */

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    payee: Option<String>,
    description: Option<String>,
    counterparty_iban: Option<String>,
    account_id: Option<Uuid>,
    side: Option<String>,
    currency: Option<String>,
    above_minor: Option<i64>,
    below_minor: Option<i64>,
    day_from: Option<i32>,
    day_to: Option<i32>,
    category_id: Option<Uuid>,
    category_key: Option<String>,
}

impl TryFrom<Row> for Rule {
    type Error = ApiError;

    fn try_from(row: Row) -> Result<Self, ApiError> {
        let side = row
            .side
            .map(|side| Side::parse(&side).ok_or_else(|| unexpected("side", &side)))
            .transpose()?;
        let day = |day: i32| u32::try_from(day).map_err(|_| unexpected("day", &day.to_string()));
        let days = match (row.day_from, row.day_to) {
            (Some(from), Some(to)) => Some(Days {
                from: day(from)?,
                to: day(to)?,
            }),
            _ => None,
        };
        Ok(Self {
            id: row.id,
            when: Conditions {
                payee: row.payee,
                description: row.description,
                iban: row.counterparty_iban,
                account: row.account_id,
                side,
                amount: row.currency.map(|currency| Amounts {
                    currency,
                    above_minor: row.above_minor,
                    below_minor: row.below_minor,
                }),
                days,
            },
            category: id_of(row.category_id, row.category_key.as_deref())?,
        })
    }
}

/// The user's rules, in the order they apply.
pub(crate) async fn load(db: &mut PgConnection, user_id: Uuid) -> Result<Vec<Rule>, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, payee, description, counterparty_iban, account_id, side, currency,
                above_minor, below_minor, day_from, day_to, category_id, category_key
         FROM category_rules WHERE user_id = $1
         ORDER BY position, created_at, id",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    rows.into_iter().map(Rule::try_from).collect()
}

pub(crate) fn conditions_to_api(when: Conditions) -> api::RuleConditions {
    api::RuleConditions {
        payee: when.payee,
        description: when.description,
        counterparty_iban: when.iban,
        account_id: when.account,
        side: when.side.map(|side| match side {
            Side::Out => api::MoneySide::Out,
            Side::In => api::MoneySide::In,
        }),
        amount: when.amount.map(|amount| api::RuleAmounts {
            currency: amount.currency,
            above_minor: amount.above_minor,
            below_minor: amount.below_minor,
        }),
        days: when.days.map(|days| api::RuleDays {
            from: days.from,
            to: days.to,
        }),
    }
}

/// The conditions a request has, checked.
pub(crate) fn conditions_from(when: api::RuleConditions) -> Result<Conditions, ApiError> {
    let when = Conditions {
        payee: when.payee,
        description: when.description,
        iban: when.counterparty_iban,
        account: when.account_id,
        side: when.side.map(|side| match side {
            api::MoneySide::Out => Side::Out,
            api::MoneySide::In => Side::In,
        }),
        amount: when.amount.map(|amount| Amounts {
            currency: amount.currency,
            above_minor: amount.above_minor,
            below_minor: amount.below_minor,
        }),
        days: when.days.map(|days| Days {
            from: days.from,
            to: days.to,
        }),
    };
    Ok(when.check()?)
}

async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<Today>,
) -> Result<Json<Vec<api::CategoryRule>>, ApiError> {
    let today = query.day()?;
    let mut db = state.pool.acquire().await?;
    let rules = load(&mut db, user.id).await?;
    if rules.is_empty() {
        return Ok(Json(Vec::new()));
    }
    let loaded = ledger::load(&mut db, user.id, today, None).await?;
    let categories = &loaded.ledger.categories;
    let open = loaded.ledger.periods().last().map(|period| period.start);
    let sorted = categorise::load(&mut db, user.id, categories).await?;
    let (mut set, mut closed) = (HashMap::new(), HashMap::new());
    for one in &sorted {
        let Some(rule) = one.rule else { continue };
        *set.entry(rule).or_insert(0) += 1;
        if open.is_some_and(|start| one.tx.booked_on < start) {
            *closed.entry(rule).or_insert(0) += 1;
        }
    }
    let txs: Vec<Tx> = sorted.into_iter().map(|one| one.tx).collect();
    let late = overtaken(categories, &rules, &txs);
    let of = |counts: &HashMap<Uuid, usize>, id| count(counts.get(&id).copied().unwrap_or(0));
    Ok(Json(
        rules
            .into_iter()
            .map(|rule| api::CategoryRule {
                id: rule.id,
                category: categories.resolve(rule.category).to_string(),
                transactions: of(&set, rule.id),
                closed_transactions: of(&closed, rule.id),
                overtaken: of(&late, rule.id),
                when: conditions_to_api(rule.when),
            })
            .collect(),
    ))
}

/* ---------------------------------------------------------------- writing */

/// Whether a rule can say this: about an account of the user's, and a category
/// of the kind its side has.
pub(crate) async fn check(
    db: &mut PgConnection,
    user_id: Uuid,
    categories: &Categories,
    when: &Conditions,
    category: CategoryId,
) -> Result<(), ApiError> {
    when.check_category(categories, category)?;
    if let Some(account) = when.account {
        let own: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM accounts WHERE user_id = $1 AND id = $2)",
        )
        .bind(user_id)
        .bind(account)
        .fetch_one(db)
        .await?;
        if !own {
            return Err(ApiError::not_found("No such account"));
        }
    }
    Ok(())
}

/// The rule a request has, checked.
async fn read(
    db: &mut PgConnection,
    user_id: Uuid,
    categories: &Categories,
    new: api::NewCategoryRule,
) -> Result<(Conditions, CategoryId), ApiError> {
    let when = conditions_from(new.when)?;
    let category = known(categories, &new.category)?;
    check(db, user_id, categories, &when, category).await?;
    Ok((when, category))
}

/// Adds a rule among `rules`: 0 is the first.
async fn insert(
    db: &mut PgConnection,
    user_id: Uuid,
    rules: &[Rule],
    at: usize,
    when: &Conditions,
    category: CategoryId,
) -> Result<Uuid, ApiError> {
    let amount = when.amount.as_ref();
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO category_rules
             (user_id, position, payee, description, counterparty_iban, account_id, side,
              currency, above_minor, below_minor, day_from, day_to, category_id, category_key)
         VALUES ($1, 0, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
         RETURNING id",
    )
    .bind(user_id)
    .bind(&when.payee)
    .bind(&when.description)
    .bind(&when.iban)
    .bind(when.account)
    .bind(when.side.map(Side::as_str))
    .bind(amount.map(|amount| &amount.currency))
    .bind(amount.and_then(|amount| amount.above_minor))
    .bind(amount.and_then(|amount| amount.below_minor))
    .bind(when.days.map(|days| small(days.from)))
    .bind(when.days.map(|days| small(days.to)))
    .bind(category.own())
    .bind(category.key())
    .fetch_one(&mut *db)
    .await?;
    let mut ids: Vec<Uuid> = rules.iter().map(|rule| rule.id).collect();
    ids.insert(at.min(ids.len()), id);
    put_in_order(db, user_id, &ids).await?;
    Ok(id)
}

/// A day of the month, as its column holds it.
fn small(day: u32) -> i32 {
    i32::try_from(day).unwrap_or(31)
}

async fn put_in_order(
    db: &mut PgConnection,
    user_id: Uuid,
    ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE category_rules r SET position = o.position
         FROM unnest($2::uuid[]) WITH ORDINALITY AS o(id, position)
         WHERE r.user_id = $1 AND r.id = o.id",
    )
    .bind(user_id)
    .bind(ids)
    .execute(db)
    .await?;
    Ok(())
}

/// Keeps the rule that came with a choice, where `place` says. `None` when one
/// said the same already.
pub(crate) async fn keep(
    db: &mut PgConnection,
    user_id: Uuid,
    categories: &Categories,
    rules: &[Rule],
    when: &Conditions,
    category: CategoryId,
    place: Place,
) -> Result<Option<api::KeptRule>, ApiError> {
    let index = |id| rules.iter().position(|rule| rule.id == id);
    let at = match place {
        Place::Instead(id) => {
            let was = rules
                .iter()
                .find(|rule| rule.id == id)
                .ok_or_else(no_rule)?;
            if categories.resolve(was.category) == category {
                return Ok(None);
            }
            set_category(db, user_id, id, category).await?;
            return Ok(Some(api::KeptRule {
                id,
                was: Some(was.category.to_string()),
            }));
        }
        Place::Before(id) => index(id).unwrap_or(rules.len()),
        Place::Last => rules.len(),
    };
    let id = insert(db, user_id, rules, at, when, category).await?;
    Ok(Some(api::KeptRule { id, was: None }))
}

/// Another category for a rule; nothing when the rule is gone by now.
pub(crate) async fn set_category(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    category: CategoryId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE category_rules SET category_id = $3, category_key = $4
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user_id)
    .bind(id)
    .bind(category.own())
    .bind(category.key())
    .execute(db)
    .await?;
    Ok(())
}

/// Removes a rule. Says whether there was one.
pub(crate) async fn delete(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<bool, sqlx::Error> {
    let gone = sqlx::query("DELETE FROM category_rules WHERE user_id = $1 AND id = $2")
        .bind(user_id)
        .bind(id)
        .execute(db)
        .await?;
    Ok(gone.rows_affected() > 0)
}

/// The rules about an account that another takes the place of.
pub(crate) async fn move_account(
    db: &mut PgConnection,
    user_id: Uuid,
    from: Uuid,
    to: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE category_rules SET account_id = $3 WHERE user_id = $1 AND account_id = $2")
        .bind(user_id)
        .bind(from)
        .bind(to)
        .execute(db)
        .await?;
    Ok(())
}

fn no_rule() -> ApiError {
    ApiError::not_found("No such rule")
}

#[derive(Deserialize)]
struct At {
    at: Option<usize>,
}

async fn add(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(place): QueryParams<At>,
    JsonBody(body): JsonBody<api::NewCategoryRule>,
) -> Result<(StatusCode, Json<api::CategoryRuleSaved>), ApiError> {
    let mut db = state.pool.begin().await?;
    lock(&mut db, user.id).await?;
    let categories = categories::load(&mut db, user.id).await?;
    let (when, category) = read(&mut db, user.id, &categories, body).await?;
    let rules = load(&mut db, user.id).await?;
    let at = place.at.unwrap_or(rules.len());
    let id = insert(&mut db, user.id, &rules, at, &when, category).await?;
    recompute(&mut db, user.id).await?;
    db.commit().await?;
    let saved = api::CategoryRuleSaved { id, rest_id: None };
    Ok((StatusCode::CREATED, Json(saved)))
}

async fn change(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::CategoryRuleUpdate>,
) -> Result<Json<api::CategoryRuleSaved>, ApiError> {
    let mut db = state.pool.begin().await?;
    let changed = change_in(&mut db, user.id, id, body.rule, body.keep_rest).await?;
    db.commit().await?;
    Ok(Json(changed.saved))
}

struct Changed {
    saved: api::CategoryRuleSaved,
    /// It fits fewer than before.
    narrows: bool,
}

/// Changes a rule: `PUT /api/category-rules/{id}` and its preview.
async fn change_in(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    new: api::NewCategoryRule,
    keep_rest: bool,
) -> Result<Changed, ApiError> {
    lock(db, user_id).await?;
    let categories = categories::load(db, user_id).await?;
    let rules = load(db, user_id).await?;
    let at = rules
        .iter()
        .position(|rule| rule.id == id)
        .ok_or_else(no_rule)?;
    let (when, category) = read(db, user_id, &categories, new).await?;
    let amount = when.amount.as_ref();
    sqlx::query(
        "UPDATE category_rules
         SET payee = $3, description = $4, counterparty_iban = $5, account_id = $6, side = $7,
             currency = $8, above_minor = $9, below_minor = $10, day_from = $11, day_to = $12,
             category_id = $13, category_key = $14
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user_id)
    .bind(id)
    .bind(&when.payee)
    .bind(&when.description)
    .bind(&when.iban)
    .bind(when.account)
    .bind(when.side.map(Side::as_str))
    .bind(amount.map(|amount| &amount.currency))
    .bind(amount.and_then(|amount| amount.above_minor))
    .bind(amount.and_then(|amount| amount.below_minor))
    .bind(when.days.map(|days| small(days.from)))
    .bind(when.days.map(|days| small(days.to)))
    .bind(category.own())
    .bind(category.key())
    .execute(&mut *db)
    .await?;
    let before = &rules[at];
    let narrows = when.narrows(&before.when);
    let rest_id = if keep_rest && narrows {
        let (when, category) = (&before.when, before.category);
        Some(insert(db, user_id, &rules, at + 1, when, category).await?)
    } else {
        None
    };
    recompute(db, user_id).await?;
    Ok(Changed {
        saved: api::CategoryRuleSaved { id, rest_id },
        narrows,
    })
}

async fn remove(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut db = state.pool.begin().await?;
    remove_in(&mut db, user.id, id).await?;
    db.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Removes a rule: `DELETE /api/category-rules/{id}` and its preview.
async fn remove_in(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    lock(db, user_id).await?;
    if !delete(db, user_id, id).await? {
        return Err(no_rule());
    }
    recompute(db, user_id).await
}

async fn order(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(body): JsonBody<api::CategoryRuleOrder>,
) -> Result<StatusCode, ApiError> {
    let mut db = state.pool.begin().await?;
    order_in(&mut db, user.id, &body.ids).await?;
    db.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reorders the rules: `PUT /api/category-rules/order` and its preview.
async fn order_in(db: &mut PgConnection, user_id: Uuid, ids: &[Uuid]) -> Result<(), ApiError> {
    lock(db, user_id).await?;
    let rules = load(db, user_id).await?;
    let known: HashSet<Uuid> = rules.iter().map(|rule| rule.id).collect();
    let asked: HashSet<Uuid> = ids.iter().copied().collect();
    if known != asked || ids.len() != rules.len() {
        return Err(ApiError::conflict(
            "rules_changed",
            "The rules changed meanwhile: look at them again",
        ));
    }
    put_in_order(db, user_id, ids).await?;
    recompute(db, user_id).await
}

/* ---------------------------------------------------------------- preview */

/// Makes the change in a database transaction that is always rolled back, so
/// the figures are the ones saving it gives, by the same code.
async fn preview(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<Today>,
    JsonBody(change): JsonBody<api::CategoryRuleChange>,
) -> Result<Json<api::CategoryRulePreview>, ApiError> {
    let today = query.day()?;
    let mut db = state.pool.begin().await?;
    lock(&mut db, user.id).await?;
    let loaded = ledger::load(&mut db, user.id, today, None).await?;
    let sorted = categorise::load(&mut db, user.id, &loaded.ledger.categories).await?;

    let mut chosen = HashSet::new();
    let mut narrows = false;
    match change {
        api::CategoryRuleChange::Categorise {
            transaction_ids,
            category,
            rule,
        } => {
            choose(&mut db, user.id, &transaction_ids, Some(&category), rule).await?;
            chosen.extend(transaction_ids);
        }
        api::CategoryRuleChange::Change {
            id,
            rule,
            keep_rest,
        } => {
            let changed = change_in(&mut db, user.id, id, rule, keep_rest).await?;
            narrows = changed.narrows;
        }
        api::CategoryRuleChange::Delete { id } => remove_in(&mut db, user.id, id).await?,
        api::CategoryRuleChange::Order { ids } => order_in(&mut db, user.id, &ids).await?,
    }

    let loaded_after = ledger::load(&mut db, user.id, today, None).await?;
    let sorted_after = categorise::load(&mut db, user.id, &loaded.ledger.categories).await?;
    // What is owed on a card is the same whatever the categories.
    let cards = cards::signals(&mut db, user.id, today, &loaded.currency).await?;
    db.rollback().await?;

    let others: Vec<_> = changed(&sorted, &sorted_after)
        .filter(|(tx, _, _)| !chosen.contains(&tx.id))
        .collect();
    let mut moves: HashMap<(Option<String>, Option<String>), usize> = HashMap::new();
    for (_, from, to) in &others {
        let name = |id: &Option<CategoryId>| id.map(|id| id.to_string());
        *moves.entry((name(from), name(to))).or_default() += 1;
    }
    let mut moves: Vec<_> = moves.into_iter().collect();
    moves.sort_by(|(one, many), (other, more)| more.cmp(many).then_with(|| one.cmp(other)));

    let results: HashMap<_, _> = loaded_after
        .ledger
        .months()
        .iter()
        .map(|month| (month.period.start, month.cascade.free_now_minor))
        .collect();
    let closed = loaded
        .ledger
        .months()
        .iter()
        .filter(|month| month.period.is_closed())
        .filter_map(|month| {
            let before = month.cascade.free_now_minor;
            let after = results.get(&month.period.start).copied().unwrap_or(before);
            let moved = others
                .iter()
                .filter(|(tx, _, _)| month.period.contains(tx.booked_on))
                .count();
            (moved > 0 || before != after).then(|| api::ClosedMonthChange {
                month: month.period.month,
                transactions: count(moved),
                result_before_minor: before,
                result_after_minor: after,
            })
        })
        .collect();

    Ok(Json(api::CategoryRulePreview {
        transactions: count(others.len()),
        moves: moves
            .into_iter()
            .map(|((from, to), many)| api::CategoryMove {
                from,
                to,
                transactions: count(many),
            })
            .collect(),
        closed,
        before: view::view(&loaded, cards.clone(), None)?,
        after: view::view(&loaded_after, cards, None)?,
        narrows,
    }))
}

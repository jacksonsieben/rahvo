//! The category of each transaction (docs/spec/05-categories.md): what the user
//! chooses, and what their rules and Rahvo's suggestions give the rest. The
//! rules of it are in `rahvo_domain::categorise`.
//!
//! | Route | What |
//! |---|---|
//! | `PUT /api/transactions/{id}/category` | gives a transaction a category, or none, and may keep a rule |
//! | `POST /api/transactions/category` | the same, for several at once |
//! | `POST /api/transactions/category/undo` | takes back what one of these two wrote |
//! | `GET /api/transactions/{id}/category-rules` | the ways a rule could know the next one like it |
//! | `GET /api/review/categories` | the transactions without a category, by payee |
//!
//! [`recompute`] runs after the transfers are worked out and after every change
//! to categories or their rules, always over the whole history, and replaces
//! everything but what the user chose.

use std::collections::{HashMap, HashSet};

use api_types::{category as api, review::ReviewTransaction};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post, put},
};
use chrono::NaiveDate;
use rahvo_domain::{
    categorise::{
        By, Reason, SUGGESTER_VERSION, Tx, assign, groups,
        rule::{Conditions, place},
    },
    category::{Categories, CategoryId, CategoryKind, Refused},
    month::is_seen,
    record::AccountKind,
};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    categories::{self, known, maybe_id},
    category_rules::{self, conditions_from, conditions_to_api},
    json::{JsonBody, PathParam},
    month::load::{flow_of, unexpected},
    record::no_transaction,
    transfers::lock,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/transactions/{id}/category", put(set_one))
        .route("/api/transactions/{id}/category-rules", get(offers))
        .route("/api/transactions/category", post(set_many))
        .route("/api/transactions/category/undo", post(undo))
        .route("/api/review/categories", get(questions))
}

/* ---------------------------------------------------------------- reading */

/// The columns of `transaction_categories c`, as [`GIVEN`] names them.
#[derive(Default, sqlx::FromRow)]
pub(crate) struct Given {
    category_id: Option<Uuid>,
    category_key: Option<String>,
    category_source: Option<String>,
    category_rule_id: Option<Uuid>,
    suggested_pct: Option<i32>,
    accepted: Option<bool>,
    reason: Option<String>,
    alike: Option<i32>,
}

/// The columns a [`Given`] is read from.
macro_rules! given_columns {
    () => {
        "c.category_id, c.category_key, c.source AS category_source,
         c.rule_id AS category_rule_id, c.confidence_pct AS suggested_pct, c.accepted,
         c.reason, c.alike"
    };
}
pub(crate) use given_columns;

impl Given {
    fn id(&self) -> Result<Option<CategoryId>, ApiError> {
        maybe_id(self.category_id, self.category_key.as_deref())
    }

    /// The category it was given, unless it is only a question.
    pub fn category(&self) -> Result<Option<CategoryId>, ApiError> {
        if self.category_source.as_deref() == Some("suggestion") && self.accepted != Some(true) {
            return Ok(None);
        }
        self.id()
    }

    fn chosen(&self) -> Result<Option<CategoryId>, ApiError> {
        if self.category_source.as_deref() == Some("user") {
            self.id()
        } else {
            Ok(None)
        }
    }

    /// Only what the user said, not what was worked out.
    pub fn by_user(self) -> Self {
        if self.category_source.as_deref() == Some("user") {
            self
        } else {
            Self::default()
        }
    }

    pub fn rule(&self) -> Option<Uuid> {
        self.category_rule_id
    }

    pub fn suggestion(
        &self,
        categories: &Categories,
    ) -> Result<Option<api::CategorySuggestion>, ApiError> {
        let (Some(reason), Some(id)) = (&self.reason, self.id()?) else {
            return Ok(None);
        };
        let reason = Reason::parse(reason).ok_or_else(|| unexpected("reason", reason))?;
        let count = |value: Option<i32>| value.and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
        Ok(Some(api::CategorySuggestion {
            category: categories.resolve(id).to_string(),
            confidence_pct: count(self.suggested_pct),
            accepted: self.accepted == Some(true),
            reason: match reason {
                Reason::Iban => api::SuggestionReason::Iban,
                Reason::Name => api::SuggestionReason::Name,
                Reason::Description => api::SuggestionReason::Description,
                Reason::MerchantCode => api::SuggestionReason::MerchantCode,
            },
            similar: count(self.alike),
        }))
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    account_id: Uuid,
    counts_on: NaiveDate,
    amount_minor: i64,
    currency: String,
    description: String,
    counterparty_name: Option<String>,
    counterparty_iban: Option<String>,
    merchant_code: Option<String>,
    flow: Option<String>,
    transfer_into: Option<String>,
    transfer_into_tracked: Option<bool>,
    saves: bool,
    kind: String,
    tracked: bool,
    #[sqlx(flatten)]
    given: Given,
}

/// A transaction, and the category it has now.
pub(crate) struct Sorted {
    pub tx: Tx,
    /// The one it counts in.
    pub counted: Option<CategoryId>,
    pub rule: Option<Uuid>,
    /// Whether the month looks at what is spent and earned on its account.
    in_month: bool,
    given: Given,
}

/// Every transaction of the user that wasn't deleted.
pub(crate) async fn load(
    db: &mut PgConnection,
    user_id: Uuid,
    categories: &Categories,
) -> Result<Vec<Sorted>, ApiError> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT t.id, t.account_id, d.counts_on, t.amount_minor, t.currency, t.description,
                t.counterparty_name, t.counterparty_iban,
                -- A bank's, or an Edenred movement's.
                COALESCE(t.raw #>> '{transaction,merchant_category_code}',
                         t.raw #>> '{movement,mcc}') AS merchant_code,
                f.flow, x.kind AS transfer_into, x.tracked AS transfer_into_tracked,
                COALESCE(i.type = 'saving', false) AS saves, a.kind, a.tracked, ",
        given_columns!(),
        " FROM transactions t
         JOIN accounts a ON a.id = t.account_id AND a.user_id = t.user_id
         -- The day the month counts it on: a card purchase, when it was made.
         CROSS JOIN LATERAL (SELECT counts_on(a.kind, t.booked_on, t.raw)) d(counts_on)
         LEFT JOIN transaction_flows f
             ON f.transaction_id = t.id AND f.user_id = t.user_id AND f.source <> 'suggestion'
         LEFT JOIN transaction_plan_items l
             ON l.transaction_id = t.id AND l.user_id = t.user_id AND l.source <> 'suggestion'
         LEFT JOIN plan_items i ON i.id = l.plan_item_id AND i.user_id = l.user_id
         LEFT JOIN transfer_sides s
             ON s.transaction_id = t.id AND s.user_id = t.user_id AND s.review IS NULL
         LEFT JOIN accounts x ON x.id = s.to_account_id AND x.user_id = s.user_id
         LEFT JOIN transaction_categories c
             ON c.transaction_id = t.id AND c.user_id = t.user_id
         WHERE t.user_id = $1 AND t.voided_at IS NULL
         ORDER BY t.id"
    ))
    .bind(user_id)
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|row| {
            let flow = flow_of(
                &row.kind,
                row.flow.as_deref(),
                row.transfer_into.as_deref().zip(row.transfer_into_tracked),
                row.saves,
                row.amount_minor,
            )?;
            let counted = row.given.category()?;
            let kind = AccountKind::parse(&row.kind)
                .ok_or_else(|| unexpected("account kind", &row.kind))?;
            Ok(Sorted {
                counted: counted.and_then(|given| categories.counted(given, flow)),
                rule: row.given.rule(),
                in_month: row.tracked && is_seen(kind, false),
                tx: Tx {
                    id: row.id,
                    account: row.account_id,
                    booked_on: row.counts_on,
                    amount_minor: row.amount_minor,
                    currency: row.currency,
                    description: row.description,
                    counterparty_name: row.counterparty_name,
                    counterparty_iban: row.counterparty_iban,
                    merchant_code: row.merchant_code,
                    flow,
                    chosen: row.given.chosen()?,
                },
                given: row.given,
            })
        })
        .collect()
}

/* -------------------------------------------------------------- recompute */

/// Works out again every category the user didn't choose. The user must be
/// locked ([`lock`]) in a database transaction, so nobody sees it half done.
pub(crate) async fn recompute(db: &mut PgConnection, user_id: Uuid) -> Result<(), ApiError> {
    let categories = categories::load(db, user_id).await?;
    let rules = category_rules::load(db, user_id).await?;
    let txs: Vec<Tx> = load(db, user_id, &categories)
        .await?
        .into_iter()
        .map(|sorted| sorted.tx)
        .collect();
    let assigned = assign(&categories, &rules, &txs);

    sqlx::query("DELETE FROM transaction_categories WHERE user_id = $1 AND source <> 'user'")
        .bind(user_id)
        .execute(&mut *db)
        .await?;
    let ids: Vec<Uuid> = assigned.iter().map(|one| one.tx).collect();
    let own: Vec<Option<Uuid>> = assigned.iter().map(|one| one.category.own()).collect();
    let keys: Vec<Option<&str>> = assigned.iter().map(|one| one.category.key()).collect();
    let by_rule: Vec<Option<Uuid>> = assigned
        .iter()
        .map(|one| match one.by {
            By::Rule(rule) => Some(rule),
            By::Suggestion(_) => None,
        })
        .collect();
    let suggested = assigned.iter().map(|one| match one.by {
        By::Rule(_) => None,
        By::Suggestion(suggestion) => Some(suggestion),
    });
    let number = |value: usize| i32::try_from(value).unwrap_or(i32::MAX);
    let confidence: Vec<Option<i32>> = suggested
        .clone()
        .map(|one| one.map(|one| i32::try_from(one.confidence_pct).unwrap_or(100)))
        .collect();
    let reasons: Vec<Option<&str>> = suggested
        .clone()
        .map(|one| one.map(|one| one.reason.as_str()))
        .collect();
    let alike: Vec<Option<i32>> = suggested
        .clone()
        .map(|one| one.map(|one| number(one.similar)))
        .collect();
    let accepted: Vec<bool> = suggested
        .map(|one| one.is_some_and(|one| one.accepted))
        .collect();
    sqlx::query(
        "INSERT INTO transaction_categories
             (transaction_id, user_id, category_id, category_key, source, rule_id,
              confidence_pct, suggester_version, reason, alike, accepted)
         SELECT r.tx, $1, r.own, r.key,
                CASE WHEN r.rule IS NULL THEN 'suggestion' ELSE 'rule' END, r.rule,
                r.confidence, CASE WHEN r.rule IS NULL THEN $2 END, r.reason, r.alike, r.accepted
         FROM unnest($3::uuid[], $4::uuid[], $5::text[], $6::uuid[], $7::integer[], $8::text[],
                     $9::integer[], $10::boolean[])
              AS r(tx, own, key, rule, confidence, reason, alike, accepted)",
    )
    .bind(user_id)
    .bind(SUGGESTER_VERSION)
    .bind(ids)
    .bind(own)
    .bind(keys)
    .bind(by_rule)
    .bind(confidence)
    .bind(reasons)
    .bind(alike)
    .bind(accepted)
    .execute(db)
    .await?;
    Ok(())
}

/* ----------------------------------------------------------------- choose */

async fn set_one(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::TransactionCategoryRequest>,
) -> Result<Json<api::Categorised>, ApiError> {
    let mut db = state.pool.begin().await?;
    let category = body.category.as_deref();
    let done = choose(&mut db, user.id, &[id], category, body.rule).await?;
    db.commit().await?;
    Ok(Json(done))
}

async fn set_many(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(body): JsonBody<api::CategoriseRequest>,
) -> Result<Json<api::Categorised>, ApiError> {
    let mut db = state.pool.begin().await?;
    let category = body.category.as_deref();
    let done = choose(&mut db, user.id, &body.transaction_ids, category, body.rule).await?;
    db.commit().await?;
    Ok(Json(done))
}

/// Gives transactions a category, or takes away the one the user chose, and
/// keeps the rule that comes with it. All of it or nothing.
pub(crate) async fn choose(
    db: &mut PgConnection,
    user_id: Uuid,
    ids: &[Uuid],
    category: Option<&str>,
    rule: Option<api::RuleConditions>,
) -> Result<api::Categorised, ApiError> {
    if ids.is_empty() {
        return Err(ApiError::bad_request(
            "There is no transaction to categorise",
        ));
    }
    lock(db, user_id).await?;
    let categories = categories::load(db, user_id).await?;
    let category = category
        .map(|category| known(&categories, category))
        .transpose()?;
    let before = load(db, user_id, &categories).await?;
    let ids: HashSet<Uuid> = ids.iter().copied().collect();
    let these: Vec<&Tx> = before
        .iter()
        .map(|sorted| &sorted.tx)
        .filter(|tx| ids.contains(&tx.id))
        .collect();
    if these.len() != ids.len() {
        return Err(no_transaction());
    }
    if let Some(category) = category
        && these
            .iter()
            .any(|tx| categories.counted(category, tx.flow).is_none())
    {
        return Err(Refused::WrongKind.into());
    }
    let chosen = these
        .iter()
        .map(|tx| api::ChosenCategory {
            transaction_id: tx.id,
            category: tx.chosen.map(|id| id.to_string()),
        })
        .collect();

    let given: Vec<(Uuid, Option<CategoryId>)> = these.iter().map(|tx| (tx.id, category)).collect();
    write(db, user_id, &given).await?;
    let rule = match (rule, category) {
        (None, _) => None,
        (Some(_), None) => {
            return Err(ApiError::bad_request("A rule needs a category"));
        }
        (Some(when), Some(category)) => {
            let when = conditions_from(when)?;
            category_rules::check(db, user_id, &categories, &when, category).await?;
            let rules = category_rules::load(db, user_id).await?;
            let place = place(&categories, &rules, &when, category, &these);
            category_rules::keep(db, user_id, &categories, &rules, &when, category, place).await?
        }
    };
    recompute(db, user_id).await?;
    let others = changed(&before, &load(db, user_id, &categories).await?)
        .filter(|(tx, _, _)| !ids.contains(&tx.id))
        .count();
    Ok(api::Categorised {
        before: chosen,
        rule,
        others: count(others),
    })
}

/// The transactions that count in another category than they did: from which, and
/// to which.
pub(crate) fn changed<'a>(
    before: &'a [Sorted],
    after: &'a [Sorted],
) -> impl Iterator<Item = (&'a Tx, Option<CategoryId>, Option<CategoryId>)> {
    let was: HashMap<Uuid, Option<CategoryId>> = before
        .iter()
        .map(|sorted| (sorted.tx.id, sorted.counted))
        .collect();
    after.iter().filter_map(move |sorted| {
        let was = was.get(&sorted.tx.id).copied().flatten();
        (was != sorted.counted).then_some((&sorted.tx, was, sorted.counted))
    })
}

/// Writes what the user chose for each transaction; `None` forgets it.
/// [`recompute`] has to follow.
pub(crate) async fn write(
    db: &mut PgConnection,
    user_id: Uuid,
    chosen: &[(Uuid, Option<CategoryId>)],
) -> Result<(), sqlx::Error> {
    let ids: Vec<Uuid> = chosen.iter().map(|(id, _)| *id).collect();
    sqlx::query(
        "DELETE FROM transaction_categories WHERE user_id = $1 AND transaction_id = ANY($2)",
    )
    .bind(user_id)
    .bind(&ids)
    .execute(&mut *db)
    .await?;
    let given = chosen
        .iter()
        .filter_map(|(id, category)| Some((*id, (*category)?)));
    let ids: Vec<Uuid> = given.clone().map(|(id, _)| id).collect();
    let own: Vec<Option<Uuid>> = given.clone().map(|(_, category)| category.own()).collect();
    let keys: Vec<Option<&str>> = given.map(|(_, category)| category.key()).collect();
    // One that isn't there any more is left out.
    sqlx::query(
        "INSERT INTO transaction_categories
             (transaction_id, user_id, category_id, category_key, source)
         SELECT t.id, t.user_id, r.own, r.key, 'user'
         FROM unnest($2::uuid[], $3::uuid[], $4::text[]) AS r(tx, own, key)
         JOIN transactions t ON t.id = r.tx AND t.user_id = $1",
    )
    .bind(user_id)
    .bind(ids)
    .bind(own)
    .bind(keys)
    .execute(db)
    .await?;
    Ok(())
}

async fn undo(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(done): JsonBody<api::Categorised>,
) -> Result<StatusCode, ApiError> {
    let mut db = state.pool.begin().await?;
    lock(&mut db, user.id).await?;
    let categories = categories::load(&mut db, user.id).await?;
    // As it was, also when it is archived or merged by now.
    let read = |category: &str| {
        CategoryId::parse(category)
            .filter(|id| categories.kind(*id).is_some())
            .ok_or(Refused::NotFound)
    };
    // The last word on each transaction, however often the body names it.
    let mut before = HashMap::new();
    for one in &done.before {
        let category = one.category.as_deref().map(read).transpose()?;
        before.insert(one.transaction_id, category);
    }
    write(&mut db, user.id, &before.into_iter().collect::<Vec<_>>()).await?;
    if let Some(rule) = done.rule {
        match rule.was.as_deref().map(read).transpose()? {
            Some(was) => category_rules::set_category(&mut db, user.id, rule.id, was).await?,
            None => {
                category_rules::delete(&mut db, user.id, rule.id).await?;
            }
        }
    }
    recompute(&mut db, user.id).await?;
    db.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/* -------------------------------------------------------------------- ask */

async fn offers(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<Json<Vec<api::RuleConditions>>, ApiError> {
    let mut db = state.pool.acquire().await?;
    let categories = categories::load(&mut db, user.id).await?;
    let sorted = load(&mut db, user.id, &categories).await?;
    let one = sorted
        .iter()
        .find(|sorted| sorted.tx.id == id)
        .ok_or_else(no_transaction)?;
    Ok(Json(
        Conditions::offers(&one.tx)
            .into_iter()
            .map(conditions_to_api)
            .collect(),
    ))
}

async fn questions(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<api::CategoryQuestion>>, ApiError> {
    let mut db = state.pool.acquire().await?;
    let categories = categories::load(&mut db, user.id).await?;
    let sorted = load(&mut db, user.id, &categories).await?;
    let given: HashMap<Uuid, &Given> = sorted.iter().map(|one| (one.tx.id, &one.given)).collect();
    let asked = sorted
        .iter()
        .filter(|sorted| sorted.in_month && sorted.counted.is_none())
        .map(|sorted| &sorted.tx);
    let mut questions = Vec::new();
    for group in groups(asked) {
        let suggestions = group
            .txs
            .iter()
            .map(|tx| match given.get(&tx.id) {
                Some(given) => given.suggestion(&categories),
                None => Ok(None),
            })
            .collect::<Result<Vec<_>, ApiError>>()?;
        // One answer is for all of them, so one suggestion is too.
        let category = |one: &Option<api::CategorySuggestion>| {
            one.as_ref().map(|suggestion| suggestion.category.clone())
        };
        let agree = suggestions
            .iter()
            .all(|one| category(one) == category(&suggestions[0]));
        questions.push(api::CategoryQuestion {
            kind: match group.kind {
                CategoryKind::Expense => api::CategoryKind::Expense,
                CategoryKind::Income => api::CategoryKind::Income,
            },
            transactions: group.txs.iter().map(|tx| shown(tx)).collect(),
            suggestion: suggestions.into_iter().next().flatten().filter(|_| agree),
            rules: group.rules.into_iter().map(conditions_to_api).collect(),
        });
    }
    Ok(Json(questions))
}

fn shown(tx: &Tx) -> ReviewTransaction {
    ReviewTransaction {
        id: tx.id,
        account_id: tx.account,
        booked_on: tx.booked_on,
        amount_minor: tx.amount_minor,
        currency: tx.currency.clone(),
        description: tx.description.clone(),
        counterparty_name: tx.counterparty_name.clone(),
        counterparty_iban: tx.counterparty_iban.clone(),
    }
}

pub(crate) fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

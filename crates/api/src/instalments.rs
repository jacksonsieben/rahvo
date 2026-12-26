//! Card purchases paid in instalments (docs/spec/07-credit-cards.md). The rules
//! are in `rahvo_domain::instalment`; this keeps what the user says of a purchase.
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/instalments` | the purchases paid in instalments, and the lines said to be none |
//! | `POST /api/instalments` | splits a purchase booked whole |
//! | `POST /api/instalments/preview` | what splitting it gives; nothing is saved |
//! | `PUT /api/instalments/{id}/{number}` | corrects one: its capital, and the bank's lines of its interest |
//! | `DELETE /api/instalments/{id}` | undoes it; lines that read like instalments are not asked about again |
//! | `PUT /api/instalments/{id}/end` | what was left is all on one statement: paid off, or refunded |
//! | `DELETE /api/instalments/{id}/end` | it goes on as before |
//!
//! Lines that read like instalments become a plan through the review queue. All
//! but the `DELETE`s take `?today=`, as the month does.

use std::collections::{BTreeMap, HashMap, HashSet};

use api_types::{instalment as api, review::ReviewQuestion};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{delete, get, post, put},
};
use chrono::NaiveDate;
use rahvo_domain::{
    instalment::{
        COUNT_MAX, COUNT_MIN, Charged, Correction, Instalment, Instalments, Plan, Split,
        State as Stands, Worked, first_months, interest::Interest,
    },
    record,
};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    cards::{Card, cards},
    json::{JsonBody, PathParam, QueryParams},
    month::{Today, load::unexpected},
    review::Shown,
    transfers::{lock, recompute},
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/instalments", get(list).post(split))
        .route("/api/instalments/preview", post(preview))
        .route("/api/instalments/{id}", delete(undo))
        .route("/api/instalments/{id}/{number}", put(correct))
        .route("/api/instalments/{id}/end", put(end).delete(go_on))
}

/* -------------------------------------------------------------- reading */

/// What the user said of the purchases of a card.
#[derive(Default)]
pub(crate) struct Said {
    pub plans: Vec<(Plan, Made)>,
    pub declined: HashSet<Uuid>,
}

/// What a plan has besides what is worked out from it.
#[derive(Clone, Copy)]
pub(crate) struct Made {
    on: NaiveDate,
    ended_why: Option<api::InstalmentsEndReason>,
}

#[derive(sqlx::FromRow)]
struct PlanRow {
    id: Uuid,
    account_id: Uuid,
    transaction_id: Uuid,
    count: Option<i32>,
    total_minor: Option<i64>,
    first_month: Option<NaiveDate>,
    rate_millipct: Option<i32>,
    tax_millipct: Option<i32>,
    ended_month: Option<NaiveDate>,
    ended_why: Option<String>,
    made_on: NaiveDate,
}

#[derive(sqlx::FromRow)]
struct CorrectionRow {
    plan_id: Uuid,
    number: i32,
    capital_minor: Option<i64>,
    interest_id: Option<Uuid>,
    tax_id: Option<Uuid>,
}

/// What the user corrected of the instalments of each plan.
async fn corrections(
    db: &mut PgConnection,
    user_id: Uuid,
) -> Result<HashMap<Uuid, BTreeMap<u32, Correction>>, ApiError> {
    let rows: Vec<CorrectionRow> = sqlx::query_as(
        "SELECT plan_id, number, capital_minor, interest_id, tax_id
         FROM instalment_corrections WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let mut all: HashMap<Uuid, BTreeMap<u32, Correction>> = HashMap::new();
    for row in rows {
        let number = u32::try_from(row.number)
            .map_err(|_| unexpected("instalment number", &row.number.to_string()))?;
        all.entry(row.plan_id).or_default().insert(
            number,
            Correction {
                capital_minor: row.capital_minor,
                interest: row.interest_id,
                tax: row.tax_id,
            },
        );
    }
    Ok(all)
}

/// The interest of a plan as it is stored.
fn stored_interest(rate: i32, tax: i32) -> Result<Interest, ApiError> {
    u32::try_from(rate)
        .ok()
        .zip(u32::try_from(tax).ok())
        .and_then(|(rate, tax)| Interest::new(rate, tax))
        .ok_or_else(|| unexpected("interest of instalments", &format!("{rate} {tax}")))
}

/// What the user said, by card.
pub(crate) async fn said(
    db: &mut PgConnection,
    user_id: Uuid,
    cards: &[Uuid],
) -> Result<HashMap<Uuid, Said>, ApiError> {
    let rows: Vec<PlanRow> = sqlx::query_as(
        "SELECT p.id, t.account_id, p.transaction_id, p.count, p.total_minor, p.first_month,
                p.rate_millipct, p.tax_millipct, p.ended_month, p.ended_why, p.created_at::date AS made_on
         FROM instalment_plans p
         JOIN transactions t ON t.id = p.transaction_id AND t.user_id = p.user_id
         WHERE p.user_id = $1 AND t.account_id = ANY($2) AND t.voided_at IS NULL
         ORDER BY p.created_at, p.id",
    )
    .bind(user_id)
    .bind(cards)
    .fetch_all(&mut *db)
    .await?;
    let mut corrections = corrections(db, user_id).await?;
    let mut said: HashMap<Uuid, Said> = HashMap::new();
    for row in rows {
        let split = match (row.count, row.total_minor, row.first_month) {
            (Some(count), Some(total_minor), Some(first)) => Some(Split {
                count: u32::try_from(count)
                    .map_err(|_| unexpected("instalment count", &count.to_string()))?,
                total_minor,
                first,
                interest: row
                    .rate_millipct
                    .zip(row.tax_millipct)
                    .map(|(rate, tax)| stored_interest(rate, tax))
                    .transpose()?,
            }),
            _ => None,
        };
        let plan = Plan {
            id: row.id,
            transaction: row.transaction_id,
            split,
            ended: row.ended_month,
            corrections: corrections.remove(&row.id).unwrap_or_default(),
        };
        let made = Made {
            on: row.made_on,
            ended_why: match row.ended_why.as_deref() {
                None => None,
                Some("paid_off") => Some(api::InstalmentsEndReason::PaidOff),
                Some("refunded") => Some(api::InstalmentsEndReason::Refunded),
                Some(other) => return Err(unexpected("end of instalments", other)),
            },
        };
        said.entry(row.account_id)
            .or_default()
            .plans
            .push((plan, made));
    }
    let declined: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT t.account_id, n.transaction_id FROM declined_instalments n
         JOIN transactions t ON t.id = n.transaction_id AND t.user_id = n.user_id
         WHERE n.user_id = $1 AND t.account_id = ANY($2)",
    )
    .bind(user_id)
    .bind(cards)
    .fetch_all(db)
    .await?;
    for (account, transaction) in declined {
        said.entry(account)
            .or_default()
            .declined
            .insert(transaction);
    }
    Ok(said)
}

pub(crate) fn state(stands: Stands) -> api::InstalmentState {
    match stands {
        Stands::Unseen => api::InstalmentState::Unseen,
        Stands::Billed => api::InstalmentState::Billed,
        Stands::Open => api::InstalmentState::Open,
        Stands::ToCome => api::InstalmentState::ToCome,
        Stands::Dropped => api::InstalmentState::Dropped,
    }
}

fn instalments(worked: &Worked) -> Vec<api::Instalment> {
    let charge = |charged: Charged| api::InstalmentCharge {
        amount_minor: charged.amount_minor,
        transaction_id: charged.transaction,
        by_hand: charged.by_hand,
    };
    let one = |one: &Instalment| api::Instalment {
        number: one.number,
        month: one.month,
        on: one.on,
        amount_minor: one.amount_minor,
        state: state(one.state),
        transaction_id: one.transaction,
        capital_minor: one.capital_minor,
        by_hand: one.by_hand,
        charges: one.charges.map(|charges| api::InstalmentCharges {
            interest: charge(charges.interest),
            tax: charge(charges.tax),
        }),
    };
    worked.instalments.iter().map(one).collect()
}

/// The plans of a card as the API sends them, the newest purchase first.
pub(crate) fn plans(card: &Card, found: &Instalments) -> Vec<api::InstalmentPlan> {
    let mut plans: Vec<api::InstalmentPlan> = found
        .plans
        .iter()
        .filter_map(|worked| {
            let id = worked.plan?;
            let (_, made) = card.said.plans.iter().find(|(plan, _)| plan.id == id)?;
            let bought = |one: &&rahvo_domain::instalment::Purchase| one.id == worked.transaction;
            Some(api::InstalmentPlan {
                id,
                account_id: card.row.id,
                transaction_id: worked.transaction,
                name: worked.name.clone(),
                bought_on: worked
                    .purchase_minor
                    .and_then(|_| card.purchases.iter().find(bought))
                    .map(|purchase| purchase.on),
                purchase_minor: worked.purchase_minor,
                total_minor: worked.total_minor,
                interest: worked.interest.map(|interest| api::InstalmentInterest {
                    rate_millipct: interest.rate(),
                    tax_millipct: interest.tax(),
                }),
                instalments: instalments(worked),
                ended: worked
                    .ended
                    .zip(made.ended_why)
                    .map(|(month, why)| api::InstalmentsEnd { month, why }),
                made_on: made.on,
            })
        })
        .collect();
    plans.sort_by_key(|plan| {
        let first = plan.instalments.first().map(|one| one.on);
        std::cmp::Reverse((plan.bought_on.or(first), plan.id))
    });
    plans
}

/// A card with its instalments, as of `today`.
async fn all(
    db: &mut PgConnection,
    user_id: Uuid,
    today: NaiveDate,
) -> Result<Vec<(Card, Instalments)>, ApiError> {
    let cards = cards(db, user_id, None, today).await?;
    Ok(cards
        .into_iter()
        .map(|card| {
            let found = card.instalments(&card.calendar, today);
            (card, found)
        })
        .collect())
}

async fn list(
    State(app): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<Today>,
) -> Result<Json<api::InstalmentPlans>, ApiError> {
    let today = query.day()?;
    let mut db = app.pool.acquire().await?;
    let cards = all(&mut db, user.id, today).await?;
    let declined = cards.iter().flat_map(|(_, found)| &found.declined);
    Ok(Json(api::InstalmentPlans {
        plans: cards
            .iter()
            .flat_map(|(card, found)| plans(card, found))
            .collect(),
        declined: declined
            .flat_map(|worked| {
                worked.instalments.iter().filter_map(|one| {
                    Some(api::DeclinedInstalment {
                        transaction_id: one.transaction?,
                        number: one.number,
                        count: worked.count(),
                    })
                })
            })
            .collect(),
    }))
}

/* ------------------------------------------------------------ in Review */

/// The lines that read like instalments, each with the day of its newest.
pub(crate) async fn questions(
    db: &mut PgConnection,
    user_id: Uuid,
    today: NaiveDate,
    shown: &Shown<'_>,
) -> Result<Vec<(NaiveDate, ReviewQuestion)>, ApiError> {
    let cards = all(db, user_id, today).await?;
    let asked = cards
        .iter()
        .filter(|(card, _)| card.row.tracked)
        .flat_map(|(_, found)| &found.found)
        .filter_map(|worked| {
            let line = worked
                .instalments
                .iter()
                .find(|one| one.transaction == Some(worked.transaction))?;
            Some((
                line.on,
                ReviewQuestion::Instalments {
                    transaction: shown.transaction(worked.transaction)?,
                    name: worked.name.clone(),
                    number: line.number,
                    instalments: instalments(worked),
                    total_minor: worked.total_minor,
                },
            ))
        });
    Ok(asked.collect())
}

/// The purchase, among the ones that read like instalments, that a line is of.
async fn read_like(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    today: NaiveDate,
    declined_too: bool,
) -> Result<Vec<Uuid>, ApiError> {
    let cards = all(db, user_id, today).await?;
    cards
        .iter()
        .flat_map(|(_, found)| {
            let declined = found.declined.iter().filter(|_| declined_too);
            found.found.iter().chain(declined)
        })
        .map(Worked::transactions)
        .find(|lines| lines.contains(&id))
        .ok_or_else(crate::review::answered_already)
}

/// "Yes, they are": also of what was said to be none before.
pub(crate) async fn accept(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    today: NaiveDate,
) -> Result<Uuid, ApiError> {
    let lines = read_like(db, user_id, id, today, true).await?;
    sqlx::query("DELETE FROM declined_instalments WHERE user_id = $1 AND transaction_id = ANY($2)")
        .bind(user_id)
        .bind(lines)
        .execute(&mut *db)
        .await?;
    Ok(sqlx::query_scalar(
        "INSERT INTO instalment_plans (user_id, transaction_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(user_id)
    .bind(id)
    .fetch_one(db)
    .await?)
}

pub(crate) async fn decline(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    today: NaiveDate,
) -> Result<(), ApiError> {
    read_like(db, user_id, id, today, false).await?;
    write_declined(db, user_id, id).await
}

async fn write_declined(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO declined_instalments (transaction_id, user_id) VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(user_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Takes back what an answer in Review said.
pub(crate) async fn forget_answer(
    db: &mut PgConnection,
    user_id: Uuid,
    plan: Option<Uuid>,
    declined: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM instalment_plans WHERE user_id = $1 AND id = $2 AND count IS NULL")
        .bind(user_id)
        .bind(plan)
        .execute(&mut *db)
        .await?;
    sqlx::query("DELETE FROM declined_instalments WHERE user_id = $1 AND transaction_id = $2")
        .bind(user_id)
        .bind(declined)
        .execute(db)
        .await?;
    Ok(())
}

/* ------------------------------------------------------------ splitting */

fn invalid(code: &'static str, message: &'static str) -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, code, message)
}

/// Splits a purchase: `POST /api/instalments` and its previews.
pub(crate) async fn split_in(
    db: &mut PgConnection,
    user_id: Uuid,
    new: &api::NewInstalments,
    today: NaiveDate,
) -> Result<Uuid, ApiError> {
    lock(db, user_id).await?;
    let cards = all(db, user_id, today).await?;
    let bought = |(card, found): &(Card, Instalments)| {
        let purchase = card
            .purchases
            .iter()
            .find(|one| one.id == new.transaction_id)?;
        Some((card.calendar.clone(), found.clone(), purchase.clone()))
    };
    let (calendar, found, purchase) = cards.iter().find_map(bought).ok_or_else(|| {
        ApiError::conflict(
            "not_a_card_purchase",
            "Only money spent with a credit card can be split in instalments",
        )
    })?;
    if calendar.terms.is_none() {
        return Err(ApiError::conflict(
            "card_days_missing",
            "The card needs its closing and due days first",
        ));
    }
    let taken = |worked: &Worked| worked.transactions().contains(&new.transaction_id);
    if found.plans.iter().any(taken) {
        return Err(ApiError::conflict(
            "already_in_instalments",
            "This purchase is in instalments already",
        ));
    }
    if !(COUNT_MIN..=COUNT_MAX).contains(&new.count) {
        return Err(invalid(
            "instalment_count_invalid",
            "A purchase is split in 2 to 99 instalments",
        ));
    }
    let months = first_months(&calendar, purchase.on);
    let first = match new.first_statement {
        None => months.first().copied(),
        Some(month) => months.into_iter().find(|one| *one == month),
    }
    .ok_or_else(|| {
        invalid(
            "first_statement_invalid",
            "The first instalment is on the statement of the purchase or one of the next two",
        )
    })?;
    let interest = new
        .interest
        .map(|said| {
            Interest::new(said.rate_millipct, said.tax_millipct).ok_or_else(|| {
                invalid(
                    "instalment_interest_invalid",
                    "The interest is above 0% and up to 1000% a year, and its tax up to 100% of it",
                )
            })
        })
        .transpose()?;
    if interest.is_some() && new.total_minor.is_some() {
        return Err(invalid(
            "instalments_total_invalid",
            "With its interest known, what is paid in the end is worked out",
        ));
    }
    let cost = -purchase.amount_minor;
    let total_minor = new.total_minor.map_or(Ok(cost), record::planned)?;
    if total_minor < cost {
        return Err(invalid(
            "instalments_total_invalid",
            "The instalments add up to at least what the purchase cost",
        ));
    }
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO instalment_plans (user_id, transaction_id, count, total_minor, first_month,
                                       rate_millipct, tax_millipct)
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(user_id)
    .bind(new.transaction_id)
    .bind(i32::try_from(new.count).unwrap_or(i32::MAX))
    .bind(total_minor)
    .bind(first)
    .bind(interest.and_then(|interest| i32::try_from(interest.rate()).ok()))
    .bind(interest.and_then(|interest| i32::try_from(interest.tax()).ok()))
    .fetch_one(&mut *db)
    .await?;
    // What a statement asks for tells its payment.
    recompute(db, user_id).await?;
    Ok(id)
}

/// The plan `id`, and the card it is on.
async fn find(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    today: NaiveDate,
) -> Result<(Card, api::InstalmentPlan), ApiError> {
    for (card, found) in all(db, user_id, today).await? {
        let mut plans = plans(&card, &found);
        if let Some(at) = plans.iter().position(|plan| plan.id == id) {
            return Ok((card, plans.swap_remove(at)));
        }
    }
    Err(no_plan())
}

fn no_plan() -> ApiError {
    ApiError::not_found("No such purchase in instalments")
}

async fn split(
    State(app): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<Today>,
    JsonBody(new): JsonBody<api::NewInstalments>,
) -> Result<(StatusCode, Json<api::InstalmentPlan>), ApiError> {
    let today = query.day()?;
    let mut db = app.pool.begin().await?;
    let id = split_in(&mut db, user.id, &new, today).await?;
    let (_, plan) = find(&mut db, user.id, id, today).await?;
    db.commit().await?;
    Ok((StatusCode::CREATED, Json(plan)))
}

/// It is split in a database transaction that is always rolled back.
async fn preview(
    State(app): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<Today>,
    JsonBody(new): JsonBody<api::NewInstalments>,
) -> Result<Json<api::InstalmentsPreview>, ApiError> {
    let today = query.day()?;
    let mut db = app.pool.begin().await?;
    let id = split_in(&mut db, user.id, &new, today).await?;
    let (card, plan) = find(&mut db, user.id, id, today).await?;
    db.rollback().await?;
    let bought_on = plan.bought_on.ok_or_else(ApiError::internal)?;
    Ok(Json(api::InstalmentsPreview {
        first_statements: first_months(&card.calendar, bought_on)
            .into_iter()
            .map(|month| api::FirstStatement {
                month,
                closes_on: card.calendar.closes_on(month),
            })
            .collect(),
        instalments: plan.instalments,
        total_minor: plan.total_minor,
    }))
}

/* ------------------------------------------------------- correcting one */

/// Keeps all that the user says of one instalment, in place of what they said
/// before.
async fn correct(
    State(app): State<AppState>,
    user: CurrentUser,
    PathParam((id, number)): PathParam<(Uuid, u32)>,
    QueryParams(query): QueryParams<Today>,
    JsonBody(said): JsonBody<api::InstalmentCorrection>,
) -> Result<StatusCode, ApiError> {
    let today = query.day()?;
    let mut db = app.pool.begin().await?;
    lock(&mut db, user.id).await?;
    let cards = all(&mut db, user.id, today).await?;
    let (card, worked) = cards
        .iter()
        .find_map(|(card, found)| {
            let worked = found.plans.iter().find(|worked| worked.plan == Some(id))?;
            Some((card, worked))
        })
        .ok_or_else(no_plan)?;
    // The bank's own lines say what they are.
    if worked.purchase_minor.is_none() {
        return Err(ApiError::conflict(
            "instalments_by_lines",
            "The bank writes a line for each of these instalments",
        ));
    }
    if !worked.instalments.iter().any(|one| one.number == number) {
        return Err(ApiError::not_found("No such instalment"));
    }
    let capital = said.capital_minor.map(record::planned).transpose()?;
    if capital.is_some_and(|capital| !worked.may_have(number, capital)) {
        return Err(invalid(
            "instalment_capital_invalid",
            "The capital of all the instalments adds up to what they pay off",
        ));
    }
    check_lines(card, worked, id, number, &said)?;
    sqlx::query(
        "DELETE FROM instalment_corrections WHERE user_id = $1 AND plan_id = $2 AND number = $3",
    )
    .bind(user.id)
    .bind(id)
    .bind(i32::try_from(number).unwrap_or(i32::MAX))
    .execute(&mut *db)
    .await?;
    let lines = [said.interest_transaction_id, said.tax_transaction_id];
    if capital.is_some() || lines.iter().any(Option::is_some) {
        sqlx::query(
            "INSERT INTO instalment_corrections
                 (user_id, plan_id, number, capital_minor, interest_id, tax_id)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(user.id)
        .bind(id)
        .bind(i32::try_from(number).unwrap_or(i32::MAX))
        .bind(capital)
        .bind(said.interest_transaction_id)
        .bind(said.tax_transaction_id)
        .execute(&mut *db)
        .await?;
    }
    recompute(&mut db, user.id).await?;
    db.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The lines the user says are the interest and the tax of an instalment: two of
/// the card's, that are nothing else in a plan.
fn check_lines(
    card: &Card,
    worked: &Worked,
    id: Uuid,
    number: u32,
    said: &api::InstalmentCorrection,
) -> Result<(), ApiError> {
    let lines: Vec<Uuid> = [said.interest_transaction_id, said.tax_transaction_id]
        .into_iter()
        .flatten()
        .collect();
    if lines.is_empty() {
        return Ok(());
    }
    let is_free = |line: &Uuid| {
        card.purchases.iter().any(|one| one.id == *line)
            && !card.said.plans.iter().any(|(plan, _)| {
                plan.transaction == *line
                    || plan.corrections.iter().any(|(of, said)| {
                        (plan.id, *of) != (id, number)
                            && [said.interest, said.tax].contains(&Some(*line))
                    })
            })
    };
    let twice = lines.len() == 2 && lines[0] == lines[1];
    if worked.interest.is_none() || twice || !lines.iter().all(is_free) {
        return Err(ApiError::conflict(
            "not_an_instalment_charge",
            "Only a line of the card that is in no other instalment can be its interest or its tax",
        ));
    }
    Ok(())
}

/* --------------------------------------------------- ending and undoing */

/// Ends a plan: `PUT /api/instalments/{id}/end` and its preview.
pub(crate) async fn end_in(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    end: &api::InstalmentsEnd,
    today: NaiveDate,
) -> Result<(), ApiError> {
    lock(db, user_id).await?;
    let (_, plan) = find(db, user_id, id, today).await?;
    // The lines the bank wrote stay as they are: only what comes after can go.
    let seen = plan
        .instalments
        .iter()
        .rfind(|one| one.transaction_id.is_some());
    let from = seen.or(plan.instalments.first()).map(|one| one.month);
    let to = plan.instalments.last().map(|one| one.month);
    let fits = from.is_some_and(|from| from <= end.month) && to.is_some_and(|to| end.month <= to);
    if !fits {
        return Err(invalid(
            "end_statement_invalid",
            "The instalments end at one of the statements that bill them",
        ));
    }
    sqlx::query(
        "UPDATE instalment_plans SET ended_month = $3, ended_why = $4
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user_id)
    .bind(id)
    .bind(end.month)
    .bind(match end.why {
        api::InstalmentsEndReason::PaidOff => "paid_off",
        api::InstalmentsEndReason::Refunded => "refunded",
    })
    .execute(&mut *db)
    .await?;
    recompute(db, user_id).await
}

async fn end(
    State(app): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    QueryParams(query): QueryParams<Today>,
    JsonBody(body): JsonBody<api::InstalmentsEnd>,
) -> Result<StatusCode, ApiError> {
    let today = query.day()?;
    let mut db = app.pool.begin().await?;
    end_in(&mut db, user.id, id, &body, today).await?;
    db.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn go_on(
    State(app): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut db = app.pool.begin().await?;
    lock(&mut db, user.id).await?;
    let changed = sqlx::query(
        "UPDATE instalment_plans SET ended_month = NULL, ended_why = NULL
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user.id)
    .bind(id)
    .execute(&mut *db)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(no_plan());
    }
    recompute(&mut db, user.id).await?;
    db.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn undo(
    State(app): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut db = app.pool.begin().await?;
    lock(&mut db, user.id).await?;
    let gone: Option<(Uuid, bool)> = sqlx::query_as(
        "DELETE FROM instalment_plans WHERE user_id = $1 AND id = $2
         RETURNING transaction_id, count IS NULL",
    )
    .bind(user.id)
    .bind(id)
    .fetch_optional(&mut *db)
    .await?;
    let (transaction, by_lines) = gone.ok_or_else(no_plan)?;
    if by_lines {
        write_declined(&mut db, user.id, transaction).await?;
    }
    recompute(&mut db, user.id).await?;
    db.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/* ------------------------------------------------- a purchase rewritten */

/// A transaction written by hand was written again: its instalments are of the
/// new one, while it is still a purchase of a card.
pub(crate) async fn carry_over(
    db: &mut PgConnection,
    user_id: Uuid,
    old: Uuid,
    new: Uuid,
) -> Result<(), ApiError> {
    let moved: Option<(Uuid, Uuid, NaiveDate, Option<NaiveDate>, bool)> = sqlx::query_as(
        "UPDATE instalment_plans p
         SET transaction_id = n.id,
             -- Without interest, what is paid is what it cost.
             total_minor = CASE WHEN p.total_minor = -o.amount_minor
                                  OR p.total_minor < -n.amount_minor
                                THEN -n.amount_minor ELSE p.total_minor END
         FROM transactions o, transactions n
         JOIN accounts a ON a.id = n.account_id AND a.user_id = n.user_id
         WHERE p.user_id = $1 AND p.transaction_id = $2 AND o.user_id = $1 AND o.id = $2
           AND n.user_id = $1 AND n.id = $3 AND n.amount_minor < 0 AND a.kind = 'credit_card'
         RETURNING p.id, a.id, n.booked_on, p.first_month, n.amount_minor <> o.amount_minor",
    )
    .bind(user_id)
    .bind(old)
    .bind(new)
    .fetch_optional(&mut *db)
    .await?;
    if let Some((plan, .., true)) = moved {
        // What the user said each one pays was of another amount.
        sqlx::query(
            "UPDATE instalment_corrections SET capital_minor = NULL
             WHERE user_id = $1 AND plan_id = $2",
        )
        .bind(user_id)
        .bind(plan)
        .execute(&mut *db)
        .await?;
    }
    if let Some((plan, account, bought_on, Some(first), _)) = moved {
        // Bought on another day, it may be on another statement.
        let card = cards(db, user_id, Some(account), bought_on).await?.pop();
        let months = card.map(|card| first_months(&card.calendar, bought_on));
        if let Some((from, to)) = months.and_then(|all| Some((*all.first()?, *all.last()?))) {
            sqlx::query(
                "UPDATE instalment_plans
                 SET first_month = $3,
                     ended_month = CASE WHEN ended_month < $3 THEN $3 ELSE ended_month END
                 WHERE user_id = $1 AND id = $2",
            )
            .bind(user_id)
            .bind(plan)
            .bind(first.clamp(from, to))
            .execute(&mut *db)
            .await?;
        }
    }
    // It may be the bank's line of the interest or the tax of another purchase.
    sqlx::query(
        "UPDATE instalment_corrections
         SET interest_id = CASE WHEN interest_id = $2 THEN $3 ELSE interest_id END,
             tax_id = CASE WHEN tax_id = $2 THEN $3 ELSE tax_id END
         WHERE user_id = $1 AND $2 IN (interest_id, tax_id)",
    )
    .bind(user_id)
    .bind(old)
    .bind(new)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "UPDATE declined_instalments SET transaction_id = $3
         WHERE user_id = $1 AND transaction_id = $2",
    )
    .bind(user_id)
    .bind(old)
    .bind(new)
    .execute(db)
    .await?;
    Ok(())
}

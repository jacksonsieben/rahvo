//! Plan items suggested from payments that repeat (spec 01, "Suggested plan
//! items"). They are found by `rahvo_domain::month::recurring` each time Review
//! asks; only "not a plan item" is kept.

use std::collections::{HashMap, HashSet};

use api_types::{
    month::{NewPlanItem, PlanItemType, Window},
    review::{Answered, ReviewQuestion, ReviewTransaction},
};
use axum::http::StatusCode;
use chrono::NaiveDate;
use rahvo_domain::month::{
    Tx,
    recurring::Recurring,
    salary::{Payer, description_key},
};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{ApiError, month, plan, review::answered_already};

struct Found {
    suggested: Vec<Recurring>,
    txs: HashMap<Uuid, Tx>,
    /// Of every one of them, and of the plan.
    currency: String,
}

async fn find(db: &mut PgConnection, user_id: Uuid, today: NaiveDate) -> Result<Found, ApiError> {
    let declined: Vec<String> =
        sqlx::query_scalar("SELECT payer_key FROM declined_recurring WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(&mut *db)
            .await?;
    let loaded = month::load::load(db, user_id, today, None).await?;
    Ok(Found {
        suggested: loaded.ledger.recurring(&declined.into_iter().collect()),
        txs: loaded
            .ledger
            .txs
            .into_iter()
            .map(|tx| (tx.id, tx))
            .collect(),
        currency: loaded.currency,
    })
}

/// What repeats and may be a plan item, each with the day of its newest payment.
/// One with a payment that another question is about (`asked`) waits for that
/// answer: it may be no spending at all.
pub(crate) async fn questions(
    db: &mut PgConnection,
    user_id: Uuid,
    today: NaiveDate,
    asked: &HashSet<Uuid>,
) -> Result<Vec<(NaiveDate, ReviewQuestion)>, ApiError> {
    let found = find(db, user_id, today).await?;
    let questions = found
        .suggested
        .iter()
        .filter(|one| !one.payments.iter().any(|id| asked.contains(id)))
        .filter_map(|one| {
            let payments: Vec<ReviewTransaction> = one
                .payments
                .iter()
                .map(|id| transaction(found.txs.get(id)?, &found.currency))
                .collect::<Option<_>>()?;
            let newest = payments.first()?;
            Some((
                newest.booked_on,
                ReviewQuestion::PlanItem {
                    name: name(&found.txs.get(&newest.id)?.payer),
                    amount_minor: one.amount_minor,
                    repeat: one.rhythm.as_ref().map(plan::repeat_to_api),
                    due_day: one.due_day,
                    next: Window {
                        on: one.next.0,
                        until: one.next.1,
                    },
                    payments,
                },
            ))
        });
    Ok(questions.collect())
}

/// The payee, or what stands for one without the words that change.
fn name(payer: &Payer) -> String {
    let said = payer.name.as_deref().map(str::trim);
    let description = payer.description.as_deref().unwrap_or_default();
    said.filter(|name| !name.is_empty())
        .map(str::to_owned)
        .or_else(|| description_key(description))
        .unwrap_or_else(|| description.to_owned())
}

fn transaction(tx: &Tx, currency: &str) -> Option<ReviewTransaction> {
    Some(ReviewTransaction {
        id: tx.id,
        account_id: tx.payer.account?,
        booked_on: tx.booked_on,
        amount_minor: tx.amount_minor,
        currency: currency.to_owned(),
        description: tx.payer.description.clone().unwrap_or_default(),
        counterparty_name: tx.payer.name.clone(),
        counterparty_iban: tx.payer.iban.clone(),
    })
}

/// The suggestion a payment is in: another device may have answered first.
async fn suggested_by(
    db: &mut PgConnection,
    user_id: Uuid,
    transaction: Uuid,
    today: NaiveDate,
) -> Result<Recurring, ApiError> {
    let found = find(db, user_id, today).await?;
    found
        .suggested
        .into_iter()
        .find(|one| one.payments.contains(&transaction))
        .ok_or_else(answered_already)
}

/// "Add to the plan": adds the item as the user left the form, and links to it
/// the payments it was suggested from.
pub(crate) async fn accept(
    db: &mut PgConnection,
    user_id: Uuid,
    transaction: Uuid,
    item: NewPlanItem,
    today: NaiveDate,
    answered: &mut Answered,
) -> Result<(), ApiError> {
    // Linked to a saving, what was spent would become money kept.
    if !matches!(item.kind, PlanItemType::Fixed | PlanItemType::Variable) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "not_an_expense_item",
            "What was paid can only be a fixed item or an envelope",
        ));
    }
    let suggested = suggested_by(db, user_id, transaction, today).await?;
    let id = plan::write(db, user_id, item, today).await?;
    // Said to be in no plan item, one has a row already.
    sqlx::query(
        "INSERT INTO transaction_plan_items (transaction_id, user_id, plan_item_id, source)
         SELECT paid, $1, $3, 'user' FROM unnest($2::uuid[]) AS paid
         ON CONFLICT (transaction_id) DO UPDATE
         SET plan_item_id = excluded.plan_item_id, source = excluded.source",
    )
    .bind(user_id)
    .bind(&suggested.payments)
    .bind(id)
    .execute(db)
    .await?;
    answered.plan_item_id = Some(id);
    answered.planned_transaction_ids = suggested.payments;
    Ok(())
}

/// "Not a plan item": nothing paid to them is suggested again.
pub(crate) async fn decline(
    db: &mut PgConnection,
    user_id: Uuid,
    transaction: Uuid,
    today: NaiveDate,
) -> Result<Uuid, ApiError> {
    let suggested = suggested_by(db, user_id, transaction, today).await?;
    Ok(sqlx::query_scalar(
        "INSERT INTO declined_recurring (user_id, payer_key) VALUES ($1, $2) RETURNING id",
    )
    .bind(user_id)
    .bind(suggested.payer_key)
    .fetch_one(db)
    .await?)
}

/// Takes back what an answer in Review said.
pub(crate) async fn forget_answer(
    db: &mut PgConnection,
    user_id: Uuid,
    answered: &Answered,
) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM declined_recurring WHERE user_id = $1 AND id = $2")
        .bind(user_id)
        .bind(answered.declined_recurring_id)
        .execute(&mut *db)
        .await?;
    let Some(item) = answered.plan_item_id else {
        return Ok(());
    };
    sqlx::query(
        "DELETE FROM transaction_plan_items
         WHERE user_id = $1 AND plan_item_id = $2 AND transaction_id = ANY($3)",
    )
    .bind(user_id)
    .bind(item)
    .bind(&answered.planned_transaction_ids)
    .execute(&mut *db)
    .await?;
    plan::take_back(db, user_id, item).await
}

//! Money between a user's own accounts (docs/spec/03-transfers.md). The rules
//! are in `rahvo_domain::transfer`; this reads what they need and keeps what
//! they find.
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/transactions/{id}/transfer` | why Rahvo took this transaction and another for one movement |
//! | `DELETE /api/transactions/{id}/transfer` | "not a transfer": undoes the one this transaction is in |
//! | `GET /api/transfers/rejected` | what the user said is no transfer, or no account of theirs, newest first |
//! | `DELETE /api/transfers/rejected/{id}` | takes that back: it can be found again |
//!
//! [`recompute`] runs after every sync and every change that matters, always
//! over the whole history, and replaces everything the matcher found before. What
//! the user said is never touched. [`schedule`] does it for the users whose
//! transfers an older matcher found, or nobody looked for yet.

use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

use api_types::{
    month as api,
    review::{ReviewTransaction, TransferSignal},
};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{delete, get},
};
use chrono::{DateTime, NaiveDate, Utc};
use rahvo_domain::{
    annotation::AnnotationSource,
    categorise::SUGGESTER_VERSION,
    flow::Flow,
    month::plan::PlanItemType,
    sync::minor_units,
    transfer::{
        Account, Card, Conversion, MATCHER_VERSION, Pool, Rejection, Review, Sides, Tx, Why,
        rates::{Rate, Rates},
        rule::Way,
        takes_part,
    },
};
use serde_json::Value;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::{
    ApiError, AppState, auth::CurrentUser, cards, categorise, json::PathParam,
    month::load::unexpected, record::no_transaction, review::answered_already, rules,
};

/// How often the server looks for users whose transfers are out of date.
const LOOK_EVERY: Duration = Duration::from_secs(30);

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/transactions/{id}/transfer", get(why).delete(undo))
        .route("/api/transfers/rejected", get(rejected))
        .route("/api/transfers/rejected/{id}", delete(accept_again))
}

/* --------------------------------------------------------------- routes */

async fn undo(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<Json<api::TransferUndone>, ApiError> {
    let mut db = state.pool.begin().await?;
    let undone = undo_in(&mut db, user.id, id).await?;
    db.commit().await?;
    Ok(Json(undone))
}

/// Why the two sides were matched. The weights are the ones of now, as when it was
/// found: it is found again whenever they change.
async fn why(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<Json<api::TransferWhy>, ApiError> {
    let mut db = state.pool.acquire().await?;
    let sides: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT debit_tx_id, credit_tx_id FROM transfers
         WHERE user_id = $1 AND source = 'suggestion' AND $2 IN (debit_tx_id, credit_tx_id)
           AND debit_tx_id IS NOT NULL AND credit_tx_id IS NOT NULL",
    )
    .bind(user.id)
    .bind(id)
    .fetch_optional(&mut *db)
    .await?;
    let nothing = || ApiError::not_found("Rahvo matched this transaction with no other");
    let (debit, credit) = sides.ok_or_else(nothing)?;
    let pool = load(&mut db, user.id, Utc::now().date_naive()).await?;
    let (confidence_pct, reasons) = pool.reasons(debit, credit).ok_or_else(nothing)?;
    let paid = pool.txs.iter().find(|tx| tx.id == credit).and_then(|tx| {
        let account = pool.accounts.iter().find(|one| one.id == tx.account)?;
        let statement = account.card.as_ref()?.paid_on(tx.booked_on)?;
        Some(api::PaidStatement {
            account_id: account.id,
            month: statement.month,
            total_minor: statement.total_minor,
        })
    });
    Ok(Json(api::TransferWhy {
        confidence_pct,
        reasons: reasons
            .into_iter()
            .map(|reason| api::TransferReason {
                why: signal(reason.why),
                pct: reason.pct,
            })
            .collect(),
        statement: paid,
    }))
}

fn signal(why: Why) -> TransferSignal {
    match why {
        Why::SameAmount => TransferSignal::SameAmount,
        Why::Converted => TransferSignal::Converted,
        Why::DaysApart(_) => TransferSignal::DaysApart,
        Why::DebitIban => TransferSignal::DebitIban,
        Why::CreditIban => TransferSignal::CreditIban,
        Why::OtherIban => TransferSignal::OtherIban,
        Why::Reference => TransferSignal::Reference,
        Why::OwnName => TransferSignal::OwnName,
        Why::Wording => TransferSignal::Wording,
        Why::PaysCard => TransferSignal::PaysCard,
        Why::StatementTotal(_) => TransferSignal::StatementTotal,
    }
}

/// "Not a transfer": `DELETE /api/transactions/{id}/transfer` and its preview.
pub(crate) async fn undo_in(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<api::TransferUndone, ApiError> {
    lock(db, user_id).await?;
    let found: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT transfer_id, source FROM transfer_sides
         WHERE user_id = $1 AND transaction_id = $2 ORDER BY source = 'user' DESC LIMIT 1",
    )
    .bind(user_id)
    .bind(id)
    .fetch_optional(&mut *db)
    .await?;
    let (transfer_id, source) =
        found.ok_or_else(|| ApiError::not_found("This transaction is in no transfer"))?;
    if source != "user" {
        let rejection_id = Some(reject(db, user_id, transfer_id).await?);
        recompute(db, user_id).await?;
        return Ok(api::TransferUndone { rejection_id });
    }
    // Only the wrong side may have been picked: nothing is rejected.
    let said: bool = sqlx::query_scalar(
        "DELETE FROM transfers WHERE user_id = $1 AND id = $2
         RETURNING said_account_id IS NOT NULL",
    )
    .bind(user_id)
    .bind(transfer_id)
    .fetch_one(&mut *db)
    .await?;
    recompute(db, user_id).await?;
    // The rule kept with "between my accounts" would say it again at once.
    let ruled: Option<Uuid> = sqlx::query_scalar(
        "SELECT transfer_id FROM transfer_sides
         WHERE user_id = $1 AND transaction_id = $2 AND source = 'rule' AND $3",
    )
    .bind(user_id)
    .bind(id)
    .bind(said)
    .fetch_optional(&mut *db)
    .await?;
    let rejection_id = match ruled {
        Some(transfer_id) => {
            let rejection_id = reject(db, user_id, transfer_id).await?;
            recompute(db, user_id).await?;
            Some(rejection_id)
        }
        None => None,
    };
    Ok(api::TransferUndone { rejection_id })
}

/// Keeps a "no" to a transfer the matcher found.
async fn reject(
    db: &mut PgConnection,
    user_id: Uuid,
    transfer_id: Uuid,
) -> Result<Uuid, sqlx::Error> {
    // It may be there: what was said since doesn't take it back.
    sqlx::query_scalar(
        "INSERT INTO transfer_rejections
             (user_id, debit_tx_id, credit_tx_id, counter_account_id)
         SELECT user_id, debit_tx_id, credit_tx_id, counter_account_id
         FROM transfers WHERE user_id = $1 AND id = $2
         ON CONFLICT (debit_tx_id, credit_tx_id, counter_account_id)
             DO UPDATE SET user_id = excluded.user_id
         RETURNING id",
    )
    .bind(user_id)
    .bind(transfer_id)
    .fetch_one(db)
    .await
}

/// "Between my accounts": keeps that a transaction is money to or from another
/// account of the user's, whatever Rahvo thought. Its other side is found by the
/// recompute that has to follow.
pub(crate) async fn say(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    with: Uuid,
) -> Result<Uuid, ApiError> {
    let (account, amount_minor): (Uuid, i64) = sqlx::query_as(
        "SELECT account_id, amount_minor FROM transactions
         WHERE id = $1 AND user_id = $2 AND voided_at IS NULL",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(&mut *db)
    .await?
    .ok_or_else(no_transaction)?;
    if account == with {
        return Err(ApiError::bad_request(
            "A transfer goes from one account to another",
        ));
    }
    let way = Way::of(amount_minor)
        .ok_or_else(|| ApiError::bad_request("Nothing moved in this transaction"))?;
    let own: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM accounts WHERE id = $1 AND user_id = $2)")
            .bind(with)
            .bind(user_id)
            .fetch_one(&mut *db)
            .await?;
    if !own {
        return Err(ApiError::not_found("No such account"));
    }
    let said: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM transfer_sides
                        WHERE user_id = $1 AND transaction_id = $2 AND source = 'user')",
    )
    .bind(user_id)
    .bind(id)
    .fetch_one(&mut *db)
    .await?;
    if said {
        return Err(answered_already());
    }
    // What it was called before, and what it paid, is no longer so.
    for delete in [
        "DELETE FROM transaction_flows WHERE user_id = $1 AND transaction_id = $2",
        "DELETE FROM transaction_plan_items l WHERE l.user_id = $1 AND l.transaction_id = $2
           AND NOT EXISTS (SELECT 1 FROM plan_items i
                           WHERE i.user_id = $1 AND i.id = l.plan_item_id
                             AND i.type = 'saving')",
    ] {
        sqlx::query(delete)
            .bind(user_id)
            .bind(id)
            .execute(&mut *db)
            .await?;
    }
    let (debit, credit) = match way {
        Way::Out => (Some(id), None),
        Way::In => (None, Some(id)),
    };
    Ok(sqlx::query_scalar(
        "INSERT INTO transfers (user_id, debit_tx_id, credit_tx_id, counter_account_id,
                                said_account_id, source)
         VALUES ($1, $2, $3, $4, $4, 'user') RETURNING id",
    )
    .bind(user_id)
    .bind(debit)
    .bind(credit)
    .bind(with)
    .fetch_one(db)
    .await?)
}

#[derive(sqlx::FromRow)]
struct RejectedRow {
    id: Uuid,
    debit_tx_id: Option<Uuid>,
    credit_tx_id: Option<Uuid>,
    counter_account_id: Option<Uuid>,
    iban: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct SideRow {
    id: Uuid,
    account_id: Uuid,
    booked_on: NaiveDate,
    amount_minor: i64,
    currency: String,
    description: String,
    counterparty_name: Option<String>,
    counterparty_iban: Option<String>,
}

async fn rejected(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<api::RejectedTransfer>>, ApiError> {
    let mut db = state.pool.begin().await?;
    // One about a deleted transaction says nothing anymore.
    let rows: Vec<RejectedRow> = sqlx::query_as(
        "SELECT r.id, r.debit_tx_id, r.credit_tx_id, r.counter_account_id, NULL AS iban,
                r.created_at
         FROM transfer_rejections r
         WHERE r.user_id = $1
           AND NOT EXISTS (SELECT 1 FROM transactions t
                           WHERE t.user_id = $1 AND t.id IN (r.debit_tx_id, r.credit_tx_id)
                             AND t.voided_at IS NOT NULL)
         UNION ALL
         SELECT id, NULL, NULL, NULL, iban, created_at FROM declined_ibans WHERE user_id = $1
         ORDER BY created_at DESC, id",
    )
    .bind(user.id)
    .fetch_all(&mut *db)
    .await?;
    let ids: Vec<Uuid> = rows
        .iter()
        .flat_map(|row| [row.debit_tx_id, row.credit_tx_id])
        .flatten()
        .collect();
    let sides: Vec<SideRow> = sqlx::query_as(
        "SELECT id, account_id, booked_on, amount_minor, currency, description,
                counterparty_name, counterparty_iban
         FROM transactions WHERE user_id = $1 AND id = ANY($2)",
    )
    .bind(user.id)
    .bind(ids)
    .fetch_all(&mut *db)
    .await?;
    let sides: HashMap<Uuid, ReviewTransaction> = sides
        .into_iter()
        .map(|row| {
            let side = ReviewTransaction {
                id: row.id,
                account_id: row.account_id,
                booked_on: row.booked_on,
                amount_minor: row.amount_minor,
                currency: row.currency,
                description: row.description,
                counterparty_name: row.counterparty_name,
                counterparty_iban: row.counterparty_iban,
            };
            (row.id, side)
        })
        .collect();
    let side = |id: Option<Uuid>| id.and_then(|id| sides.get(&id).cloned());
    Ok(Json(
        rows.into_iter()
            .map(|row| api::RejectedTransfer {
                id: row.id,
                debit: side(row.debit_tx_id),
                credit: side(row.credit_tx_id),
                account_id: row.counter_account_id,
                iban: row.iban,
                rejected_at: row.created_at,
            })
            .collect(),
    ))
}

async fn accept_again(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut db = state.pool.begin().await?;
    lock(&mut db, user.id).await?;
    if !take_back(&mut db, user.id, &[id]).await? {
        return Err(ApiError::not_found("Nothing was rejected with that id"));
    }
    recompute(&mut db, user.id).await?;
    db.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Forgets a "no", about a transfer or about an IBAN. Says whether there was one.
pub(crate) async fn take_back(
    db: &mut PgConnection,
    user_id: Uuid,
    ids: &[Uuid],
) -> Result<bool, sqlx::Error> {
    let mut gone = 0;
    for delete in [
        "DELETE FROM transfer_rejections WHERE user_id = $1 AND id = ANY($2)",
        "DELETE FROM declined_ibans WHERE user_id = $1 AND id = ANY($2)",
    ] {
        gone += sqlx::query(delete)
            .bind(user_id)
            .bind(ids)
            .execute(&mut *db)
            .await?
            .rows_affected();
    }
    Ok(gone > 0)
}

/* ------------------------------------------------------------ recompute */

/// One recompute of a user at a time, until the transaction ends. The last one
/// to run sees what every other wrote. Taken before any row that a transfer
/// refers to is locked against that.
pub(crate) async fn lock(db: &mut PgConnection, user_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR NO KEY UPDATE")
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Works out a user's transfers again, and then their categories. `db` must be in a database transaction,
/// so nobody sees them half done.
pub(crate) async fn recompute(db: &mut PgConnection, user_id: Uuid) -> Result<(), ApiError> {
    lock(db, user_id).await?;
    let today = Utc::now().date_naive();
    let matched = load(db, user_id, today).await?.matched();
    let found = matched.transfers;

    sqlx::query("DELETE FROM transfers WHERE user_id = $1 AND source IN ('rule', 'suggestion')")
        .bind(user_id)
        .execute(&mut *db)
        .await?;
    keep_said(db, user_id, &matched.said).await?;
    let (mut debits, mut credits, mut accounts) = (Vec::new(), Vec::new(), Vec::new());
    for transfer in &found {
        let (debit, credit, account) = match transfer.sides {
            Sides::Pair { debit, credit } => (Some(debit), Some(credit), None),
            Sides::To { debit, account } => (Some(debit), None, Some(account)),
            Sides::From { credit, account } => (None, Some(credit), Some(account)),
        };
        debits.push(debit);
        credits.push(credit);
        accounts.push(account);
    }
    let confidence: Vec<i32> = found
        .iter()
        .map(|t| i32::try_from(t.confidence_pct).unwrap_or(100))
        .collect();
    let rules: Vec<Option<Uuid>> = found.iter().map(|t| t.rule).collect();
    let review: Vec<Option<&str>> = found.iter().map(|t| t.review.map(Review::as_str)).collect();
    sqlx::query(
        "INSERT INTO transfers
             (user_id, debit_tx_id, credit_tx_id, counter_account_id, source, confidence_pct,
              matcher_version, review, rule_id)
         SELECT $1, r.debit, r.credit, r.account,
                CASE WHEN r.rule IS NULL THEN 'suggestion' ELSE 'rule' END,
                r.confidence, $2, r.review, r.rule
         FROM unnest($3::uuid[], $4::uuid[], $5::uuid[], $6::integer[], $7::text[], $8::uuid[])
              AS r(debit, credit, account, confidence, review, rule)",
    )
    .bind(user_id)
    .bind(MATCHER_VERSION)
    .bind(debits)
    .bind(credits)
    .bind(accounts)
    .bind(confidence)
    .bind(review)
    .bind(rules)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "INSERT INTO transfer_passes (user_id, matcher_version, ran_on, suggester_version)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (user_id) DO UPDATE
         SET matcher_version = excluded.matcher_version, ran_on = excluded.ran_on,
             suggester_version = excluded.suggester_version",
    )
    .bind(user_id)
    .bind(MATCHER_VERSION)
    .bind(today)
    .bind(SUGGESTER_VERSION)
    .execute(&mut *db)
    .await?;
    // What is no expense or income has no category.
    categorise::recompute(db, user_id).await
}

/// Writes the other sides found of what the user said is between two accounts.
/// Only that changes in their rows: which transaction there is it may change with
/// what the bank brings, and what they said doesn't.
async fn keep_said(
    db: &mut PgConnection,
    user_id: Uuid,
    found: &[(Uuid, Uuid)],
) -> Result<(), sqlx::Error> {
    // All of them alone first: one may now have what was another's.
    for forget in [
        "UPDATE transfers x SET debit_tx_id = NULL, counter_account_id = x.said_account_id
         FROM transactions t
         WHERE x.user_id = $1 AND t.user_id = $1 AND t.id = x.debit_tx_id
           AND t.account_id = x.said_account_id AND x.credit_tx_id IS NOT NULL",
        "UPDATE transfers x SET credit_tx_id = NULL, counter_account_id = x.said_account_id
         FROM transactions t
         WHERE x.user_id = $1 AND t.user_id = $1 AND t.id = x.credit_tx_id
           AND t.account_id = x.said_account_id AND x.debit_tx_id IS NOT NULL",
    ] {
        sqlx::query(forget).bind(user_id).execute(&mut *db).await?;
    }
    let (said, others): (Vec<Uuid>, Vec<Uuid>) = found.iter().copied().unzip();
    sqlx::query(
        "UPDATE transfers x
         SET debit_tx_id = COALESCE(x.debit_tx_id, f.other),
             credit_tx_id = COALESCE(x.credit_tx_id, f.other),
             counter_account_id = NULL
         FROM unnest($2::uuid[], $3::uuid[]) AS f(said, other)
         WHERE x.user_id = $1 AND x.said_account_id IS NOT NULL
           AND f.said IN (x.debit_tx_id, x.credit_tx_id)",
    )
    .bind(user_id)
    .bind(said)
    .bind(others)
    .execute(db)
    .await?;
    Ok(())
}

/// [`recompute`], in a database transaction of its own.
pub(crate) async fn recompute_user(pool: &PgPool, user_id: Uuid) -> Result<(), ApiError> {
    let mut db = pool.begin().await?;
    recompute(&mut db, user_id).await?;
    db.commit().await?;
    Ok(())
}

/// Works out the transfers, and the categories, of every user whose last pass was
/// by another matcher or suggester, or never ran, and once a day of the ones with
/// money on its way: it may be late by now. Says how many users it did.
pub async fn recompute_stale(pool: &PgPool) -> Result<usize, sqlx::Error> {
    let users: Vec<Uuid> = sqlx::query_scalar(
        "SELECT u.id FROM users u
         LEFT JOIN transfer_passes p ON p.user_id = u.id
         WHERE p.user_id IS NULL OR p.matcher_version <> $1
            OR p.suggester_version IS DISTINCT FROM $3
            OR (p.ran_on < $2 AND EXISTS (
                    SELECT 1 FROM transfer_sides s
                    WHERE s.user_id = u.id AND s.in_transit AND s.review IS NULL))
         ORDER BY u.id",
    )
    .bind(MATCHER_VERSION)
    .bind(Utc::now().date_naive())
    .bind(SUGGESTER_VERSION)
    .fetch_all(pool)
    .await?;
    for &user_id in &users {
        if let Err(error) = recompute_user(pool, user_id).await {
            tracing::warn!("matching a user's transfers failed: {}", error.code());
        }
    }
    Ok(users.len())
}

/// [`recompute_stale`] when the server starts and twice a minute from then on.
pub fn schedule(pool: PgPool) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(LOOK_EVERY);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            match recompute_stale(&pool).await {
                Ok(0) => {}
                Ok(users) => tracing::info!("matched the transfers of {users} user(s)"),
                Err(error) => tracing::warn!("cannot look for transfers to match: {error}"),
            }
        }
    });
}

/// A transaction written by hand was written again: what the user said about its
/// transfers is about the new one, unless the money now goes the other way, or it
/// went to the account they said is on the other side, or left it.
pub(crate) async fn carry_over(
    db: &mut PgConnection,
    user_id: Uuid,
    old: Uuid,
    new: Uuid,
) -> Result<(), sqlx::Error> {
    for update in [
        "UPDATE transfers x SET debit_tx_id = n.id FROM transactions o, transactions n
         WHERE x.user_id = $1 AND x.debit_tx_id = $2 AND x.source = 'user'
           AND (x.said_account_id IS NULL
                OR (o.account_id = x.said_account_id) = (n.account_id = x.said_account_id))
           AND o.user_id = $1 AND o.id = $2 AND n.user_id = $1 AND n.id = $3
           AND sign(o.amount_minor) = sign(n.amount_minor)",
        "UPDATE transfers x SET credit_tx_id = n.id FROM transactions o, transactions n
         WHERE x.user_id = $1 AND x.credit_tx_id = $2 AND x.source = 'user'
           AND (x.said_account_id IS NULL
                OR (o.account_id = x.said_account_id) = (n.account_id = x.said_account_id))
           AND o.user_id = $1 AND o.id = $2 AND n.user_id = $1 AND n.id = $3
           AND sign(o.amount_minor) = sign(n.amount_minor)",
        "UPDATE transfer_rejections x SET debit_tx_id = n.id FROM transactions o, transactions n
         WHERE x.user_id = $1 AND x.debit_tx_id = $2
           AND o.user_id = $1 AND o.id = $2 AND n.user_id = $1 AND n.id = $3
           AND sign(o.amount_minor) = sign(n.amount_minor)",
        "UPDATE transfer_rejections x SET credit_tx_id = n.id FROM transactions o, transactions n
         WHERE x.user_id = $1 AND x.credit_tx_id = $2
           AND o.user_id = $1 AND o.id = $2 AND n.user_id = $1 AND n.id = $3
           AND sign(o.amount_minor) = sign(n.amount_minor)",
        "UPDATE transfer_waits SET debit_tx_id = $3 WHERE user_id = $1 AND debit_tx_id = $2",
    ] {
        sqlx::query(update)
            .bind(user_id)
            .bind(old)
            .bind(new)
            .execute(&mut *db)
            .await?;
    }
    Ok(())
}

/* ----------------------------------------------------- what it reads */

#[derive(sqlx::FromRow)]
struct AccountRow {
    id: Uuid,
    currency: String,
    iban: Option<String>,
    tracked: bool,
    seen_from: Option<NaiveDate>,
}

#[derive(sqlx::FromRow)]
struct TxRow {
    id: Uuid,
    account_id: Uuid,
    connection_id: Option<Uuid>,
    booked_on: NaiveDate,
    value_on: Option<NaiveDate>,
    amount_minor: i64,
    description: String,
    counterparty_name: Option<String>,
    counterparty_iban: Option<String>,
    created_at: DateTime<Utc>,
    entry_reference: Option<String>,
    reference_number: Option<String>,
    exchange: Option<String>,
    flow: Option<String>,
    flow_source: Option<String>,
    linked: Option<String>,
}

/// Everything a user's transfers, and the questions about them, are worked out
/// from.
pub(crate) async fn load(
    db: &mut PgConnection,
    user_id: Uuid,
    today: NaiveDate,
) -> Result<Pool, ApiError> {
    let name: String = sqlx::query_scalar("SELECT COALESCE(name, '') FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(&mut *db)
        .await?;
    let accounts: Vec<AccountRow> = sqlx::query_as(
        "SELECT a.id, a.currency, a.iban, a.tracked,
                CASE WHEN a.tracked AND a.shared AND c.id IS NOT NULL
                          AND c.removed_at IS NULL
                     THEN a.history_start END AS seen_from
         FROM accounts a
         LEFT JOIN connections c ON c.id = a.connection_id AND c.user_id = a.user_id
         WHERE a.user_id = $1 ORDER BY a.id",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;
    let mut signals: HashMap<Uuid, Card> = HashMap::new();
    for card in cards::cards(db, user_id, None, today).await? {
        signals.insert(card.row.id, card.signals(today)?);
    }
    let accounts: Vec<Account> = accounts
        .into_iter()
        .map(|row| Account {
            card: signals.remove(&row.id),
            id: row.id,
            currency: row.currency,
            iban: row.iban,
            seen_from: row.seen_from,
            tracked: row.tracked,
        })
        .collect();

    let rows: Vec<TxRow> = sqlx::query_as(
        "SELECT t.id, t.account_id, a.connection_id, t.booked_on, t.value_on, t.amount_minor,
                t.description, t.counterparty_name, t.counterparty_iban, t.created_at,
                t.raw #>> '{transaction,entry_reference}' AS entry_reference,
                t.raw #>> '{transaction,reference_number}' AS reference_number,
                t.raw #>> '{transaction,exchange_rate}' AS exchange,
                f.flow, f.source AS flow_source, i.type AS linked
         FROM transactions t
         JOIN accounts a ON a.id = t.account_id AND a.user_id = t.user_id
         LEFT JOIN transaction_flows f ON f.transaction_id = t.id AND f.user_id = t.user_id
         LEFT JOIN transaction_plan_items l
             ON l.transaction_id = t.id AND l.user_id = t.user_id AND l.source <> 'suggestion'
         LEFT JOIN plan_items i ON i.id = l.plan_item_id AND i.user_id = l.user_id
         WHERE t.user_id = $1 AND t.voided_at IS NULL
           -- Only the other side of what they said is still looked for.
           AND NOT EXISTS (SELECT 1 FROM transfer_sides s
                           JOIN transfers x ON x.id = s.transfer_id AND x.user_id = s.user_id
                           WHERE s.user_id = $1 AND s.transaction_id = t.id
                             AND s.source = 'user' AND x.said_account_id IS NULL)
         ORDER BY t.id",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;
    let mut txs = Vec::with_capacity(rows.len());
    for row in rows {
        if takes_part(stated(&row)?, linked(&row)?) {
            txs.push(tx(row));
        }
    }

    let currencies: HashSet<&str> = accounts.iter().map(|a| a.currency.as_str()).collect();
    let mut rates = Rates::default();
    if currencies.len() > 1 {
        let currencies: Vec<&str> = currencies.into_iter().collect();
        let rows: Vec<(NaiveDate, String, i64)> = sqlx::query_as(
            "SELECT day, currency, per_euro_billionths FROM reference_rates
             WHERE currency = ANY($1)",
        )
        .bind(currencies)
        .fetch_all(&mut *db)
        .await?;
        for (day, currency, billionths) in rows {
            if let Some(rate) = Rate::from_billionths(billionths) {
                rates.add(day, &currency, rate);
            }
        }
    }

    let said: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT t.id, x.said_account_id
         FROM transfers x
         JOIN transactions t ON t.user_id = x.user_id
             AND t.id IN (x.debit_tx_id, x.credit_tx_id) AND t.account_id <> x.said_account_id
         WHERE x.user_id = $1 AND x.said_account_id IS NOT NULL",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;
    let waits: Vec<(Uuid, NaiveDate)> =
        sqlx::query_as("SELECT debit_tx_id, until_on FROM transfer_waits WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(&mut *db)
            .await?;
    let declined_ibans: Vec<String> =
        sqlx::query_scalar("SELECT iban FROM declined_ibans WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(&mut *db)
            .await?;

    Ok(Pool {
        accounts,
        txs,
        own_names: vec![name],
        rejections: rejections(db, user_id).await?,
        rules: rules::load(db, user_id).await?,
        said: said.into_iter().collect(),
        waits: waits.into_iter().collect(),
        declined_ibans,
        rates,
        today,
    })
}

fn stated(row: &TxRow) -> Result<Option<(Flow, AnnotationSource)>, ApiError> {
    let (Some(flow), Some(source)) = (&row.flow, &row.flow_source) else {
        return Ok(None);
    };
    let source = match source.as_str() {
        "user" => AnnotationSource::User,
        "rule" => AnnotationSource::Rule,
        "suggestion" => AnnotationSource::Suggestion,
        other => return Err(unexpected("source", other)),
    };
    let flow = Flow::parse(flow).ok_or_else(|| unexpected("flow", flow))?;
    Ok(Some((flow, source)))
}

fn linked(row: &TxRow) -> Result<Option<PlanItemType>, ApiError> {
    row.linked
        .as_deref()
        .map(|kind| PlanItemType::parse(kind).ok_or_else(|| unexpected("plan item type", kind)))
        .transpose()
}

fn tx(row: TxRow) -> Tx {
    let exchange: Value = row
        .exchange
        .as_deref()
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default();
    let mut references = Vec::new();
    // The bank's own id of a movement says nothing at another bank.
    if let (Some(connection), Some(reference)) = (row.connection_id, &row.entry_reference) {
        references.extend(reference_of(reference).map(|r| format!("{connection}/{r}")));
    }
    references.extend(row.reference_number.as_deref().and_then(reference_of));
    references.extend(
        exchange["contract_identification"]
            .as_str()
            .and_then(reference_of),
    );
    Tx {
        id: row.id,
        account: row.account_id,
        booked_on: row.booked_on,
        value_on: row.value_on,
        amount_minor: row.amount_minor,
        description: row.description,
        counterparty_name: row.counterparty_name,
        counterparty_iban: row.counterparty_iban,
        conversion: conversion(&exchange),
        references,
        seen_at: row.created_at,
    }
}

/// A reference that can tell one movement from another: banks also fill the
/// field with `NOTPROVIDED`, or a short counter.
fn reference_of(text: &str) -> Option<String> {
    let text = text.trim();
    (text.len() >= 6 && text.bytes().any(|b| b.is_ascii_digit())).then(|| text.to_owned())
}

/// Enable Banking's `exchange_rate`: one `unit_currency` is `exchange_rate` of
/// the other currency.
fn conversion(exchange: &Value) -> Conversion {
    let text = |value: &Value| match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    };
    let rate = || {
        let unit = exchange["unit_currency"].as_str()?;
        let rate = Rate::parse(&text(&exchange["exchange_rate"])?)?;
        Some((unit.to_owned(), rate))
    };
    let instructed = || {
        let asked = &exchange["instructed_amount"];
        let currency = asked["currency"].as_str()?;
        let minor = minor_units(&text(&asked["amount"])?, currency)?;
        Some((currency.to_owned(), minor))
    };
    Conversion {
        rate: rate(),
        instructed: instructed(),
    }
}

async fn rejections(db: &mut PgConnection, user_id: Uuid) -> Result<Vec<Rejection>, ApiError> {
    type Row = (
        Option<Uuid>,
        Option<Uuid>,
        Option<Uuid>,
        Option<Uuid>,
        Option<Uuid>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT r.debit_tx_id, d.account_id, r.credit_tx_id, c.account_id, r.counter_account_id
         FROM transfer_rejections r
         LEFT JOIN transactions d ON d.id = r.debit_tx_id AND d.user_id = r.user_id
         LEFT JOIN transactions c ON c.id = r.credit_tx_id AND c.user_id = r.user_id
         WHERE r.user_id = $1",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| match row {
            (Some(debit), Some(debit_account), Some(credit), Some(credit_account), None) => {
                Some(Rejection::Pair {
                    debit,
                    debit_account,
                    credit,
                    credit_account,
                })
            }
            (Some(tx), _, None, _, Some(account)) | (None, _, Some(tx), _, Some(account)) => {
                Some(Rejection::OneSided { tx, account })
            }
            _ => None,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_filler_is_no_reference() {
        assert_eq!(reference_of(" BALANCE-42 ").as_deref(), Some("BALANCE-42"));
        for text in ["", "NOTPROVIDED", "12345", "  1 "] {
            assert_eq!(reference_of(text), None, "{text}");
        }
    }

    #[test]
    fn an_exchange_is_read_as_enable_banking_writes_it() {
        let read = conversion(&json!({
            "unit_currency": "USD",
            "exchange_rate": "0.945",
            "instructed_amount": { "currency": "USD", "amount": "20.00" },
        }));
        assert_eq!(
            read.rate,
            Some(("USD".into(), Rate::parse("0.945").unwrap()))
        );
        assert_eq!(read.instructed, Some(("USD".into(), 2_000)));
        let number = conversion(&json!({ "unit_currency": "EUR", "exchange_rate": 6.2 }));
        assert_eq!(
            number.rate,
            Some(("EUR".into(), Rate::parse("6.2").unwrap()))
        );
        assert_eq!(conversion(&Value::Null), Conversion::default());
        assert_eq!(
            conversion(&json!({ "unit_currency": "EUR", "exchange_rate": "n/a" })),
            Conversion::default()
        );
    }
}

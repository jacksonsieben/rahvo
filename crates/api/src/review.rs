//! The review queue (docs/spec/03-transfers.md): what Rahvo couldn't settle
//! about the user's transfers. The questions are worked out by
//! `rahvo_domain::transfer` each time they are asked for; only the answers are
//! kept.
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/review` | the questions, the newest money first |
//! | `POST /api/review/answers` | answers one, and keeps the rule that comes with it |
//! | `POST /api/review/undo` | takes back what an answer wrote |

use std::collections::{HashMap, HashSet};

use api_types::{month::NewAccount, review as api};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use chrono::{Days, Utc};
use rahvo_domain::{
    record,
    transfer::{
        Choice, DAYS_AFTER, Pool, Question, Signals, Tx,
        rule::{Payee, Rule},
    },
};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    json::JsonBody,
    record::open_account,
    rules,
    transfers::{self, load, lock, recompute},
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/review", get(questions))
        .route("/api/review/answers", post(answer))
        .route("/api/review/undo", post(undo))
}

/* ------------------------------------------------------------ questions */

async fn questions(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<api::ReviewQuestion>>, ApiError> {
    let mut db = state.pool.begin().await?;
    let pool = load(&mut db, user.id, Utc::now().date_naive()).await?;
    let asked = pool.matched().questions;
    let shown = Shown::new(&pool);
    asked
        .into_iter()
        .map(|question| shown.question(question))
        .collect::<Option<_>>()
        .map(Json)
        .ok_or_else(ApiError::internal)
}

/// What the questions name by id.
struct Shown<'a> {
    txs: HashMap<Uuid, &'a Tx>,
    currencies: HashMap<Uuid, &'a str>,
    rules: &'a [Rule],
}

impl<'a> Shown<'a> {
    fn new(pool: &'a Pool) -> Self {
        Self {
            txs: pool.txs.iter().map(|tx| (tx.id, tx)).collect(),
            currencies: pool
                .accounts
                .iter()
                .map(|account| (account.id, account.currency.as_str()))
                .collect(),
            rules: &pool.rules,
        }
    }

    fn transaction(&self, id: Uuid) -> Option<api::ReviewTransaction> {
        let tx = self.txs.get(&id)?;
        Some(api::ReviewTransaction {
            id,
            account_id: tx.account,
            booked_on: tx.booked_on,
            amount_minor: tx.amount_minor,
            currency: (*self.currencies.get(&tx.account)?).to_owned(),
            description: tx.description.clone(),
            counterparty_name: tx.counterparty_name.clone(),
            counterparty_iban: tx.counterparty_iban.clone(),
        })
    }

    fn transactions(&self, ids: Vec<Uuid>) -> Option<Vec<api::ReviewTransaction>> {
        ids.into_iter().map(|id| self.transaction(id)).collect()
    }

    fn question(&self, question: Question) -> Option<api::ReviewQuestion> {
        Some(match question {
            Question::Pair {
                ambiguous,
                choices,
                none,
            } => api::ReviewQuestion::Pair {
                ambiguous,
                choices: choices
                    .into_iter()
                    .map(|choice| self.choice(choice))
                    .collect::<Option<_>>()?,
                none: none.into_iter().map(pair).collect(),
            },
            Question::NotArrived {
                debit,
                account,
                credits,
            } => api::ReviewQuestion::NotArrived {
                debit: self.transaction(debit)?,
                account_id: account,
                credits: self.transactions(credits)?,
            },
            Question::OwnAccount { iban, debits } => api::ReviewQuestion::OwnAccount {
                iban,
                debits: self.transactions(debits)?,
            },
        })
    }

    fn choice(&self, choice: Choice) -> Option<api::PairChoice> {
        let &(debit, credit) = choice.pairs.first()?;
        Some(api::PairChoice {
            debit: self.transaction(debit)?,
            credit: self.transaction(credit)?,
            confidence_pct: choice.confidence_pct,
            days_apart: u32::try_from(choice.apart).ok()?,
            signals: signals(choice.signals),
            rule: self.rule(debit, credit),
            pairs: choice.pairs.into_iter().map(pair).collect(),
        })
    }

    /// The rule that would have settled this pair.
    fn rule(&self, debit: Uuid, credit: Uuid) -> Option<api::NewRule> {
        let (from, to) = (self.txs.get(&debit)?, self.txs.get(&credit)?);
        let payee = Payee::of(from)?;
        let known = |rule: &Rule| rule.account == from.account && rule.payee.is_same(&payee);
        if self.rules.iter().any(known) {
            return None;
        }
        let (counterparty_iban, description) = match payee {
            Payee::Iban(iban) => (Some(iban), None),
            Payee::Description(text) => (None, Some(text)),
        };
        Some(api::NewRule {
            account_id: from.account,
            counterparty_iban,
            description,
            to_account_id: Some(to.account),
        })
    }
}

fn pair((debit, credit): (Uuid, Uuid)) -> api::TransferPair {
    api::TransferPair {
        debit_transaction_id: debit,
        credit_transaction_id: credit,
    }
}

fn signals(signals: Signals) -> Vec<api::TransferSignal> {
    use api::TransferSignal::*;
    [
        (signals.converted, Converted),
        (signals.debit_points, DebitIban),
        (signals.credit_points, CreditIban),
        (signals.points_elsewhere, OtherIban),
        (signals.reference, Reference),
        (signals.own_name, OwnName),
        (signals.wording, Wording),
    ]
    .into_iter()
    .filter_map(|(there, signal)| there.then_some(signal))
    .collect()
}

/* -------------------------------------------------------------- answers */

async fn answer(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(body): JsonBody<api::ReviewAnswer>,
) -> Result<Json<api::Answered>, ApiError> {
    let mut db = state.pool.begin().await?;
    let answered = answer_in(&mut db, user.id, body).await?;
    db.commit().await?;
    Ok(Json(answered))
}

/// Keeps an answer: `POST /api/review/answers` and its preview.
pub(crate) async fn answer_in(
    db: &mut PgConnection,
    user_id: Uuid,
    answer: api::ReviewAnswer,
) -> Result<api::Answered, ApiError> {
    lock(db, user_id).await?;
    let mut answered = api::Answered::default();
    match answer {
        api::ReviewAnswer::Pair { pairs, rule } => {
            open_pairs(db, user_id, &pairs).await?;
            let mut used = HashSet::new();
            if !pairs.iter().all(|pair| {
                used.insert(pair.debit_transaction_id) && used.insert(pair.credit_transaction_id)
            }) {
                return Err(ApiError::bad_request(
                    "A transaction is in one transfer at most",
                ));
            }
            answered.transfer_ids = insert_pairs(
                db,
                user_id,
                &pairs,
                "INSERT INTO transfers (user_id, debit_tx_id, credit_tx_id, source)
                 SELECT $1, p.debit, p.credit, 'user'
                 FROM unnest($2::uuid[], $3::uuid[]) AS p(debit, credit)
                 RETURNING id",
            )
            .await?;
            answered.rule_id = keep_rule(db, user_id, rule).await?;
        }
        api::ReviewAnswer::NotPair { pairs, rule } => {
            open_pairs(db, user_id, &pairs).await?;
            answered.rejection_ids = insert_pairs(
                db,
                user_id,
                &pairs,
                "INSERT INTO transfer_rejections (user_id, debit_tx_id, credit_tx_id)
                 SELECT $1, p.debit, p.credit
                 FROM unnest($2::uuid[], $3::uuid[]) AS p(debit, credit)
                 ON CONFLICT DO NOTHING
                 RETURNING id",
            )
            .await?;
            answered.rule_id = keep_rule(db, user_id, rule).await?;
        }
        api::ReviewAnswer::Elsewhere {
            transaction_id,
            account_id,
        } => {
            must_be_missing(db, user_id, transaction_id).await?;
            let rejection: Option<Uuid> = sqlx::query_scalar(
                "INSERT INTO transfer_rejections (user_id, debit_tx_id, counter_account_id)
                 SELECT user_id, $2, id FROM accounts WHERE user_id = $1 AND id = $3
                 ON CONFLICT DO NOTHING
                 RETURNING id",
            )
            .bind(user_id)
            .bind(transaction_id)
            .bind(account_id)
            .fetch_optional(&mut *db)
            .await?;
            answered.rejection_ids.extend(rejection);
        }
        api::ReviewAnswer::Wait { transaction_id } => {
            must_be_missing(db, user_id, transaction_id).await?;
            // As long again as money may take.
            let until = Utc::now().date_naive() + Days::new(DAYS_AFTER.unsigned_abs());
            sqlx::query(
                "INSERT INTO transfer_waits (debit_tx_id, user_id, until_on) VALUES ($1, $2, $3)
                 ON CONFLICT (debit_tx_id) DO UPDATE SET until_on = excluded.until_on",
            )
            .bind(transaction_id)
            .bind(user_id)
            .bind(until)
            .execute(&mut *db)
            .await?;
            answered.waiting_transaction_id = Some(transaction_id);
        }
        api::ReviewAnswer::OwnAccount { account } => {
            answered.account_id = Some(declare(db, user_id, &account).await?);
        }
        api::ReviewAnswer::NotOwnAccount { iban } => {
            let iban = record::iban(Some(&iban))?.ok_or(record::Invalid::IbanInvalid)?;
            let declined: Option<Uuid> = sqlx::query_scalar(
                "INSERT INTO declined_ibans (user_id, iban) VALUES ($1, $2)
                 ON CONFLICT DO NOTHING
                 RETURNING id",
            )
            .bind(user_id)
            .bind(iban)
            .fetch_optional(&mut *db)
            .await?;
            answered.rejection_ids.extend(declined);
        }
    }
    recompute(db, user_id).await?;
    Ok(answered)
}

/// Every pair is a debit and a credit, on two accounts, that may still be
/// matched: another device may have answered first.
async fn open_pairs(
    db: &mut PgConnection,
    user_id: Uuid,
    pairs: &[api::TransferPair],
) -> Result<(), ApiError> {
    if pairs.is_empty() {
        return Err(ApiError::bad_request("There is no pair in the answer"));
    }
    let pool = load(db, user_id, Utc::now().date_naive()).await?;
    let txs: HashMap<Uuid, &Tx> = pool.txs.iter().map(|tx| (tx.id, tx)).collect();
    let fits = |pair: &api::TransferPair| {
        let debit = txs.get(&pair.debit_transaction_id)?;
        let credit = txs.get(&pair.credit_transaction_id)?;
        let fits =
            debit.amount_minor < 0 && credit.amount_minor > 0 && debit.account != credit.account;
        fits.then_some(())
    };
    if pairs.iter().all(|pair| fits(pair).is_some()) {
        Ok(())
    } else {
        Err(answered_already())
    }
}

/// The user is asked whether this money arrived.
async fn must_be_missing(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<(), ApiError> {
    let missing: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM transfer_sides
                        WHERE user_id = $1 AND transaction_id = $2 AND review = 'not_arrived')",
    )
    .bind(user_id)
    .bind(id)
    .fetch_one(db)
    .await?;
    if missing {
        Ok(())
    } else {
        Err(answered_already())
    }
}

fn answered_already() -> ApiError {
    ApiError::conflict(
        "question_gone",
        "This is no question anymore: it was answered, or its transactions changed",
    )
}

/// Runs an `INSERT … RETURNING id` over the pairs.
async fn insert_pairs(
    db: &mut PgConnection,
    user_id: Uuid,
    pairs: &[api::TransferPair],
    insert: &'static str,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let debits: Vec<Uuid> = pairs.iter().map(|p| p.debit_transaction_id).collect();
    let credits: Vec<Uuid> = pairs.iter().map(|p| p.credit_transaction_id).collect();
    sqlx::query_scalar(insert)
        .bind(user_id)
        .bind(debits)
        .bind(credits)
        .fetch_all(db)
        .await
}

async fn keep_rule(
    db: &mut PgConnection,
    user_id: Uuid,
    rule: Option<api::NewRule>,
) -> Result<Option<Uuid>, ApiError> {
    match rule {
        Some(rule) => Ok(Some(rules::write(db, user_id, &rule).await?)),
        None => Ok(None),
    }
}

/// An account of the user's that no bank connection shows, known by its IBAN.
async fn declare(
    db: &mut PgConnection,
    user_id: Uuid,
    account: &NewAccount,
) -> Result<Uuid, ApiError> {
    let iban = record::iban(account.iban.as_deref())?.ok_or(record::Invalid::IbanInvalid)?;
    let known: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM accounts
                        WHERE user_id = $1
                          AND upper(regexp_replace(iban, '[^A-Za-z0-9]', '', 'g')) = $2)",
    )
    .bind(user_id)
    .bind(&iban)
    .fetch_one(&mut *db)
    .await?;
    if known {
        return Err(answered_already());
    }
    open_account(db, user_id, account, Utc::now().date_naive()).await
}

/* ----------------------------------------------------------------- undo */

async fn undo(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(answered): JsonBody<api::Answered>,
) -> Result<StatusCode, ApiError> {
    let mut db = state.pool.begin().await?;
    lock(&mut db, user.id).await?;
    sqlx::query("DELETE FROM transfers WHERE user_id = $1 AND source = 'user' AND id = ANY($2)")
        .bind(user.id)
        .bind(&answered.transfer_ids)
        .execute(&mut *db)
        .await?;
    transfers::take_back(&mut db, user.id, &answered.rejection_ids).await?;
    if let Some(rule) = answered.rule_id {
        rules::delete(&mut db, user.id, rule).await?;
    }
    if let Some(transaction) = answered.waiting_transaction_id {
        sqlx::query("DELETE FROM transfer_waits WHERE user_id = $1 AND debit_tx_id = $2")
            .bind(user.id)
            .bind(transaction)
            .execute(&mut *db)
            .await?;
    }
    if let Some(account) = answered.account_id {
        // Only as it was declared: one in use by now is no longer an answer.
        let gone = sqlx::query(
            "DELETE FROM accounts a
             WHERE a.user_id = $1 AND a.id = $2 AND a.by_hand AND a.connection_id IS NULL
               AND NOT EXISTS (SELECT 1 FROM transactions t
                               WHERE t.user_id = $1 AND t.account_id = a.id)
               AND NOT EXISTS (SELECT 1 FROM rules r
                               WHERE r.user_id = $1 AND a.id IN (r.account_id, r.to_account_id))",
        )
        .bind(user.id)
        .bind(account)
        .execute(&mut *db)
        .await?
        .rows_affected();
        if gone == 0 {
            return Err(ApiError::conflict(
                "account_in_use",
                "The account is in use, so it stays",
            ));
        }
    }
    recompute(&mut db, user.id).await?;
    db.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

//! The review queue (docs/spec/03-transfers.md): what Rahvo couldn't settle
//! about the user's transfers, and what repeats and may belong in the plan
//! (`recurring`). The questions are worked out by `rahvo_domain` each time they
//! are asked for; only the answers are kept.
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/review` | the questions, the newest money first |
//! | `POST /api/review/answers` | answers one, and keeps the rule that comes with it |
//! | `POST /api/review/undo` | takes back what an answer wrote |

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
};

use api_types::{month::NewAccount, review as api};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use chrono::{Days, NaiveDate, Utc};
use rahvo_domain::{
    record,
    transfer::{
        Choice, DAYS_AFTER, Pool, Question, Signals, Tx,
        rule::{Payee, Rule, Way},
    },
};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    instalments,
    json::JsonBody,
    record::open_account,
    recurring, rules,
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
    let today = Utc::now().date_naive();
    let mut db = state.pool.begin().await?;
    let pool = load(&mut db, user.id, today).await?;
    let shown = Shown::new(&pool);
    let mut asked = instalments::questions(&mut db, user.id, today, &shown).await?;
    for question in pool.matched().questions {
        asked.push(shown.question(question).ok_or_else(ApiError::internal)?);
    }
    let about: HashSet<Uuid> = asked.iter().flat_map(|(_, one)| asked_about(one)).collect();
    asked.extend(recurring::questions(&mut db, user.id, today, &about).await?);
    asked.sort_by_key(|(on, _)| Reverse(*on));
    Ok(Json(
        asked.into_iter().map(|(_, question)| question).collect(),
    ))
}

/// The transactions a question is about.
fn asked_about(question: &api::ReviewQuestion) -> Vec<Uuid> {
    use api::ReviewQuestion::*;
    match question {
        Pair { none, .. } => none
            .iter()
            .flat_map(|pair| [pair.debit_transaction_id, pair.credit_transaction_id])
            .collect(),
        NotArrived { debit, .. } => vec![debit.id],
        OwnAccount { debits, .. } | CardPayment { debits, .. } => {
            debits.iter().map(|debit| debit.id).collect()
        }
        Instalments { instalments, .. } => instalments
            .iter()
            .filter_map(|one| one.transaction_id)
            .collect(),
        PlanItem { payments, .. } => payments.iter().map(|one| one.id).collect(),
    }
}

/// What the questions name by id.
pub(crate) struct Shown<'a> {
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

    pub fn transaction(&self, id: Uuid) -> Option<api::ReviewTransaction> {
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

    /// A question, and the day of the money it is about.
    fn question(&self, question: Question) -> Option<(NaiveDate, api::ReviewQuestion)> {
        let about = match &question {
            Question::Pair { choices, .. } => choices.first()?.pairs.first()?.0,
            Question::NotArrived { debit, .. } => *debit,
            Question::OwnAccount { debits, .. } | Question::CardPayment { debits, .. } => {
                *debits.first()?
            }
        };
        let on = self.txs.get(&about)?.booked_on;
        let asked = match question {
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
            Question::CardPayment { debits, cards } => api::ReviewQuestion::CardPayment {
                rule: self.rule_to(*debits.first()?, *cards.first()?),
                debits: self.transactions(debits)?,
                account_ids: cards,
            },
        };
        Some((on, asked))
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
        self.rule_to(debit, self.txs.get(&credit)?.account)
    }

    /// The rule that says money like this goes to an account.
    fn rule_to(&self, debit: Uuid, to: Uuid) -> Option<api::NewRule> {
        let from = self.txs.get(&debit)?;
        let payee = Payee::of(from)?;
        rules::offered(self.rules, from.account, Way::Out, payee, Some(to))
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
        (signals.pays_card, PaysCard),
        (signals.statement.is_some(), StatementTotal),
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
        api::ReviewAnswer::CardPayment {
            transaction_ids,
            account_id,
            rule,
        } => {
            open_card_payments(db, user_id, &transaction_ids, Some(account_id)).await?;
            answered.transfer_ids = sqlx::query_scalar(
                "INSERT INTO transfers (user_id, debit_tx_id, counter_account_id, source)
                 SELECT $1, paid, $3, 'user' FROM unnest($2::uuid[]) AS paid
                 RETURNING id",
            )
            .bind(user_id)
            .bind(&transaction_ids)
            .bind(account_id)
            .fetch_all(&mut *db)
            .await?;
            answered.rule_id = keep_rule(db, user_id, rule).await?;
        }
        api::ReviewAnswer::NotCardPayment {
            transaction_ids,
            rule,
        } => {
            open_card_payments(db, user_id, &transaction_ids, None).await?;
            answered.rejection_ids = sqlx::query_scalar(
                "INSERT INTO transfer_rejections (user_id, debit_tx_id, counter_account_id)
                 SELECT $1, paid, a.id FROM unnest($2::uuid[]) AS paid, accounts a
                 WHERE a.user_id = $1 AND a.kind = 'credit_card'
                 ON CONFLICT DO NOTHING
                 RETURNING id",
            )
            .bind(user_id)
            .bind(&transaction_ids)
            .fetch_all(&mut *db)
            .await?;
            answered.rule_id = keep_rule(db, user_id, rule).await?;
        }
        api::ReviewAnswer::Instalments { transaction_id } => {
            let today = Utc::now().date_naive();
            let plan = instalments::accept(db, user_id, transaction_id, today).await?;
            answered.instalment_plan_id = Some(plan);
        }
        api::ReviewAnswer::NotInstalments { transaction_id } => {
            let today = Utc::now().date_naive();
            instalments::decline(db, user_id, transaction_id, today).await?;
            answered.declined_instalment_id = Some(transaction_id);
        }
        api::ReviewAnswer::PlanItem {
            transaction_id,
            item,
        } => {
            let today = Utc::now().date_naive();
            recurring::accept(db, user_id, transaction_id, item, today, &mut answered).await?;
        }
        api::ReviewAnswer::NotPlanItem { transaction_id } => {
            let today = Utc::now().date_naive();
            let declined = recurring::decline(db, user_id, transaction_id, today).await?;
            answered.declined_recurring_id = Some(declined);
        }
        api::ReviewAnswer::Transfer {
            transaction_id,
            account_id,
            rule,
            not_pairs,
        } => {
            if !not_pairs.is_empty() {
                let about = |pair: &api::TransferPair| {
                    transaction_id == pair.debit_transaction_id
                        || transaction_id == pair.credit_transaction_id
                };
                if !not_pairs.iter().all(about) {
                    return Err(ApiError::bad_request(
                        "Every pair said not to be has the transaction on one side",
                    ));
                }
                open_pairs(db, user_id, &not_pairs).await?;
            }
            let said = transfers::say(db, user_id, transaction_id, account_id).await?;
            answered.transfer_ids.push(said);
            answered.rejection_ids =
                reject_others(db, user_id, transaction_id, account_id, &not_pairs).await?;
            answered.rule_id = keep_rule(db, user_id, rule).await?;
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
    let mut pool = load(db, user_id, Utc::now().date_naive()).await?;
    // Said to be between two accounts, or found on the other side of one.
    let said: HashSet<Uuid> = sqlx::query_scalar(
        "SELECT transaction_id FROM transfer_sides WHERE user_id = $1 AND source = 'user'",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?
    .into_iter()
    .collect();
    pool.txs.retain(|tx| !said.contains(&tx.id));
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

/// The user is asked whether each of these paid a card, and `card` is one it may
/// be.
async fn open_card_payments(
    db: &mut PgConnection,
    user_id: Uuid,
    ids: &[Uuid],
    card: Option<Uuid>,
) -> Result<(), ApiError> {
    if ids.is_empty() {
        return Err(ApiError::bad_request("There is no payment in the answer"));
    }
    let pool = load(db, user_id, Utc::now().date_naive()).await?;
    let mut open = HashSet::new();
    for question in pool.matched().questions {
        if let Question::CardPayment { debits, cards } = question
            && card.is_none_or(|card| cards.contains(&card))
        {
            open.extend(debits);
        }
    }
    let mut seen = HashSet::new();
    if ids.iter().all(|id| open.contains(id) && seen.insert(id)) {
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

pub(crate) fn answered_already() -> ApiError {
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

/// "Not these": the pairs of a transaction said to be money to or from
/// `account`, except one whose other side is there, where it may still be.
async fn reject_others(
    db: &mut PgConnection,
    user_id: Uuid,
    transaction: Uuid,
    account: Uuid,
    pairs: &[api::TransferPair],
) -> Result<Vec<Uuid>, sqlx::Error> {
    if pairs.is_empty() {
        return Ok(Vec::new());
    }
    let debits: Vec<Uuid> = pairs.iter().map(|p| p.debit_transaction_id).collect();
    let credits: Vec<Uuid> = pairs.iter().map(|p| p.credit_transaction_id).collect();
    sqlx::query_scalar(
        "INSERT INTO transfer_rejections (user_id, debit_tx_id, credit_tx_id)
         SELECT $1, p.debit, p.credit
         FROM unnest($2::uuid[], $3::uuid[]) AS p(debit, credit)
         JOIN transactions other
           ON other.user_id = $1
          AND other.id = CASE WHEN p.debit = $4 THEN p.credit ELSE p.debit END
         WHERE other.account_id <> $5
         ON CONFLICT DO NOTHING
         RETURNING id",
    )
    .bind(user_id)
    .bind(debits)
    .bind(credits)
    .bind(transaction)
    .bind(account)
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
    instalments::forget_answer(
        &mut db,
        user.id,
        answered.instalment_plan_id,
        answered.declined_instalment_id,
    )
    .await?;
    recurring::forget_answer(&mut db, user.id, &answered).await?;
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

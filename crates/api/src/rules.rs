//! The rules about money out of an account, or into it
//! (docs/spec/03-transfers.md, "From answers to rules"). What they do is in
//! `rahvo_domain::transfer`.
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/rules` | the user's rules, in the order they apply |
//! | `POST /api/rules` | adds one, after the others |
//! | `PUT /api/rules/{id}` | changes one, in its place |
//! | `DELETE /api/rules/{id}` | removes one, with what it matched |
//! | `GET /api/transactions/{id}/rule` | what a rule would know the next one like it by; null when nothing does, or one knows it already |
//!
//! Every change works all the transfers out again.

use api_types::{category::MoneySide, review as api};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, put},
};
use rahvo_domain::transfer::rule::{Action, Payee, Rule, Way};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    json::{JsonBody, PathParam},
    month::load::unexpected,
    record::no_transaction,
    transfers,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/rules", get(list).post(add))
        .route("/api/rules/{id}", put(change).delete(remove))
        .route("/api/transactions/{id}/rule", get(offer))
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    account_id: Uuid,
    way: String,
    counterparty_iban: Option<String>,
    description: Option<String>,
    to_account_id: Option<Uuid>,
    transfers: i64,
}

impl Row {
    fn way(&self) -> Result<Way, ApiError> {
        Way::parse(&self.way).ok_or_else(|| unexpected("way", &self.way))
    }

    fn into_api(self) -> Result<api::Rule, ApiError> {
        Ok(api::Rule {
            id: self.id,
            account_id: self.account_id,
            way: api_way(self.way()?),
            counterparty_iban: self.counterparty_iban,
            description: self.description,
            to_account_id: self.to_account_id,
            transfers: u32::try_from(self.transfers).unwrap_or(u32::MAX),
        })
    }
}

fn api_way(way: Way) -> MoneySide {
    match way {
        Way::Out => MoneySide::Out,
        Way::In => MoneySide::In,
    }
}

fn domain_way(way: MoneySide) -> Way {
    match way {
        MoneySide::Out => Way::Out,
        MoneySide::In => Way::In,
    }
}

async fn rows(db: &mut PgConnection, user_id: Uuid) -> Result<Vec<Row>, sqlx::Error> {
    sqlx::query_as(
        "SELECT r.id, r.account_id, r.way, r.counterparty_iban, r.description, r.to_account_id,
                (SELECT count(*) FROM transfers t
                 WHERE t.user_id = r.user_id AND t.rule_id = r.id) AS transfers
         FROM rules r WHERE r.user_id = $1
         ORDER BY r.position, r.created_at, r.id",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
}

/// The user's rules, in the order they apply.
pub(crate) async fn load(db: &mut PgConnection, user_id: Uuid) -> Result<Vec<Rule>, ApiError> {
    rows(db, user_id)
        .await?
        .into_iter()
        .map(|row| {
            let payee = Payee::new(row.counterparty_iban.as_deref(), row.description.as_deref())
                .map_err(|_| unexpected("rule", &row.id.to_string()))?;
            Ok(Rule {
                id: row.id,
                account: row.account_id,
                way: row.way()?,
                payee,
                action: action(row.to_account_id),
            })
        })
        .collect()
}

fn action(to: Option<Uuid>) -> Action {
    to.map_or(Action::NeverTransfer, Action::TransferWith)
}

async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<api::Rule>>, ApiError> {
    let mut db = state.pool.acquire().await?;
    Ok(Json(
        rows(&mut db, user.id)
            .await?
            .into_iter()
            .map(Row::into_api)
            .collect::<Result<_, _>>()?,
    ))
}

/// Checks a rule: whose accounts it names, and that no other but `but` is about
/// the same money.
async fn check(
    db: &mut PgConnection,
    user_id: Uuid,
    new: &api::NewRule,
    but: Option<Uuid>,
) -> Result<Payee, ApiError> {
    let payee = Payee::new(new.counterparty_iban.as_deref(), new.description.as_deref())?;
    if new.to_account_id == Some(new.account_id) {
        return Err(ApiError::bad_request(
            "A transfer goes from one account to another",
        ));
    }
    let mut named = vec![new.account_id];
    named.extend(new.to_account_id);
    let own: i64 =
        sqlx::query_scalar("SELECT count(*) FROM accounts WHERE user_id = $1 AND id = ANY($2)")
            .bind(user_id)
            .bind(&named)
            .fetch_one(&mut *db)
            .await?;
    if usize::try_from(own) != Ok(named.len()) {
        return Err(ApiError::not_found("No such account"));
    }
    let way = domain_way(new.way);
    let rules = load(db, user_id).await?;
    let known = known(&rules, new.account_id, way, &payee);
    if known.is_some_and(|rule| Some(rule.id) != but) {
        return Err(ApiError::conflict(
            "rule_exists",
            "There is a rule about the same money already",
        ));
    }
    Ok(payee)
}

/// The rule about this very money, if there is one.
pub(crate) fn known<'a>(
    rules: &'a [Rule],
    account: Uuid,
    way: Way,
    payee: &Payee,
) -> Option<&'a Rule> {
    rules
        .iter()
        .find(|rule| rule.account == account && rule.way == way && rule.payee.is_same(payee))
}

/// A rule for the next money like this one, unless there is one or nothing tells
/// it apart.
pub(crate) fn offered(
    rules: &[Rule],
    account: Uuid,
    way: Way,
    payee: Payee,
    to: Option<Uuid>,
) -> Option<api::NewRule> {
    if known(rules, account, way, &payee).is_some() {
        return None;
    }
    let (counterparty_iban, description) = match payee {
        Payee::Iban(iban) => (Some(iban), None),
        Payee::Description(text) => (None, Some(text)),
    };
    Some(api::NewRule {
        account_id: account,
        way: api_way(way),
        counterparty_iban,
        description,
        to_account_id: to,
    })
}

/// The account on the other side is still to be said.
async fn offer(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<Json<Option<api::NewRule>>, ApiError> {
    let mut db = state.pool.acquire().await?;
    let (account, amount_minor, iban, description): (Uuid, i64, Option<String>, String) =
        sqlx::query_as(
            "SELECT account_id, amount_minor, counterparty_iban, description FROM transactions
             WHERE id = $1 AND user_id = $2 AND voided_at IS NULL",
        )
        .bind(id)
        .bind(user.id)
        .fetch_optional(&mut *db)
        .await?
        .ok_or_else(no_transaction)?;
    let rules = load(&mut db, user.id).await?;
    Ok(Json(
        Way::of(amount_minor)
            .zip(Payee::known_by(iban.as_deref(), &description))
            .and_then(|(way, payee)| offered(&rules, account, way, payee, None)),
    ))
}

/// The columns of a payee: the IBAN and the description.
fn columns(payee: &Payee) -> (Option<&str>, Option<&str>) {
    match payee {
        Payee::Iban(iban) => (Some(iban), None),
        Payee::Description(text) => (None, Some(text)),
    }
}

fn stored(to: Option<Uuid>) -> &'static str {
    match action(to) {
        Action::TransferWith(_) => "transfer",
        Action::NeverTransfer => "expense",
    }
}

/// Adds a rule after the others. The transfers are still to be worked out; the
/// user's must be locked ([`transfers::lock`]).
pub(crate) async fn write(
    db: &mut PgConnection,
    user_id: Uuid,
    new: &api::NewRule,
) -> Result<Uuid, ApiError> {
    let payee = check(db, user_id, new, None).await?;
    let (iban, description) = columns(&payee);
    Ok(sqlx::query_scalar(
        "INSERT INTO rules (user_id, position, account_id, counterparty_iban, description, action,
                            to_account_id, way)
         SELECT $1, COALESCE(max(position), 0) + 1, $2, $3, $4, $5, $6, $7
         FROM rules WHERE user_id = $1
         RETURNING id",
    )
    .bind(user_id)
    .bind(new.account_id)
    .bind(iban)
    .bind(description)
    .bind(stored(new.to_account_id))
    .bind(new.to_account_id)
    .bind(domain_way(new.way).as_str())
    .fetch_one(db)
    .await?)
}

async fn add(
    State(state): State<AppState>,
    user: CurrentUser,
    JsonBody(body): JsonBody<api::NewRule>,
) -> Result<(StatusCode, Json<api::Rule>), ApiError> {
    let mut db = state.pool.begin().await?;
    transfers::lock(&mut db, user.id).await?;
    let id = write(&mut db, user.id, &body).await?;
    transfers::recompute(&mut db, user.id).await?;
    let rule = one(&mut db, user.id, id).await?;
    db.commit().await?;
    Ok((StatusCode::CREATED, Json(rule)))
}

async fn one(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<api::Rule, ApiError> {
    rows(db, user_id)
        .await?
        .into_iter()
        .find(|row| row.id == id)
        .ok_or_else(no_rule)?
        .into_api()
}

async fn change(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::NewRule>,
) -> Result<Json<api::Rule>, ApiError> {
    let mut db = state.pool.begin().await?;
    transfers::lock(&mut db, user.id).await?;
    let payee = check(&mut db, user.id, &body, Some(id)).await?;
    let (iban, description) = columns(&payee);
    let changed = sqlx::query(
        "UPDATE rules SET account_id = $3, counterparty_iban = $4, description = $5, action = $6,
                          to_account_id = $7, way = $8
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user.id)
    .bind(id)
    .bind(body.account_id)
    .bind(iban)
    .bind(description)
    .bind(stored(body.to_account_id))
    .bind(body.to_account_id)
    .bind(domain_way(body.way).as_str())
    .execute(&mut *db)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(no_rule());
    }
    transfers::recompute(&mut db, user.id).await?;
    let rule = one(&mut db, user.id, id).await?;
    db.commit().await?;
    Ok(Json(rule))
}

async fn remove(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut db = state.pool.begin().await?;
    transfers::lock(&mut db, user.id).await?;
    if !delete(&mut db, user.id, id).await? {
        return Err(no_rule());
    }
    transfers::recompute(&mut db, user.id).await?;
    db.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Removes a rule. Says whether there was one.
pub(crate) async fn delete(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<bool, sqlx::Error> {
    let gone = sqlx::query("DELETE FROM rules WHERE user_id = $1 AND id = $2")
        .bind(user_id)
        .bind(id)
        .execute(db)
        .await?;
    Ok(gone.rows_affected() > 0)
}

/// The rules about an account that another takes the place of. One between the
/// two has nothing left to say, and goes with the account.
pub(crate) async fn move_account(
    db: &mut PgConnection,
    user_id: Uuid,
    from: Uuid,
    to: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE rules SET account_id = CASE account_id WHEN $2 THEN $3 ELSE account_id END,
                          to_account_id = CASE to_account_id WHEN $2 THEN $3 ELSE to_account_id END
         WHERE user_id = $1 AND $2 IN (account_id, to_account_id)
           AND $3 NOT IN (account_id, COALESCE(to_account_id, account_id))",
    )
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

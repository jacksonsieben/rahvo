//! Categories (docs/spec/05-categories.md). The rules are in
//! `rahvo_domain::category`; this keeps the user's own ones and which category
//! each transaction was given.
//!
//! | Route | What |
//! |---|---|
//! | `GET /api/categories` | the built-in ones and the user's own |
//! | `POST /api/categories` | adds one |
//! | `PATCH /api/categories/{id}` | renames, moves or redraws one |
//! | `DELETE /api/categories/{id}` | deletes one nothing points at |
//! | `POST /api/categories/{id}/archive` | takes it, and its children, out of the pickers |
//! | `POST /api/categories/{id}/unarchive` | brings it back, also from a merge |
//! | `POST /api/categories/{id}/merge` | makes it count as another one |
//! | `POST /api/categories/{key}/hide` | takes a built-in one out of the pickers |
//! | `POST /api/categories/{key}/unhide` | brings it back |
//! | `PUT /api/transactions/{id}/category` | gives a transaction a category, or none |
//!
//! `?language=` is the one the user reads Rahvo in: the built-in names are in it,
//! and a name of the user's can't be one of them.

use std::collections::{HashMap, HashSet};

use api_types::category as api;
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, patch, post, put},
};
use chrono::{DateTime, NaiveDate, Utc};
use rahvo_domain::{
    category::{
        BuiltIn, Categories, CategoryId, CategoryKind, ChildrenGo, Language, Mark, Merged, Own,
        Refused,
    },
    flow::Flow,
    record,
};
use serde::Deserialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    json::{JsonBody, PathParam, QueryParams},
    month::load::{self as ledger, unexpected},
    record as transactions, transfers,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/categories", get(list).post(add))
        .route("/api/categories/{id}", patch(change).delete(remove))
        .route("/api/categories/{id}/archive", post(archive))
        .route("/api/categories/{id}/unarchive", post(unarchive))
        .route("/api/categories/{id}/merge", post(merge))
        .route("/api/categories/{id}/hide", post(hide))
        .route("/api/categories/{id}/unhide", post(unhide))
        .route("/api/transactions/{id}/category", put(set_category))
}

/// A field of a category that the domain refused, or a change to one.
impl From<Refused> for ApiError {
    fn from(refused: Refused) -> Self {
        let status = match refused {
            Refused::NotFound => StatusCode::NOT_FOUND,
            Refused::NameTaken | Refused::BuiltIn | Refused::HasChildren => StatusCode::CONFLICT,
            Refused::ParentInvalid | Refused::MergeInvalid | Refused::WrongKind => {
                StatusCode::BAD_REQUEST
            }
        };
        Self::new(status, refused.code(), refused.message())
    }
}

#[derive(Deserialize)]
struct Asked {
    #[serde(default)]
    language: String,
    today: Option<NaiveDate>,
}

impl Asked {
    fn language(&self) -> Language {
        Language::of(&self.language)
    }
}

/* ---------------------------------------------------------------- reading */

/// A category as two columns keep it: the uuid of the user's, or a built-in key.
pub(crate) fn maybe_id(
    id: Option<Uuid>,
    key: Option<&str>,
) -> Result<Option<CategoryId>, ApiError> {
    match (id, key) {
        (Some(id), _) => Ok(Some(CategoryId::Own(id))),
        (None, Some(key)) => BuiltIn::find(key)
            .map(|category| Some(CategoryId::BuiltIn(category.key)))
            .ok_or_else(|| unexpected("category", key)),
        (None, None) => Ok(None),
    }
}

pub(crate) fn id_of(id: Option<Uuid>, key: Option<&str>) -> Result<CategoryId, ApiError> {
    maybe_id(id, key)?.ok_or_else(|| unexpected("category", "none"))
}

/// The category the user names, which has to exist; after merges.
pub(crate) fn known(categories: &Categories, value: &str) -> Result<CategoryId, ApiError> {
    let id = CategoryId::parse(value)
        .filter(|id| categories.kind(*id).is_some())
        .ok_or(Refused::NotFound)?;
    Ok(categories.resolve(id))
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    name: String,
    kind: String,
    parent_id: Option<Uuid>,
    parent_key: Option<String>,
    mark: String,
    archived_at: Option<DateTime<Utc>>,
    merged_into_id: Option<Uuid>,
    merged_into_key: Option<String>,
    merged_children_under: bool,
}

async fn rows(db: &mut PgConnection, user_id: Uuid) -> Result<Vec<Row>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, name, kind, parent_id, parent_key, mark, archived_at,
                merged_into_id, merged_into_key, merged_children_under
         FROM categories WHERE user_id = $1
         ORDER BY lower(name), created_at, id",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
}

impl TryFrom<Row> for Own {
    type Error = ApiError;

    fn try_from(row: Row) -> Result<Self, ApiError> {
        let merged = maybe_id(row.merged_into_id, row.merged_into_key.as_deref())?;
        Ok(Self {
            id: row.id,
            kind: CategoryKind::parse(&row.kind)
                .ok_or_else(|| unexpected("category kind", &row.kind))?,
            parent: maybe_id(row.parent_id, row.parent_key.as_deref())?,
            mark: Mark::parse(&row.mark).ok_or_else(|| unexpected("mark", &row.mark))?,
            archived: row.archived_at.is_some(),
            merged: merged.map(|into| Merged {
                into,
                children: if row.merged_children_under {
                    ChildrenGo::UnderTarget
                } else {
                    ChildrenGo::TopLevel
                },
            }),
            name: row.name,
        })
    }
}

/// Every category of the user, their own by name.
pub(crate) async fn load(db: &mut PgConnection, user_id: Uuid) -> Result<Categories, ApiError> {
    let own = rows(db, user_id)
        .await?
        .into_iter()
        .map(Own::try_from)
        .collect::<Result<_, _>>()?;
    let hidden: Vec<String> =
        sqlx::query_scalar("SELECT category_key FROM hidden_categories WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(db)
            .await?;
    let hidden: HashSet<&'static str> = hidden
        .iter()
        .filter_map(|key| BuiltIn::find(key))
        .map(|category| category.key)
        .collect();
    Ok(Categories { own, hidden })
}

fn api_kind(kind: CategoryKind) -> api::CategoryKind {
    match kind {
        CategoryKind::Expense => api::CategoryKind::Expense,
        CategoryKind::Income => api::CategoryKind::Income,
    }
}

fn domain_kind(kind: api::CategoryKind) -> CategoryKind {
    match kind {
        api::CategoryKind::Expense => CategoryKind::Expense,
        api::CategoryKind::Income => CategoryKind::Income,
    }
}

fn api_mark(mark: Mark) -> api::CategoryMark {
    match mark {
        Mark::Square => api::CategoryMark::Square,
        Mark::Triangle => api::CategoryMark::Triangle,
        Mark::Quarter => api::CategoryMark::Quarter,
        Mark::Vbar => api::CategoryMark::Vbar,
        Mark::Circle => api::CategoryMark::Circle,
        Mark::Half => api::CategoryMark::Half,
        Mark::Ring => api::CategoryMark::Ring,
        Mark::Bar => api::CategoryMark::Bar,
    }
}

fn domain_mark(mark: api::CategoryMark) -> Mark {
    match mark {
        api::CategoryMark::Square => Mark::Square,
        api::CategoryMark::Triangle => Mark::Triangle,
        api::CategoryMark::Quarter => Mark::Quarter,
        api::CategoryMark::Vbar => Mark::Vbar,
        api::CategoryMark::Circle => Mark::Circle,
        api::CategoryMark::Half => Mark::Half,
        api::CategoryMark::Ring => Mark::Ring,
        api::CategoryMark::Bar => Mark::Bar,
    }
}

async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(asked): QueryParams<Asked>,
) -> Result<Json<Vec<api::Category>>, ApiError> {
    let today = record::date(asked.today.unwrap_or_else(|| Utc::now().date_naive()))?;
    let mut db = state.pool.acquire().await?;
    let all = all(&mut db, user.id, asked.language(), today).await?;
    Ok(Json(all))
}

/// Every category of the user as the API sends it.
async fn all(
    db: &mut PgConnection,
    user_id: Uuid,
    language: Language,
    today: NaiveDate,
) -> Result<Vec<api::Category>, ApiError> {
    let loaded = ledger::load(db, user_id, today, None).await?;
    let categories = &loaded.ledger.categories;
    let archived: HashMap<Uuid, DateTime<Utc>> = rows(db, user_id)
        .await?
        .into_iter()
        .filter_map(|row| Some((row.id, row.archived_at?)))
        .collect();

    let given: Vec<(Option<Uuid>, Option<String>, i64)> = sqlx::query_as(
        "SELECT c.category_id, c.category_key, count(*)
         FROM transaction_categories c
         JOIN transactions t ON t.id = c.transaction_id AND t.user_id = c.user_id
         WHERE c.user_id = $1 AND c.source <> 'suggestion' AND t.voided_at IS NULL
         GROUP BY c.category_id, c.category_key",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;
    let mut transactions: HashMap<CategoryId, i64> = HashMap::new();
    for (id, key, count) in given {
        let id = categories.resolve(id_of(id, key.as_deref())?);
        *transactions.entry(id).or_default() += count;
    }
    let in_use: HashSet<Uuid> = in_use(db, user_id).await?.into_iter().collect();

    let coverage = loaded
        .ledger
        .periods()
        .last()
        .map(|period| categories.coverage(&loaded.ledger.plan, period))
        .unwrap_or_default();
    categories
        .ids()
        .map(|id| {
            let own = id.own().and_then(|id| categories.find(id));
            let missing = || unexpected("category", &id.to_string());
            Ok(api::Category {
                id: id.to_string(),
                built_in: own.is_none(),
                name: categories
                    .name(id, language)
                    .ok_or_else(missing)?
                    .to_owned(),
                kind: api_kind(categories.kind(id).ok_or_else(missing)?),
                parent: categories.parent(id).map(|parent| parent.to_string()),
                mark: api_mark(categories.mark(id).ok_or_else(missing)?),
                hidden: categories.is_hidden(id),
                archived_at: own.and_then(|own| archived.get(&own.id).copied()),
                merged_into: own
                    .filter(|own| own.merged.is_some())
                    .map(|_| categories.resolve(id).to_string()),
                transactions: transactions
                    .get(&id)
                    .map_or(0, |count| u32::try_from(*count).unwrap_or(u32::MAX)),
                in_use: own.is_none_or(|own| in_use.contains(&own.id)),
                plan_item_id: coverage.item(categories, id),
            })
        })
        .collect()
}

/// The user's categories something points at: a transaction (a deleted one can
/// be brought back), a plan item, a child, or one merged into it.
async fn in_use(db: &mut PgConnection, user_id: Uuid) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT category_id FROM transaction_categories
         WHERE user_id = $1 AND category_id IS NOT NULL
         UNION SELECT category_id FROM plan_item_categories
         WHERE user_id = $1 AND category_id IS NOT NULL
         UNION SELECT parent_id FROM categories WHERE user_id = $1 AND parent_id IS NOT NULL
         UNION SELECT merged_into_id FROM categories
         WHERE user_id = $1 AND merged_into_id IS NOT NULL",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
}

/* --------------------------------------------------------------- the list */

/// The user's own category that a path names.
fn own<'a>(categories: &'a Categories, value: &str) -> Result<&'a Own, ApiError> {
    match CategoryId::parse(value) {
        Some(CategoryId::BuiltIn(_)) => Err(Refused::BuiltIn.into()),
        Some(CategoryId::Own(id)) => Ok(categories.find(id).ok_or(Refused::NotFound)?),
        None => Err(Refused::NotFound.into()),
    }
}

/// A parent as the user named it, or as it is.
fn parent(categories: &Categories, value: Option<&str>) -> Result<Option<CategoryId>, ApiError> {
    value
        .map(|value| known(categories, value).map_err(|_| Refused::ParentInvalid.into()))
        .transpose()
}

async fn add(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(asked): QueryParams<Asked>,
    JsonBody(body): JsonBody<api::NewCategory>,
) -> Result<(StatusCode, Json<api::Category>), ApiError> {
    let name = record::name(&body.name)?;
    let kind = domain_kind(body.kind);
    let mut tx = state.pool.begin().await?;
    transfers::lock(&mut tx, user.id).await?;
    let categories = load(&mut tx, user.id).await?;
    let parent = parent(&categories, body.parent.as_deref())?;
    categories.check_place(&name, kind, parent, asked.language(), None)?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO categories (user_id, name, kind, parent_id, parent_key, mark)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(user.id)
    .bind(&name)
    .bind(kind.as_str())
    .bind(parent.and_then(CategoryId::own))
    .bind(parent.and_then(CategoryId::key))
    .bind(domain_mark(body.mark).as_str())
    .fetch_one(&mut *tx)
    .await?;
    let today = record::date(asked.today.unwrap_or_else(|| Utc::now().date_naive()))?;
    let id = CategoryId::Own(id).to_string();
    let category = all(&mut tx, user.id, asked.language(), today)
        .await?
        .into_iter()
        .find(|category| category.id == id)
        .ok_or_else(ApiError::internal)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(category)))
}

async fn change(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<String>,
    QueryParams(asked): QueryParams<Asked>,
    JsonBody(body): JsonBody<api::CategoryUpdate>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;
    transfers::lock(&mut tx, user.id).await?;
    let categories = load(&mut tx, user.id).await?;
    let own = own(&categories, &id)?;
    let before = categories.parent(CategoryId::Own(own.id));
    let name = match &body.name {
        Some(name) => record::name(name)?,
        None => own.name.clone(),
    };
    let parent = match &body.parent {
        Some(moved) => parent(&categories, moved.as_deref())?,
        None => before,
    };
    // Where it is already is no place to check: its parent may be archived.
    if parent != before {
        categories.check_place(&name, own.kind, parent, asked.language(), Some(own.id))?;
    } else if name != own.name {
        categories.check_name(&name, parent, asked.language(), Some(own.id))?;
    }
    // Its own parent stays as it was written unless it moves, so undoing a merge
    // of that one brings this one back too.
    let written = if parent == before { own.parent } else { parent };
    sqlx::query(
        "UPDATE categories SET name = $3, parent_id = $4, parent_key = $5, mark = $6
         WHERE id = $1 AND user_id = $2",
    )
    .bind(own.id)
    .bind(user.id)
    .bind(&name)
    .bind(written.and_then(CategoryId::own))
    .bind(written.and_then(CategoryId::key))
    .bind(body.mark.map_or(own.mark, domain_mark).as_str())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<String>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;
    transfers::lock(&mut tx, user.id).await?;
    let categories = load(&mut tx, user.id).await?;
    let own = own(&categories, &id)?;
    if in_use(&mut tx, user.id).await?.contains(&own.id) {
        return Err(ApiError::conflict(
            "category_in_use",
            "Something still points at this category: archive it or merge it instead",
        ));
    }
    sqlx::query("DELETE FROM categories WHERE id = $1 AND user_id = $2")
        .bind(own.id)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// One time for the category and its children, so unarchiving it brings back the
/// ones that went with it and no other.
async fn archive(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<String>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;
    transfers::lock(&mut tx, user.id).await?;
    let categories = load(&mut tx, user.id).await?;
    let own = own(&categories, &id)?;
    let gone: Vec<Uuid> = categories
        .children(CategoryId::Own(own.id))
        .filter_map(CategoryId::own)
        .chain([own.id])
        .collect();
    sqlx::query(
        "UPDATE categories SET archived_at = now()
         WHERE user_id = $1 AND id = ANY($2) AND archived_at IS NULL",
    )
    .bind(user.id)
    .bind(&gone)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Undoes archiving, and the merge that came with it.
async fn unarchive(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<String>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;
    transfers::lock(&mut tx, user.id).await?;
    let categories = load(&mut tx, user.id).await?;
    let own = own(&categories, &id)?;
    let this = CategoryId::Own(own.id);
    let children: Vec<Uuid> = categories
        .children(this)
        .filter_map(CategoryId::own)
        .collect();
    sqlx::query(
        "UPDATE categories SET archived_at = NULL
         WHERE user_id = $1 AND id = ANY($3)
           AND archived_at = (SELECT archived_at FROM categories WHERE id = $2 AND user_id = $1)",
    )
    .bind(user.id)
    .bind(own.id)
    .bind(&children)
    .execute(&mut *tx)
    .await?;
    // A child has no place without its parent.
    let back: Vec<Uuid> = categories
        .parent(this)
        .and_then(CategoryId::own)
        .into_iter()
        .chain([own.id])
        .collect();
    sqlx::query(
        "UPDATE categories
         SET archived_at = NULL, merged_into_id = NULL, merged_into_key = NULL,
             merged_children_under = false
         WHERE user_id = $1 AND id = ANY($2)",
    )
    .bind(user.id)
    .bind(&back)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn merge(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<String>,
    QueryParams(asked): QueryParams<Asked>,
    JsonBody(body): JsonBody<api::MergeCategory>,
) -> Result<Json<api::CategoryMerged>, ApiError> {
    let mut tx = state.pool.begin().await?;
    transfers::lock(&mut tx, user.id).await?;
    let categories = load(&mut tx, user.id).await?;
    let own = own(&categories, &id)?;
    let into = CategoryId::parse(&body.into).ok_or(Refused::NotFound)?;
    let children = match body.children {
        api::ChildrenGo::TopLevel => ChildrenGo::TopLevel,
        api::ChildrenGo::UnderTarget => ChildrenGo::UnderTarget,
    };
    categories.check_merge(own.id, Merged { into, children }, asked.language())?;

    // What counted as this one: itself, and the ones merged into it before.
    let moving: Vec<Uuid> = categories
        .own
        .iter()
        .filter(|other| categories.resolve(CategoryId::Own(other.id)) == CategoryId::Own(own.id))
        .map(|other| other.id)
        .collect();
    let (transactions, plan_items): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM transaction_categories c
                 JOIN transactions t ON t.id = c.transaction_id AND t.user_id = c.user_id
                 WHERE c.user_id = $1 AND c.category_id = ANY($2) AND t.voided_at IS NULL),
                (SELECT count(DISTINCT plan_item_id) FROM plan_item_categories
                 WHERE user_id = $1 AND category_id = ANY($2))",
    )
    .bind(user.id)
    .bind(&moving)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE categories
         SET archived_at = COALESCE(archived_at, now()), merged_into_id = $3,
             merged_into_key = $4, merged_children_under = $5
         WHERE id = $1 AND user_id = $2",
    )
    .bind(own.id)
    .bind(user.id)
    .bind(into.own())
    .bind(into.key())
    .bind(children == ChildrenGo::UnderTarget)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let count = |value: i64| u32::try_from(value).unwrap_or(u32::MAX);
    Ok(Json(api::CategoryMerged {
        transactions: count(transactions),
        plan_items: count(plan_items),
    }))
}

/// The built-in category a path names.
fn built_in(value: &str) -> Result<&'static str, ApiError> {
    match CategoryId::parse(value) {
        Some(CategoryId::BuiltIn(key)) => Ok(key),
        _ => Err(ApiError::not_found("No such built-in category")),
    }
}

async fn hide(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(key): PathParam<String>,
) -> Result<StatusCode, ApiError> {
    sqlx::query(
        "INSERT INTO hidden_categories (user_id, category_key) VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
    )
    .bind(user.id)
    .bind(built_in(&key)?)
    .execute(&state.pool)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Its parent comes back too: a child has no place without it.
async fn unhide(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(key): PathParam<String>,
) -> Result<StatusCode, ApiError> {
    let key = built_in(&key)?;
    let parent = BuiltIn::find(key).and_then(|category| category.parent);
    sqlx::query("DELETE FROM hidden_categories WHERE user_id = $1 AND category_key IN ($2, $3)")
        .bind(user.id)
        .bind(key)
        .bind(parent)
        .execute(&state.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/* ------------------------------------------------------- on a transaction */

async fn set_category(
    State(state): State<AppState>,
    user: CurrentUser,
    PathParam(id): PathParam<Uuid>,
    JsonBody(body): JsonBody<api::TransactionCategoryRequest>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;
    categorise(&mut tx, user.id, id, body.category.as_deref()).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Gives a transaction a category, or takes away the one the user chose:
/// `PUT /api/transactions/{id}/category` and its preview.
pub(crate) async fn categorise(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    category: Option<&str>,
) -> Result<(), ApiError> {
    let flow = transactions::flow_now(db, user_id, id).await?;
    match category {
        Some(category) => give(db, user_id, id, category, flow).await,
        None => {
            sqlx::query(
                "DELETE FROM transaction_categories
                 WHERE transaction_id = $1 AND user_id = $2 AND source = 'user'",
            )
            .bind(id)
            .bind(user_id)
            .execute(db)
            .await?;
            Ok(())
        }
    }
}

/// Writes the category of a transaction that is of this `flow`.
pub(crate) async fn give(
    db: &mut PgConnection,
    user_id: Uuid,
    transaction: Uuid,
    category: &str,
    flow: Flow,
) -> Result<(), ApiError> {
    let categories = load(db, user_id).await?;
    let id = known(&categories, category)?;
    if categories.counted(id, flow).is_none() {
        return Err(Refused::WrongKind.into());
    }
    sqlx::query(
        "INSERT INTO transaction_categories
             (transaction_id, user_id, category_id, category_key, source)
         VALUES ($1, $2, $3, $4, 'user')
         ON CONFLICT (transaction_id) DO UPDATE
         SET category_id = excluded.category_id, category_key = excluded.category_key,
             source = 'user'",
    )
    .bind(transaction)
    .bind(user_id)
    .bind(id.own())
    .bind(id.key())
    .execute(db)
    .await?;
    Ok(())
}

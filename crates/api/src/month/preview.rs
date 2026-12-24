//! What a change would do to the open month. It is made in a database
//! transaction that is always rolled back, so the figures are the ones saving it
//! gives, by the same code.

use api_types::month as api;
use axum::{Json, extract::State};

use super::{Today, load::load, view};
use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    categorise,
    json::{JsonBody, QueryParams},
    plan, record, review, transfers,
};

pub(super) async fn preview(
    State(state): State<AppState>,
    user: CurrentUser,
    QueryParams(query): QueryParams<Today>,
    JsonBody(change): JsonBody<api::Change>,
) -> Result<Json<api::MonthPreview>, ApiError> {
    let today = query.day()?;
    let mut db = state.pool.begin().await?;
    let before = view::view(&load(&mut db, user.id, today, None).await?, None)?;
    match change {
        api::Change::AddTransaction { transaction } => {
            record::add(&mut db, user.id, &transaction).await?;
        }
        api::Change::EditTransaction { id, transaction } => {
            record::replace(&mut db, user.id, id, &transaction).await?;
        }
        api::Change::DeleteTransaction { id } => record::delete(&mut db, user.id, id).await?,
        api::Change::AddPlanItem { item } => {
            plan::write(&mut db, user.id, item).await?;
        }
        api::Change::SetPlanItemVersions { id, versions } => {
            plan::set_versions(&mut db, user.id, id, versions).await?;
        }
        api::Change::SetFlow { id, flow } => {
            record::set_flow_of(&mut db, user.id, id, flow).await?
        }
        api::Change::LinkPlanItem {
            id,
            plan_item_id,
            outside_plan,
        } => {
            record::link_to(&mut db, user.id, id, plan_item_id, outside_plan).await?;
        }
        api::Change::SetCategory { id, category } => {
            categorise::choose(&mut db, user.id, &[id], category.as_deref(), None).await?;
        }
        api::Change::SkipPlanItem { id, day } => {
            plan::skip_in(&mut db, user.id, id, today, day).await?;
        }
        api::Change::UnskipPlanItem { id, day } => {
            plan::unskip_in(&mut db, user.id, id, today, day).await?;
        }
        api::Change::AnswerReview { answer } => {
            review::answer_in(&mut db, user.id, answer).await?;
        }
        api::Change::UndoTransfer { id } => {
            transfers::undo_in(&mut db, user.id, id).await?;
        }
    }
    let after = view::view(&load(&mut db, user.id, today, None).await?, None)?;
    db.rollback().await?;
    Ok(Json(api::MonthPreview { before, after }))
}

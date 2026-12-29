//! What a change would do to the open month, and to the closed ones. It is made in
//! a database transaction that is always rolled back, so the figures are the ones
//! saving it gives, by the same code.

use api_types::month as api;
use axum::{Json, extract::State};
use chrono::NaiveDate;
use rahvo_domain::month::{Month, cascade::Cascade};
use sqlx::PgConnection;
use uuid::Uuid;

use super::{Today, load::load, view};
use crate::{
    ApiError, AppState,
    auth::CurrentUser,
    cards, categorise, instalments,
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
    let (before, months) = open_month(&mut db, user.id, today).await?;
    match change {
        api::Change::AddTransaction { transaction } => {
            record::add(&mut db, user.id, &transaction).await?;
        }
        api::Change::EditTransaction { id, transaction } => {
            record::replace(&mut db, user.id, id, &transaction).await?;
        }
        api::Change::DeleteTransaction { id } => record::delete(&mut db, user.id, id).await?,
        api::Change::AddPlanItem { item } => {
            plan::write(&mut db, user.id, item, today).await?;
        }
        api::Change::SetPlanItemVersions {
            id,
            versions,
            history_from,
        } => {
            let body = api::PlanItemVersions {
                versions,
                history_from,
            };
            plan::set_versions(&mut db, user.id, id, body, today).await?;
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
        api::Change::SplitPurchase { split } => {
            instalments::split_in(&mut db, user.id, &split, today).await?;
        }
        api::Change::EndInstalments { id, end } => {
            instalments::end_in(&mut db, user.id, id, &end, today).await?;
        }
    }
    let (after, months_after) = open_month(&mut db, user.id, today).await?;
    db.rollback().await?;
    Ok(Json(api::MonthPreview {
        before,
        after,
        closed: closed(&months, &months_after),
    }))
}

/// The closed months that differ.
fn closed(before: &[Month], after: &[Month]) -> Vec<api::ClosedMonthPreview> {
    before
        .iter()
        .filter(|month| month.period.is_closed())
        .filter_map(|was| {
            let is = after
                .iter()
                .find(|month| month.period.start == was.period.start)?;
            (is.period.is_closed() && is.cascade != was.cascade).then(|| api::ClosedMonthPreview {
                start: was.period.start,
                month: was.period.month,
                before: figures(&was.cascade),
                after: figures(&is.cascade),
            })
        })
        .collect()
}

fn figures(cascade: &Cascade) -> api::ClosedFigures {
    api::ClosedFigures {
        fixed_minor: cascade.fixed_minor,
        saving_minor: cascade.saving_minor,
        variable_minor: cascade.variable_minor,
        unplanned_minor: cascade.unplanned_minor,
        overrun_minor: cascade.overrun_minor,
        result_minor: cascade.free_now_minor,
    }
}

/// The open month as the API sends it, and every month.
async fn open_month(
    db: &mut PgConnection,
    user_id: Uuid,
    today: NaiveDate,
) -> Result<(api::MonthView, Vec<Month>), ApiError> {
    let loaded = load(db, user_id, today, None).await?;
    let cards = cards::signals(db, user_id, today, &loaded.currency).await?;
    Ok((view::view(&loaded, cards, None)?, loaded.ledger.months()))
}

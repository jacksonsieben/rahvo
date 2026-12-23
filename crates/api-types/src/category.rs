//! Categories (docs/spec/05-categories.md): where the money went. A category is
//! named by its id: the stable key of a built-in one (`groceries`), or the uuid
//! of one of the user's own.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// Which transactions a category can label. It never changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum CategoryKind {
    Expense,
    Income,
}

/// The shape a category is drawn with, which brings its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum CategoryMark {
    Square,
    Triangle,
    Quarter,
    Vbar,
    Circle,
    Half,
    Ring,
    Bar,
}

/// An item of `GET /api/categories?language=&today=`: the built-in ones, then
/// the user's own by name, archived ones too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Category {
    pub id: String,
    /// Rahvo's: the same for everyone, it can only be hidden.
    pub built_in: bool,
    /// A built-in one's is in the language asked for.
    pub name: String,
    pub kind: CategoryKind,
    /// The top-level category it is inside of.
    pub parent: Option<String>,
    /// Its parent's, when it has one.
    pub mark: CategoryMark,
    /// The user never uses it: it is left out of the pickers.
    pub hidden: bool,
    #[ts(type = "string | null")]
    pub archived_at: Option<DateTime<Utc>>,
    /// The category it was merged into, which has all it had.
    pub merged_into: Option<String>,
    /// How many transactions have it, without its children's.
    pub transactions: u32,
    /// Something points at it, so it can't be deleted.
    pub in_use: bool,
    /// The plan item it counts against in the open month.
    pub plan_item_id: Option<Uuid>,
}

/// Body of `POST /api/categories`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct NewCategory {
    pub name: String,
    pub kind: CategoryKind,
    /// A top-level category of the same kind, or null for the top level.
    pub parent: Option<String>,
    pub mark: CategoryMark,
}

/// Body of `PATCH /api/categories/{id}`: what to change; what is left out stays.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CategoryUpdate {
    #[serde(default)]
    #[ts(optional)]
    pub name: Option<String>,
    /// Null moves it to the top level.
    #[serde(
        default,
        deserialize_with = "given",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional, type = "string | null")]
    pub parent: Option<Option<String>>,
    #[serde(default)]
    #[ts(optional)]
    pub mark: Option<CategoryMark>,
}

/// Where the children of a merged category go.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum ChildrenGo {
    #[default]
    TopLevel,
    UnderTarget,
}

/// Body of `POST /api/categories/{id}/merge`. `POST …/unarchive` undoes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct MergeCategory {
    pub into: String,
    #[serde(default)]
    pub children: ChildrenGo,
}

/// Answer of `POST /api/categories/{id}/merge`: what moved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CategoryMerged {
    pub transactions: u32,
    pub plan_items: u32,
}

/// Body of `PUT /api/transactions/{id}/category`; null takes away the one the
/// user chose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct TransactionCategoryRequest {
    pub category: Option<String>,
}

/// What a category amounts to in a month, without its children.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CategoryTotal {
    pub category: String,
    /// Spent, less what came back; or received.
    #[ts(type = "number")]
    pub total_minor: i64,
}

/// A field that is there, even as null; `None` is one left out.
pub(crate) fn given<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::deserialize(deserializer).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parent_left_out_is_not_a_parent_taken_away() {
        let read = |json| serde_json::from_str::<CategoryUpdate>(json).unwrap().parent;
        assert_eq!(read("{}"), None);
        assert_eq!(read(r#"{"parent":null}"#), Some(None));
        assert_eq!(read(r#"{"parent":"health"}"#), Some(Some("health".into())));
    }
}

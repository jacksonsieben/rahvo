//! Categories (docs/spec/05-categories.md): where the money went. A category is
//! named by its id: the stable key of a built-in one (`groceries`), or the uuid
//! of one of the user's own.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::{month::MonthView, review::ReviewTransaction};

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
    /// How many of the user's rules set it.
    pub rules: u32,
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
    pub rules: u32,
    pub plan_items: u32,
}

/// Body of `PUT /api/transactions/{id}/category`; null takes away the one the
/// user chose, so rules and suggestions decide again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct TransactionCategoryRequest {
    pub category: Option<String>,
    /// Also keeps a rule: what fits this is of that category from now on.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub rule: Option<RuleConditions>,
}

/// Body of `POST /api/transactions/category`: one category for all of these.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CategoriseRequest {
    pub transaction_ids: Vec<Uuid>,
    pub category: Option<String>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub rule: Option<RuleConditions>,
}

/// What a category choice wrote. It is also the body of
/// `POST /api/transactions/category/undo`, which takes all of it back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Categorised {
    /// What the user had chosen for each one before.
    pub before: Vec<ChosenCategory>,
    /// The rule that was kept, unless one said the same already.
    pub rule: Option<KeptRule>,
    /// How many other transactions changed category with it.
    pub others: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ChosenCategory {
    pub transaction_id: Uuid,
    /// Null when the user had chosen none.
    pub category: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct KeptRule {
    pub id: Uuid,
    /// The category this rule set before; null when it is new.
    pub was: Option<String>,
}

/// What speaks most for a suggested category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum SuggestionReason {
    /// The same account number as earlier ones.
    Iban,
    /// The same payee.
    Name,
    Description,
    /// What the bank says the merchant sells.
    MerchantCode,
}

/// A category Rahvo found by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CategorySuggestion {
    pub category: String,
    pub confidence_pct: u32,
    /// It counts without asking. Otherwise it is only a question.
    pub accepted: bool,
    pub reason: SuggestionReason,
    /// How many like it have that category; none by the merchant's code alone.
    pub similar: u32,
}

/// An item of `GET /api/review/categories`: transactions without a category, of
/// one payee, so one answer covers them. The answer is
/// `POST /api/transactions/category`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CategoryQuestion {
    pub kind: CategoryKind,
    /// The newest first.
    pub transactions: Vec<ReviewTransaction>,
    pub suggestion: Option<CategorySuggestion>,
    /// The ways a rule could know the next one, the surest first.
    pub rules: Vec<RuleConditions>,
}

/// Which way the money went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum MoneySide {
    Out,
    In,
}

/// Amounts of one currency, in or out, without the limits themselves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct RuleAmounts {
    pub currency: String,
    #[ts(type = "number | null")]
    pub above_minor: Option<i64>,
    #[ts(type = "number | null")]
    pub below_minor: Option<i64>,
}

/// Days of the month, both included; from 28 to 3 goes through its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct RuleDays {
    pub from: u32,
    pub to: u32,
}

/// What a transaction has to be for a rule to fit it: all of the ones that are
/// not null, and at least one besides `side`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct RuleConditions {
    /// The counterparty's name, whatever its case, accents and legal form.
    pub payee: Option<String>,
    /// These words, one after the other, in the description or the payee.
    pub description: Option<String>,
    pub counterparty_iban: Option<String>,
    pub account_id: Option<Uuid>,
    pub side: Option<MoneySide>,
    pub amount: Option<RuleAmounts>,
    pub days: Option<RuleDays>,
}

/// Body of `POST /api/category-rules`, and what `PUT …/{id}` changes one to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct NewCategoryRule {
    pub when: RuleConditions,
    pub category: String,
}

/// An item of `GET /api/category-rules?today=`, in the order they apply: the
/// first that fits a transaction decides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CategoryRule {
    pub id: Uuid,
    pub when: RuleConditions,
    pub category: String,
    /// How many transactions have their category from it.
    pub transactions: u32,
    /// How many of those are in closed months.
    pub closed_transactions: u32,
    /// How many it fits but a rule above decides.
    pub overtaken: u32,
}

/// Body of `PUT /api/category-rules/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CategoryRuleUpdate {
    pub rule: NewCategoryRule,
    /// Keeps the rule as it was just below, for what the changed one no longer
    /// fits.
    #[serde(default)]
    pub keep_rest: bool,
}

/// Answer of `POST /api/category-rules` and `PUT /api/category-rules/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CategoryRuleSaved {
    pub id: Uuid,
    /// The rule `keep_rest` added.
    pub rest_id: Option<Uuid>,
}

/// Body of `PUT /api/category-rules/order`: every rule, in its new order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CategoryRuleOrder {
    pub ids: Vec<Uuid>,
}

/// Body of `POST /api/category-rules/preview?today=`: a change to try.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "change", rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum CategoryRuleChange {
    /// What `POST /api/transactions/category` saves.
    Categorise {
        transaction_ids: Vec<Uuid>,
        category: String,
        rule: Option<RuleConditions>,
    },
    /// What `PUT /api/category-rules/{id}` saves.
    Change {
        id: Uuid,
        rule: NewCategoryRule,
        #[serde(default)]
        keep_rest: bool,
    },
    Delete {
        id: Uuid,
    },
    Order {
        ids: Vec<Uuid>,
    },
}

/// Answer of `POST /api/category-rules/preview`: what the change would do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CategoryRulePreview {
    /// How many transactions change category, without the ones chosen in the
    /// same step.
    pub transactions: u32,
    /// The same, by what they change from and to; the most first.
    pub moves: Vec<CategoryMove>,
    /// The closed months it touches, oldest first.
    pub closed: Vec<ClosedMonthChange>,
    pub before: MonthView,
    pub after: MonthView,
    /// The changed rule fits fewer than before, so `keep_rest` makes sense.
    pub narrows: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct CategoryMove {
    /// Null for uncategorised.
    pub from: Option<String>,
    pub to: Option<String>,
    pub transactions: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ClosedMonthChange {
    /// The first day of the month it is named after.
    #[ts(type = "string")]
    pub month: NaiveDate,
    /// How many of its transactions change category.
    pub transactions: u32,
    #[ts(type = "number")]
    pub result_before_minor: i64,
    #[ts(type = "number")]
    pub result_after_minor: i64,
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

//! Which category a transaction gets when the user chose none (spec 05): the
//! user's rules first, then what Rahvo suggests from what they chose before.
//!
//! [`assign`] always looks at the whole history, so its result depends on the
//! data and never on the order in which it arrived. The caller brings the
//! transactions and stores what comes out.

mod group;
mod mcc;
pub mod rule;
mod suggest;
#[cfg(test)]
mod tests;

use chrono::NaiveDate;
use uuid::Uuid;

use crate::{
    category::{Categories, CategoryId, CategoryKind},
    flow::Flow,
    transfer::{
        rule::{DESCRIPTION_MIN_CHARS, steady},
        words::{iban, words},
    },
};
use rule::Rule;

pub use group::{Group, groups};
pub use suggest::{Reason, Suggestion};

/// Stored with each suggestion. Raise it with any change to what is suggested:
/// everybody's categories are then worked out again.
pub const SUGGESTER_VERSION: i32 = 1;

/// Confidence is in percent. From this on, a suggestion counts without asking,
/// if the user confirmed its category on a similar transaction.
pub const ACCEPT_PCT: u32 = 85;
/// Below this, nothing is suggested.
pub const SUGGEST_PCT: u32 = 50;

/// A booked transaction, as far as its category goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tx {
    pub id: Uuid,
    pub account: Uuid,
    pub booked_on: NaiveDate,
    /// Negative is money out.
    pub amount_minor: i64,
    pub currency: String,
    pub description: String,
    pub counterparty_name: Option<String>,
    pub counterparty_iban: Option<String>,
    /// What the bank says the merchant sells (ISO 18245).
    pub merchant_code: Option<String>,
    pub flow: Flow,
    /// The category the user chose.
    pub chosen: Option<CategoryId>,
}

impl Tx {
    fn kind(&self) -> Option<CategoryKind> {
        CategoryKind::of(self.flow)
    }

    /// What it has in common with other payments to the same payee, the surest
    /// first.
    fn keys(&self) -> impl Iterator<Item = Key> {
        let iban = iban(self.counterparty_iban.as_deref()).map(Key::Iban);
        let name = self
            .counterparty_name
            .as_deref()
            .and_then(name_key)
            .map(Key::Name);
        let text = text_key(&self.description).map(Key::Text);
        [iban, name, text].into_iter().flatten()
    }
}

/// How two payments are known to be alike.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Key {
    Iban(String),
    Name(String),
    Text(String),
}

/// How companies end their names: it says nothing about which one it is.
const LEGAL_SUFFIXES: &[&[&str]] = &[
    &["unipessoal"],
    &["lda"],
    &["ltda"],
    &["eireli"],
    &["sa"],
    &["s", "a"],
    &["sgps"],
    &["sl"],
    &["s", "l"],
    &["slu"],
    &["srl"],
    &["s", "r", "l"],
    &["spa"],
    &["s", "p", "a"],
    &["sarl"],
    &["s", "a", "r", "l"],
    &["sas"],
    &["s", "a", "s"],
    &["gmbh"],
    &["ag"],
    &["kg"],
    &["ug"],
    &["bv"],
    &["b", "v"],
    &["nv"],
    &["n", "v"],
    &["oy"],
    &["ltd"],
    &["limited"],
    &["llc"],
    &["inc"],
    &["plc"],
];

/// A counterparty's name as it is compared: whatever its case, accents and
/// legal form. `None` when there is nothing in it.
fn name_key(name: &str) -> Option<String> {
    let words = words(name);
    let mut kept = words.as_slice();
    // A name that is only a suffix is a name.
    while let Some(rest) = LEGAL_SUFFIXES
        .iter()
        .filter_map(|suffix| {
            let at = kept.len().checked_sub(suffix.len())?;
            (at > 0 && kept[at..] == **suffix).then(|| &kept[..at])
        })
        .min_by_key(|rest| rest.len())
    {
        kept = rest;
    }
    (!kept.is_empty()).then(|| kept.join(" "))
}

/// The part of a description that stays from one payment to the next, as it is
/// compared. `None` when it says too little to know one by.
fn text_key(description: &str) -> Option<String> {
    let words = words(&steady(description));
    let says: usize = words.iter().map(|word| word.chars().count()).sum();
    (says >= DESCRIPTION_MIN_CHARS).then(|| words.join(" "))
}

/// The category a transaction got without the user choosing it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Assigned {
    pub tx: Uuid,
    pub category: CategoryId,
    pub by: By,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    Rule(Uuid),
    Suggestion(Suggestion),
}

/// Gives a category to every transaction the user gave none: by the first rule
/// that fits, else by a suggestion. `rules` are in the user's order.
pub fn assign(categories: &Categories, rules: &[Rule], txs: &[Tx]) -> Vec<Assigned> {
    let mut assigned: Vec<Assigned> = txs
        .iter()
        .filter(|tx| tx.chosen.is_none())
        .filter_map(|tx| {
            let rule = rules.iter().find(|rule| rule.sets(categories, tx))?;
            Some(Assigned {
                tx: tx.id,
                category: rule.category,
                by: By::Rule(rule.id),
            })
        })
        .collect();
    let suggested = suggest::suggest(categories, txs, &assigned);
    assigned.extend(suggested);
    assigned
}

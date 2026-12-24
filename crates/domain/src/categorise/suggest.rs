//! What Rahvo suggests when neither the user nor a rule says (spec 05,
//! "Suggestions"): only from what they said before, and from the bank's code of
//! the merchant.

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
};

use uuid::Uuid;

use super::{ACCEPT_PCT, Assigned, By, Key, SUGGEST_PCT, Tx, mcc};
use crate::category::{Categories, CategoryId, CategoryKind};

/// The same counterparty IBAN as something categorised before.
const IBAN_PCT: u32 = 70;
/// The same counterparty name.
const NAME_PCT: u32 = 60;
/// The same description, without digits, dates and references.
const DESCRIPTION_PCT: u32 = 40;
/// The last ones like it all have the same category…
const AGREEMENT_PCT: u32 = 20;
/// …when there are this many.
const AGREEMENT_COUNT: usize = 3;
/// Some like it have another category.
const DISAGREEMENT_PCT: u32 = 30;
/// The merchant's code says it.
const CODE_PCT: u32 = 50;

/// How sure a suggestion is, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Suggestion {
    pub confidence_pct: u32,
    /// It counts without asking.
    pub accepted: bool,
    pub reason: Reason,
    /// How many transactions like it have this category. None by the merchant's
    /// code alone.
    pub similar: usize,
}

/// What speaks most for a suggestion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Iban,
    Name,
    Description,
    MerchantCode,
}

impl Reason {
    pub const ALL: [Self; 4] = [
        Self::Iban,
        Self::Name,
        Self::Description,
        Self::MerchantCode,
    ];

    /// The value stored and sent.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Iban => "iban",
            Self::Name => "name",
            Self::Description => "description",
            Self::MerchantCode => "merchant_code",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|reason| reason.as_str() == value)
    }
}

/// A transaction whose category the user, or a rule of theirs, said.
struct Past<'a> {
    tx: &'a Tx,
    category: CategoryId,
    kind: CategoryKind,
    by_user: bool,
}

/// What was said before, by what the transactions have in common, the newest
/// first.
struct History<'a>(HashMap<Key, Vec<Past<'a>>>);

impl<'a> History<'a> {
    fn new(categories: &Categories, txs: &'a [Tx], ruled: &[Assigned]) -> Self {
        let ruled: HashMap<Uuid, CategoryId> =
            ruled.iter().map(|rule| (rule.tx, rule.category)).collect();
        let mut by_key: HashMap<Key, Vec<Past<'a>>> = HashMap::new();
        let mut newest: Vec<&Tx> = txs.iter().collect();
        newest.sort_by_key(|tx| Reverse((tx.booked_on, tx.id)));
        for tx in newest {
            let Some(given) = tx.chosen.or_else(|| ruled.get(&tx.id).copied()) else {
                continue;
            };
            let (Some(category), Some(kind)) = (categories.counted(given, tx.flow), tx.kind())
            else {
                continue;
            };
            for key in tx.keys() {
                by_key.entry(key).or_default().push(Past {
                    tx,
                    category,
                    kind,
                    by_user: tx.chosen.is_some(),
                });
            }
        }
        Self(by_key)
    }

    /// The transactions like `tx` by one key.
    fn like(&self, tx: &Tx, key: &Key) -> Vec<&Past<'a>> {
        self.0
            .get(key)
            .into_iter()
            .flatten()
            .filter(|past| Some(past.kind) == tx.kind())
            // Banks write "Card payment" for every shop: the same words are no
            // sign when the payees are known and differ.
            .filter(|past| !matches!(key, Key::Text(_)) || !other_payee(tx, past.tx))
            .collect()
    }
}

fn other_payee(one: &Tx, other: &Tx) -> bool {
    let payee = |tx: &Tx| {
        let mut keys = tx.keys().filter(|key| !matches!(key, Key::Text(_)));
        keys.next()
    };
    matches!((payee(one), payee(other)), (Some(one), Some(other)) if one != other)
}

/// A suggestion for each transaction that has neither a choice of the user's nor
/// a rule's, when there is one. Suggestions never lead to others.
pub(super) fn suggest(categories: &Categories, txs: &[Tx], ruled: &[Assigned]) -> Vec<Assigned> {
    let history = History::new(categories, txs, ruled);
    let by_rule: HashSet<Uuid> = ruled.iter().map(|rule| rule.tx).collect();
    txs.iter()
        .filter(|tx| tx.chosen.is_none() && !by_rule.contains(&tx.id))
        .filter_map(|tx| {
            let (category, suggestion) = one(categories, &history, tx)?;
            Some(Assigned {
                tx: tx.id,
                category,
                by: By::Suggestion(suggestion),
            })
        })
        .collect()
}

fn one(categories: &Categories, history: &History, tx: &Tx) -> Option<(CategoryId, Suggestion)> {
    let kind = tx.kind()?;
    // What the pickers don't offer isn't suggested either.
    let offered = |id: &CategoryId| !categories.is_archived(*id) && !categories.is_hidden(*id);

    let before = tx
        .keys()
        .find_map(|key| {
            let like = history.like(tx, &key);
            (!like.is_empty()).then_some((key, like))
        })
        .map(|(key, like)| from_past(&key, &like))
        .filter(|(category, _)| offered(category));
    let code = tx
        .merchant_code
        .as_deref()
        .and_then(mcc::category)
        .map(CategoryId::BuiltIn)
        .filter(|id| categories.kind(*id) == Some(kind) && offered(id));

    let (category, mut found) = match (before, code) {
        (Some((category, mut found)), Some(code)) if category == code => {
            found.confidence_pct += CODE_PCT;
            (category, found)
        }
        // They say different things: the surer one, the user's own on a tie.
        (Some((category, found)), code) if code.is_none() || found.confidence_pct >= CODE_PCT => {
            (category, found)
        }
        (_, code) => (
            code?,
            Suggestion {
                confidence_pct: CODE_PCT,
                accepted: false,
                reason: Reason::MerchantCode,
                similar: 0,
            },
        ),
    };
    found.confidence_pct = found.confidence_pct.min(100);
    let confirmed = || {
        tx.keys().any(|key| {
            let like = history.like(tx, &key);
            like.iter()
                .any(|past| past.by_user && past.category == category)
        })
    };
    found.accepted = found.confidence_pct >= ACCEPT_PCT && confirmed();
    (found.confidence_pct >= SUGGEST_PCT).then_some((category, found))
}

/// The category of the newest one, and how much the others agree with it.
fn from_past(key: &Key, like: &[&Past]) -> (CategoryId, Suggestion) {
    let category = like[0].category;
    let (base, reason) = match key {
        Key::Iban(_) => (IBAN_PCT, Reason::Iban),
        Key::Name(_) => (NAME_PCT, Reason::Name),
        Key::Text(_) => (DESCRIPTION_PCT, Reason::Description),
    };
    let similar = like.iter().filter(|past| past.category == category).count();
    let mut confidence_pct = base;
    let last = like.iter().take(AGREEMENT_COUNT);
    if last.filter(|past| past.category == category).count() == AGREEMENT_COUNT {
        confidence_pct += AGREEMENT_PCT;
    }
    if similar < like.len() {
        confidence_pct -= DISAGREEMENT_PCT;
    }
    (
        category,
        Suggestion {
            confidence_pct,
            accepted: false,
            reason,
            similar,
        },
    )
}

//! The transactions without a category, by payee: one answer covers a group
//! (spec 05, "Where suggestions are asked").

use std::{cmp::Reverse, collections::HashMap};

use super::{Key, Tx, rule::Conditions};
use crate::category::CategoryKind;

/// Transactions to the same payee, or from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group<'a> {
    pub kind: CategoryKind,
    /// The newest first; never empty.
    pub txs: Vec<&'a Tx>,
    /// The ways a rule could know the next one, the surest first.
    pub rules: Vec<Conditions>,
}

/// Groups the ones that can have a category, the largest group first, then the
/// one with the newest transaction.
pub fn groups<'a>(txs: impl IntoIterator<Item = &'a Tx>) -> Vec<Group<'a>> {
    let mut by_payee: HashMap<(CategoryKind, Key), Vec<&Tx>> = HashMap::new();
    let mut alone = Vec::new();
    for tx in txs {
        let Some(kind) = tx.kind() else { continue };
        match tx.keys().next() {
            Some(key) => by_payee.entry((kind, key)).or_default().push(tx),
            None => alone.push((kind, vec![tx])),
        }
    }
    let mut groups: Vec<Group> = by_payee
        .into_iter()
        .map(|((kind, _), txs)| (kind, txs))
        .chain(alone)
        .map(|(kind, mut txs)| {
            txs.sort_by_key(|tx| Reverse((tx.booked_on, tx.id)));
            let rules = Conditions::offers(txs[0]);
            Group { kind, txs, rules }
        })
        .collect();
    groups.sort_by_key(|group| {
        let newest = group.txs[0];
        Reverse((group.txs.len(), newest.booked_on, newest.id))
    });
    groups
}

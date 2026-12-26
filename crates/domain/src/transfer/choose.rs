//! From candidates to transfers (spec 03, "Choosing pairs"): the surest first,
//! each transaction at most once.

use std::cmp::Reverse;

use chrono::Days;
use uuid::Uuid;

use super::{
    ACCEPT_PCT, Account, DAYS_AFTER, IN_TRANSIT_PCT, MARGIN_PCT, Matched, ONE_SIDED_PCT, Pool,
    RULE_PCT, Review, SUGGEST_PCT, Sides, Transfer, Tx,
    rule::{Action, Rule, Way},
    score::{Candidate, Scorer, Side},
    words::iban,
};

/// How long money may take to arrive.
const WINDOW: Days = Days::new(DAYS_AFTER.unsigned_abs());

impl Pool {
    /// The transfers among these transactions, and what to ask about them.
    pub fn matched(&self) -> Matched {
        let scorer = Scorer::new(self);
        let sides = &scorer.sides;
        let mut taken = vec![false; sides.len()];
        let said = self.by_the_person(&scorer, &mut taken);
        let mut found = self.by_rules(&scorer, &mut taken);

        let mut candidates = scorer.candidates();
        candidates
            .retain(|c| c.confidence_pct >= SUGGEST_PCT && !taken[c.debit] && !taken[c.credit]);
        surest_first(&mut candidates, sides);

        // Each transaction's candidates, to look for rivals.
        let mut of_side: Vec<Vec<usize>> = vec![Vec::new(); sides.len()];
        for (index, candidate) in candidates.iter().enumerate() {
            of_side[candidate.debit].push(index);
            of_side[candidate.credit].push(index);
        }

        let mut unsettled = Vec::new();
        for (index, candidate) in candidates.iter().enumerate() {
            if taken[candidate.debit] || taken[candidate.credit] {
                continue;
            }
            taken[candidate.debit] = true;
            taken[candidate.credit] = true;
            let rivals = of_side[candidate.debit]
                .iter()
                .chain(&of_side[candidate.credit])
                .filter(|other| **other != index)
                .map(|other| &candidates[*other]);
            let review = review(sides, candidate, rivals);
            if let Some(why) = review {
                unsettled.push((*candidate, why));
            }
            found.push(Transfer {
                sides: Sides::Pair {
                    debit: sides[candidate.debit].tx.id,
                    credit: sides[candidate.credit].tx.id,
                },
                confidence_pct: candidate.confidence_pct,
                review,
                rule: None,
            });
        }

        for (side, taken) in sides.iter().zip(&mut taken) {
            if !*taken && let Some(transfer) = self.one_sided(&scorer, side) {
                *taken = true;
                found.push(transfer);
            }
        }
        let questions = self.questions(&scorer, &candidates, &unsettled, &found, &said, &taken);
        Matched {
            transfers: found,
            questions,
            said,
        }
    }

    /// The other sides of what the person said is between two accounts, when they
    /// are there. Both sides are then `taken`.
    fn by_the_person(&self, scorer: &Scorer<'_>, taken: &mut [bool]) -> Vec<(Uuid, Uuid)> {
        let sides = &scorer.sides;
        let said_of = |at: usize| self.said.get(&sides[at].tx.id).copied();
        let mut pairs: Vec<Candidate> = Vec::new();
        for (ours, taken) in taken.iter_mut().enumerate() {
            let Some(with) = said_of(ours) else { continue };
            *taken = true;
            // One the person also spoke of has its own say.
            let theirs = (0..sides.len())
                .filter(|&at| sides[at].tx.account == with && said_of(at).is_none());
            pairs.extend(theirs.filter_map(|theirs| scorer.of_two(ours, theirs)));
        }
        surest_first(&mut pairs, sides);
        let mut found = Vec::new();
        let mut paired = vec![false; sides.len()];
        for pair in pairs {
            if paired[pair.debit] || paired[pair.credit] {
                continue;
            }
            for at in [pair.debit, pair.credit] {
                paired[at] = true;
                taken[at] = true;
            }
            let (ours, theirs) = if said_of(pair.debit).is_some() {
                (pair.debit, pair.credit)
            } else {
                (pair.credit, pair.debit)
            };
            found.push((sides[ours].tx.id, sides[theirs].tx.id));
        }
        found
    }

    /// What the rules say, in their order. What they decide about is `taken`.
    fn by_rules(&self, scorer: &Scorer<'_>, taken: &mut [bool]) -> Vec<Transfer> {
        let sides = &scorer.sides;
        let mut found = Vec::new();
        for rule in &self.rules {
            let ours: Vec<usize> = (0..sides.len())
                .filter(|&at| !taken[at] && is_about(rule, sides[at].tx))
                .collect();
            let with = match rule.action {
                Action::NeverTransfer => {
                    ours.into_iter().for_each(|at| taken[at] = true);
                    continue;
                }
                Action::TransferWith(with) => with,
            };
            let Some(account) = self.accounts.iter().find(|account| account.id == with) else {
                continue;
            };
            // "Not this one": the rule leaves it alone.
            let ours: Vec<usize> = ours
                .into_iter()
                .filter(|&at| {
                    let tx = sides[at].tx;
                    let too_early =
                        rule.way == Way::Out && account.is_card_unknown_on(tx.booked_on);
                    tx.account != with && !scorer.is_apart_from(tx.id, with) && !too_early
                })
                .collect();
            let theirs: Vec<usize> = (0..sides.len())
                .filter(|&at| !taken[at] && sides[at].tx.account == with)
                .collect();
            let mut pairs: Vec<Candidate> = ours
                .iter()
                .flat_map(|&our| theirs.iter().map(move |&their| (our, their)))
                .filter_map(|(our, their)| scorer.of_two(our, their))
                .collect();
            surest_first(&mut pairs, sides);
            for pair in pairs {
                if taken[pair.debit] || taken[pair.credit] {
                    continue;
                }
                taken[pair.debit] = true;
                taken[pair.credit] = true;
                found.push(Transfer {
                    sides: Sides::Pair {
                        debit: sides[pair.debit].tx.id,
                        credit: sides[pair.credit].tx.id,
                    },
                    confidence_pct: RULE_PCT,
                    review: None,
                    rule: Some(rule.id),
                });
            }
            for our in ours {
                if !taken[our] {
                    taken[our] = true;
                    let tx = sides[our].tx;
                    let alone = match rule.way {
                        Way::Out => self.sent(tx, account),
                        Way::In => received(tx, account),
                    };
                    found.push(Transfer {
                        confidence_pct: RULE_PCT,
                        rule: Some(rule.id),
                        ..alone
                    });
                }
            }
        }
        found
    }

    /// A transaction left alone whose IBAN is another of the person's accounts:
    /// money on its way there, or an account where nothing is seen.
    fn one_sided(&self, scorer: &Scorer<'_>, side: &Side<'_>) -> Option<Transfer> {
        let tx = side.tx;
        let pointed = side.counterparty_iban.as_ref()?;
        let account = self
            .accounts
            .iter()
            .filter(|a| a.id != tx.account && iban(a.iban.as_deref()).as_ref() == Some(pointed))
            // Balances in several currencies may share one IBAN.
            .min_by_key(|a| (a.currency != side.account.currency, a.id))?;
        if scorer.is_apart_from(tx.id, account.id) {
            return None;
        }
        if tx.amount_minor < 0 {
            return Some(self.sent(tx, account));
        }
        // A synced account would have shown the debit.
        let unseen = !shows(account, tx.booked_on - WINDOW);
        unseen.then(|| received(tx, account))
    }

    /// Money that left for an account and wasn't seen there.
    fn sent(&self, tx: &Tx, account: &Account) -> Transfer {
        let expected = shows(account, tx.booked_on);
        let waited = self
            .waits
            .get(&tx.id)
            .is_none_or(|until| self.today > *until);
        let late = expected && waited && self.today > tx.booked_on + WINDOW;
        Transfer {
            sides: Sides::To {
                debit: tx.id,
                account: account.id,
            },
            confidence_pct: if expected {
                IN_TRANSIT_PCT
            } else {
                ONE_SIDED_PCT
            },
            review: late.then_some(Review::NotArrived),
            rule: None,
        }
    }
}

/// Whether a rule says something of a transaction.
fn is_about(rule: &Rule, tx: &Tx) -> bool {
    tx.account == rule.account && Way::of(tx.amount_minor) == Some(rule.way) && rule.payee.fits(tx)
}

/// Money that came from an account and wasn't seen leaving it.
fn received(tx: &Tx, account: &Account) -> Transfer {
    Transfer {
        sides: Sides::From {
            credit: tx.id,
            account: account.id,
        },
        confidence_pct: ONE_SIDED_PCT,
        review: None,
        rule: None,
    }
}

/// The surest pair first; between two as sure, the closest in time, then the
/// order they came in. The same data always gives the same order.
fn surest_first(candidates: &mut [Candidate], sides: &[Side<'_>]) {
    candidates.sort_by_key(|c| {
        let (debit, credit) = (sides[c.debit].tx, sides[c.credit].tx);
        (
            Reverse(c.confidence_pct),
            c.apart,
            debit.booked_on,
            (debit.seen_at, debit.id),
            (credit.seen_at, credit.id),
        )
    });
}

/// Whether what moved on that day is seen on the account.
fn shows(account: &Account, day: chrono::NaiveDate) -> bool {
    account.seen_from.is_some_and(|from| from <= day)
}

/// Whether to ask about a pair, and why.
fn review<'a>(
    sides: &[Side<'_>],
    pair: &Candidate,
    mut rivals: impl Iterator<Item = &'a Candidate>,
) -> Option<Review> {
    let rivalled = rivals.any(|rival| {
        rival.confidence_pct.abs_diff(pair.confidence_pct) <= MARGIN_PCT
            && !are_twins(sides, pair, rival)
    });
    if rivalled {
        Some(Review::Ambiguous)
    } else {
        (pair.confidence_pct < ACCEPT_PCT).then_some(Review::Unsure)
    }
}

/// Two pairs so alike that choosing one or the other changes no figure.
pub(super) fn are_twins(sides: &[Side<'_>], one: &Candidate, other: &Candidate) -> bool {
    one.confidence_pct == other.confidence_pct
        && alike(sides[one.debit].tx, sides[other.debit].tx)
        && alike(sides[one.credit].tx, sides[other.credit].tx)
}

fn alike(one: &Tx, other: &Tx) -> bool {
    let same = |tx: &Tx| {
        (
            tx.account,
            tx.amount_minor,
            tx.booked_on,
            tx.value_on,
            tx.description.clone(),
            tx.counterparty_name.clone(),
            iban(tx.counterparty_iban.as_deref()),
        )
    };
    one.id == other.id || same(one) == same(other)
}

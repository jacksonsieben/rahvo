//! From candidates to transfers (spec 03, "Choosing pairs"): the surest first,
//! each transaction at most once.

use std::cmp::Reverse;

use chrono::Days;

use super::{
    ACCEPT_PCT, Account, DAYS_AFTER, IN_TRANSIT_PCT, MARGIN_PCT, Matched, ONE_SIDED_PCT, Pool,
    RULE_PCT, Review, SUGGEST_PCT, Sides, Transfer, Tx,
    rule::Action,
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
        let questions = self.questions(&scorer, &candidates, &unsettled, &found, &taken);
        Matched {
            transfers: found,
            questions,
        }
    }

    /// What the rules say, in their order. What they decide about is `taken`.
    fn by_rules(&self, scorer: &Scorer<'_>, taken: &mut [bool]) -> Vec<Transfer> {
        let sides = &scorer.sides;
        let mut found = Vec::new();
        for rule in &self.rules {
            let debits: Vec<usize> = (0..sides.len())
                .filter(|&at| {
                    let tx = sides[at].tx;
                    !taken[at]
                        && tx.amount_minor < 0
                        && tx.account == rule.account
                        && rule.payee.fits(tx)
                })
                .collect();
            let to = match rule.action {
                Action::NeverTransfer => {
                    debits.into_iter().for_each(|at| taken[at] = true);
                    continue;
                }
                Action::TransferTo(to) => to,
            };
            let Some(account) = self.accounts.iter().find(|account| account.id == to) else {
                continue;
            };
            // "Not this one": the rule leaves it alone.
            let debits: Vec<usize> = debits
                .into_iter()
                .filter(|&at| {
                    let tx = sides[at].tx;
                    tx.account != to
                        && !scorer.is_apart_from(tx.id, to)
                        && !account.is_card_unknown_on(tx.booked_on)
                })
                .collect();
            let credits: Vec<usize> = (0..sides.len())
                .filter(|&at| {
                    !taken[at] && sides[at].tx.account == to && sides[at].tx.amount_minor > 0
                })
                .collect();
            let mut pairs: Vec<Candidate> = debits
                .iter()
                .flat_map(|&debit| credits.iter().map(move |&credit| (debit, credit)))
                .filter_map(|(debit, credit)| scorer.score(debit, credit))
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
            for debit in debits {
                if !taken[debit] {
                    taken[debit] = true;
                    found.push(Transfer {
                        confidence_pct: RULE_PCT,
                        rule: Some(rule.id),
                        ..self.sent(sides[debit].tx, account)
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
        unseen.then_some(Transfer {
            sides: Sides::From {
                credit: tx.id,
                account: account.id,
            },
            confidence_pct: ONE_SIDED_PCT,
            review: None,
            rule: None,
        })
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

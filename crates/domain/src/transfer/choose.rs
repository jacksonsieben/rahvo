//! From candidates to transfers (spec 03, "Choosing pairs"): the surest first,
//! each transaction at most once.

use std::cmp::Reverse;

use chrono::Days;

use super::{
    ACCEPT_PCT, Account, DAYS_AFTER, IN_TRANSIT_PCT, MARGIN_PCT, ONE_SIDED_PCT, Pool, Review,
    SUGGEST_PCT, Sides, Transfer, Tx,
    score::{Candidate, Scorer, Side},
    words::iban,
};

impl Pool {
    /// The transfers among these transactions, the ones to ask about included.
    pub fn transfers(&self) -> Vec<Transfer> {
        let scorer = Scorer::new(self);
        let sides = &scorer.sides;
        let mut candidates = scorer.candidates();
        candidates.retain(|c| c.confidence_pct >= SUGGEST_PCT);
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

        // Each transaction's candidates, to look for rivals.
        let mut of_side: Vec<Vec<usize>> = vec![Vec::new(); sides.len()];
        for (index, candidate) in candidates.iter().enumerate() {
            of_side[candidate.debit].push(index);
            of_side[candidate.credit].push(index);
        }

        let mut taken = vec![false; sides.len()];
        let mut found = Vec::new();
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
            found.push(Transfer {
                sides: Sides::Pair {
                    debit: sides[candidate.debit].tx.id,
                    credit: sides[candidate.credit].tx.id,
                },
                confidence_pct: candidate.confidence_pct,
                review: review(sides, candidate, rivals),
            });
        }

        let alone = sides.iter().zip(&taken).filter(|(_, taken)| !**taken);
        found.extend(alone.filter_map(|(side, _)| self.one_sided(&scorer, side)));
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
        let window = Days::new(DAYS_AFTER.unsigned_abs());
        if tx.amount_minor > 0 {
            // A synced account would have shown the debit.
            let unseen = !shows(account, tx.booked_on - window);
            return unseen.then_some(Transfer {
                sides: Sides::From {
                    credit: tx.id,
                    account: account.id,
                },
                confidence_pct: ONE_SIDED_PCT,
                review: None,
            });
        }
        let expected = shows(account, tx.booked_on);
        Some(Transfer {
            sides: Sides::To {
                debit: tx.id,
                account: account.id,
            },
            confidence_pct: if expected {
                IN_TRANSIT_PCT
            } else {
                ONE_SIDED_PCT
            },
            review: (expected && self.today > tx.booked_on + window).then_some(Review::NotArrived),
        })
    }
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
fn are_twins(sides: &[Side<'_>], one: &Candidate, other: &Candidate) -> bool {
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

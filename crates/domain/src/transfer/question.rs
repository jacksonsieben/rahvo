//! What the matcher can't settle on its own (spec 03, "The review queue").

use std::{cmp::Reverse, collections::HashSet};

use uuid::Uuid;

use super::{
    DAYS_BEFORE, Pool, Review, Sides, Transfer,
    choose::are_twins,
    score::{Candidate, Scorer, Signals},
    words::iban,
};
use crate::record;

/// The most answers to choose from: the closest ones.
const CHOICES_MAX: usize = 5;

/// One question to the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    /// Are these the two sides of a transfer?
    Pair {
        /// Some other pair fits about as well as the first choice.
        ambiguous: bool,
        /// The likeliest first; the others share a side with it.
        choices: Vec<Choice>,
        /// The pairs that a "no" (or a "none of these") is about.
        none: Vec<(Uuid, Uuid)>,
    },
    /// The money left for this account and never showed up there.
    NotArrived {
        debit: Uuid,
        account: Uuid,
        /// What arrived there and may be it, the closest first.
        credits: Vec<Uuid>,
    },
    /// Money sent to an IBAN in the person's own name that is no account Rahvo
    /// knows. Is it theirs?
    OwnAccount {
        iban: String,
        /// The newest first.
        debits: Vec<Uuid>,
    },
}

/// A debit with its credit; or several of them, so alike that one answer covers
/// them all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub pairs: Vec<(Uuid, Uuid)>,
    pub confidence_pct: u32,
    /// Days between the two sides.
    pub apart: i64,
    pub signals: Signals,
}

impl Pool {
    /// `unsettled` are the candidates taken but not accepted, and `taken` tells
    /// the sides that are in a transfer or that a rule decided about. What
    /// touches no tracked account changes nothing in the month: it isn't asked.
    pub(super) fn questions(
        &self,
        scorer: &Scorer<'_>,
        candidates: &[Candidate],
        unsettled: &[(Candidate, Review)],
        found: &[Transfer],
        taken: &[bool],
    ) -> Vec<Question> {
        let sides = &scorer.sides;
        let mut asked = Vec::new();

        let mut left = unsettled.to_vec();
        while let Some(&(head, why)) = left.first() {
            let (alike, rest): (Vec<_>, Vec<_>) = left
                .into_iter()
                .partition(|(other, _)| are_twins(sides, &head, other));
            left = rest;
            if !sides[head.debit].account.tracked && !sides[head.credit].account.tracked {
                continue;
            }
            let pairs: Vec<Candidate> = alike.into_iter().map(|(pair, _)| pair).collect();
            let day = sides[head.debit].tx.booked_on;
            let ambiguous = why == Review::Ambiguous;
            asked.push((day, pair_question(scorer, candidates, &pairs, ambiguous)));
        }

        let counted: HashSet<Uuid> = found
            .iter()
            .filter(|transfer| transfer.review.is_none())
            .filter_map(|transfer| match transfer.sides {
                Sides::Pair { credit, .. } | Sides::From { credit, .. } => Some(credit),
                Sides::To { .. } => None,
            })
            .collect();
        for transfer in found {
            let (Sides::To { debit, account }, Some(Review::NotArrived)) =
                (transfer.sides, transfer.review)
            else {
                continue;
            };
            let Some(from) = sides.iter().find(|s| s.tx.id == debit && s.account.tracked) else {
                continue;
            };
            let mut credits: Vec<_> = sides
                .iter()
                .filter(|to| {
                    to.tx.account == account
                        && to.tx.amount_minor > 0
                        && (to.tx.booked_on - from.tx.booked_on).num_days() >= -DAYS_BEFORE
                        && !counted.contains(&to.tx.id)
                        && !scorer.is_rejected(from.tx, to.tx)
                        && scorer.about_as_much(from, to)
                })
                .collect();
            let sent = from.tx.amount_minor.unsigned_abs();
            credits.sort_by_key(|to| {
                // In another currency, how far off it is says nothing.
                let off = if to.account.currency == from.account.currency {
                    to.tx.amount_minor.unsigned_abs().abs_diff(sent)
                } else {
                    0
                };
                (off, to.tx.booked_on, to.tx.seen_at, to.tx.id)
            });
            credits.truncate(CHOICES_MAX);
            asked.push((
                from.tx.booked_on,
                Question::NotArrived {
                    debit,
                    account,
                    credits: credits.into_iter().map(|to| to.tx.id).collect(),
                },
            ));
        }

        asked.extend(self.unknown_accounts(scorer, taken));
        asked.sort_by_key(|(day, question)| (Reverse(*day), first_of(question)));
        asked.into_iter().map(|(_, question)| question).collect()
    }

    /// Money the person seems to have sent themselves, by where it went.
    fn unknown_accounts(
        &self,
        scorer: &Scorer<'_>,
        taken: &[bool],
    ) -> Vec<(chrono::NaiveDate, Question)> {
        let declined: HashSet<String> = self
            .declined_ibans
            .iter()
            .filter_map(|text| iban(Some(text)))
            .collect();
        let mut sent: Vec<_> = scorer
            .sides
            .iter()
            .zip(taken)
            .filter(|(side, taken)| {
                !**taken && side.account.tracked && side.own_name && side.tx.amount_minor < 0
            })
            .filter_map(|(side, _)| {
                let iban = side.counterparty_iban.as_ref()?;
                // One it can't be declared with is no use asking about.
                let known = scorer.own_ibans.contains(iban) || declined.contains(iban);
                (!known && record::iban(Some(iban)).is_ok()).then_some((iban, side.tx))
            })
            .collect();
        sent.sort_by_key(|(iban, tx)| (*iban, Reverse((tx.booked_on, tx.seen_at, tx.id))));
        sent.chunk_by(|(one, _), (other, _)| one == other)
            .map(|same| {
                let question = Question::OwnAccount {
                    iban: same[0].0.clone(),
                    debits: same.iter().map(|(_, tx)| tx.id).collect(),
                };
                (same[0].1.booked_on, question)
            })
            .collect()
    }
}

fn pair_question(
    scorer: &Scorer<'_>,
    candidates: &[Candidate],
    pairs: &[Candidate],
    ambiguous: bool,
) -> Question {
    let sides = &scorer.sides;
    let ids = |c: &Candidate| (sides[c.debit].tx.id, sides[c.credit].tx.id);
    let choice = |pairs: &[Candidate]| Choice {
        pairs: pairs.iter().map(ids).collect(),
        confidence_pct: pairs[0].confidence_pct,
        apart: pairs[0].apart,
        signals: pairs[0].signals,
    };
    let mut heads = vec![pairs[0]];
    let mut choices = vec![choice(pairs)];
    for other in candidates {
        if choices.len() == CHOICES_MAX {
            break;
        }
        let shares = pairs
            .iter()
            .any(|pair| pair.debit == other.debit || pair.credit == other.credit);
        if shares && !heads.iter().any(|head| are_twins(sides, head, other)) {
            heads.push(*other);
            choices.push(choice(&[*other]));
        }
    }
    let about = if ambiguous { &heads[..] } else { &heads[..1] };
    let none = candidates
        .iter()
        .filter(|other| about.iter().any(|head| are_twins(sides, head, other)))
        .map(ids)
        .collect();
    Question::Pair {
        ambiguous,
        choices,
        none,
    }
}

/// A transaction of the question, so that two of one day keep their order.
fn first_of(question: &Question) -> Option<Uuid> {
    match question {
        Question::Pair { choices, .. } => choices.first()?.pairs.first().map(|(debit, _)| *debit),
        Question::NotArrived { debit, .. } => Some(*debit),
        Question::OwnAccount { debits, .. } => debits.first().copied(),
    }
}

//! What the matcher can't settle on its own (spec 03, "The review queue").

use std::{cmp::Reverse, collections::HashSet};

use uuid::Uuid;

use super::{
    DAYS_BEFORE, Pool, Review, SUGGEST_PCT, Sides, Transfer,
    choose::are_twins,
    rule::Payee,
    score::{Candidate, Scorer, Signals},
    words::{iban, says_card_payment},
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
    /// Money out that reads like the payment of a credit card, when there is one
    /// that shows no payments of its own.
    CardPayment {
        /// The newest first, all to the same payee.
        debits: Vec<Uuid>,
        /// The ones it may have paid, the likeliest first.
        cards: Vec<Uuid>,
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
    /// `unsettled` are the candidates taken but not accepted, `said` the pairs of
    /// what the person spoke of, and `taken` tells the sides that are in a transfer
    /// or that they or a rule decided about. What
    /// touches no tracked account changes nothing in the month: it isn't asked.
    pub(super) fn questions(
        &self,
        scorer: &Scorer<'_>,
        candidates: &[Candidate],
        unsettled: &[(Candidate, Review)],
        found: &[Transfer],
        said: &[(Uuid, Uuid)],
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
            .chain(self.said.keys().copied())
            .chain(said.iter().map(|(_, other)| *other))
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
        let mut waiting: Vec<bool> = taken.to_vec();
        asked.extend(late_card_payments(scorer, &mut waiting));
        asked.extend(self.card_payments(scorer, &waiting));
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

    /// Money that seems to have paid a card where the payment never shows (spec
    /// 07, "When the card is not synced"). Without such a card there is nothing to
    /// ask: the payment is an expense (decision 5).
    fn card_payments(
        &self,
        scorer: &Scorer<'_>,
        taken: &[bool],
    ) -> Vec<(chrono::NaiveDate, Question)> {
        let cards: Vec<_> = self
            .accounts
            .iter()
            .filter_map(|account| Some((account, account.card.as_ref()?)))
            .filter(|(account, _)| account.seen_from.is_none())
            .collect();
        if cards.is_empty() {
            return Vec::new();
        }
        let mut paid: Vec<_> = scorer
            .sides
            .iter()
            .zip(taken)
            .filter(|(side, taken)| {
                !**taken
                    && side.account.tracked
                    && side.account.card.is_none()
                    && side.tx.amount_minor < 0
                    && says_card_payment(&side.tx.description)
            })
            .filter_map(|(side, _)| {
                let mut may: Vec<_> = cards
                    .iter()
                    .filter(|(account, card)| {
                        account.currency == side.account.currency
                            && card.since <= side.tx.booked_on
                            && !scorer.is_apart_from(side.tx.id, account.id)
                    })
                    .map(|(account, card)| (card.pays_from != Some(side.account.id), account.id))
                    .collect();
                may.sort_unstable();
                let may: Vec<Uuid> = may.into_iter().map(|(_, id)| id).collect();
                (!may.is_empty()).then_some((side.tx, Payee::of(side.tx), may))
            })
            .collect();
        paid.sort_by_key(|(tx, ..)| Reverse((tx.booked_on, tx.seen_at, tx.id)));
        let mut asked = Vec::new();
        while !paid.is_empty() {
            let (tx, payee, may) = paid.remove(0);
            let mut debits = vec![tx.id];
            paid.retain(|(other, to, others)| {
                let same = other.account == tx.account
                    && *others == may
                    && payee
                        .as_ref()
                        .zip(to.as_ref())
                        .is_some_and(|(one, other)| one.is_same(other));
                if same {
                    debits.push(other.id);
                }
                !same
            });
            asked.push((tx.booked_on, Question::CardPayment { debits, cards: may }));
        }
        asked
    }
}

/// Payments that a card booked after the window (spec 07, decision 6): both
/// sides are there, and one answer pairs them. They are then `taken`.
fn late_card_payments(
    scorer: &Scorer<'_>,
    taken: &mut [bool],
) -> Vec<(chrono::NaiveDate, Question)> {
    let sides = &scorer.sides;
    let free = |taken: &[bool], paid: bool| -> Vec<usize> {
        (0..sides.len())
            .filter(|&at| {
                let side = &sides[at];
                let fits = if paid {
                    side.tx.amount_minor < 0
                } else {
                    side.tx.amount_minor > 0 && side.account.card.is_some()
                };
                fits && !taken[at]
            })
            .collect()
    };
    let credits = free(taken, false);
    if credits.is_empty() {
        return Vec::new();
    }
    let mut asked = Vec::new();
    for debit in free(taken, true) {
        let mut found: Vec<Candidate> = credits
            .iter()
            .filter(|credit| !taken[**credit])
            .filter_map(|&credit| scorer.late(debit, credit))
            .filter(|pair| pair.confidence_pct >= SUGGEST_PCT)
            .filter(|pair| sides[debit].account.tracked || sides[pair.credit].account.tracked)
            .collect();
        found.sort_by_key(|pair| {
            let id = sides[pair.credit].tx.id;
            (Reverse(pair.confidence_pct), pair.apart, id)
        });
        found.truncate(CHOICES_MAX);
        if found.is_empty() {
            continue;
        }
        taken[debit] = true;
        for pair in &found {
            taken[pair.credit] = true;
        }
        let ids = |pair: &Candidate| (sides[pair.debit].tx.id, sides[pair.credit].tx.id);
        asked.push((
            sides[debit].tx.booked_on,
            Question::Pair {
                ambiguous: found.len() > 1,
                none: found.iter().map(ids).collect(),
                choices: found
                    .iter()
                    .map(|pair| Choice {
                        pairs: vec![ids(pair)],
                        confidence_pct: pair.confidence_pct,
                        apart: pair.apart,
                        signals: pair.signals,
                    })
                    .collect(),
            },
        ));
    }
    asked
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
        Question::OwnAccount { debits, .. } | Question::CardPayment { debits, .. } => {
            debits.first().copied()
        }
    }
}

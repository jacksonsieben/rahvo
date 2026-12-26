//! Purchases paid in instalments (spec 07, "Instalments").
//!
//! A bank shows them in one of two shapes: a line for each instalment ("LOJA
//! 03/06"), or one line for the whole purchase, which the user splits. Either
//! way a plan only says which transaction it is about; its instalments are
//! worked out here every time.

pub mod interest;

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Datelike, Days, Months, NaiveDate};
use uuid::Uuid;

use crate::{
    card::{Calendar, Line, LineKind, ToCome, month_of},
    transfer::words::words,
};
use interest::{Charge, Expected, Interest, Of};

pub const COUNT_MIN: u32 = 2;
pub const COUNT_MAX: u32 = 99;
/// How many statements after the one of the purchase may be the first to bill
/// an instalment.
const FIRST_LATER: u32 = 2;

/// What the user said of a purchase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub id: Uuid,
    /// The whole purchase, or any of the lines when the bank writes one for each
    /// instalment.
    pub transaction: Uuid,
    /// `None`: the bank writes a line for each.
    pub split: Option<Split>,
    /// The month of the statement it ends at: paid off early, or refunded.
    pub ended: Option<NaiveDate>,
    /// What the user corrected, by the number of the instalment.
    pub corrections: BTreeMap<u32, Correction>,
}

/// What the user says of one instalment of a split. What isn't said is worked
/// out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Correction {
    /// The part of the purchase it pays.
    pub capital_minor: Option<i64>,
    /// The bank's line of its interest.
    pub interest: Option<Uuid>,
    /// The bank's line of the tax on that interest.
    pub tax: Option<Uuid>,
}

impl Correction {
    fn line(&self, charge: Charge) -> Option<Uuid> {
        match charge {
            Charge::Interest => self.interest,
            Charge::Tax => self.tax,
        }
    }
}

/// How a whole purchase is spread over the statements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split {
    pub count: u32,
    /// What the instalments pay off. In equal parts, what is paid in the end:
    /// more than the purchase when they have interest inside. With `interest`,
    /// what the purchase cost.
    pub total_minor: i64,
    /// The month of the first statement that bills one.
    pub first: NaiveDate,
    /// `None`: equal parts. Otherwise every month asks for the same, with this
    /// inside.
    pub interest: Option<Interest>,
}

/// Money out of a card: what may be paid in instalments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Purchase {
    pub id: Uuid,
    /// The day it was bought.
    pub on: NaiveDate,
    pub booked_on: NaiveDate,
    /// Negative, as it is on the card.
    pub amount_minor: i64,
    pub description: String,
    pub counterparty: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// The bank's line of it isn't here: it came before the history starts.
    Unseen,
    Billed,
    /// On the statement that is still open.
    Open,
    /// Committed.
    ToCome,
    /// The plan ended before it.
    Dropped,
}

impl State {
    /// Whether it still has to be paid.
    pub fn is_ahead(self) -> bool {
        matches!(self, Self::Open | Self::ToCome)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instalment {
    /// From 1.
    pub number: u32,
    /// The month of the statement that bills it.
    pub month: NaiveDate,
    /// The day it counts on: the closing date of that statement, or the day of
    /// the bank's line.
    pub on: NaiveDate,
    /// Above zero. The one a plan ends at has all that was left.
    pub amount_minor: i64,
    pub state: State,
    /// The bank's own line of it.
    pub transaction: Option<Uuid>,
    /// What it takes off the purchase: all of it but the charges.
    pub capital_minor: i64,
    /// The user said what its capital is.
    pub by_hand: bool,
    /// What the bank charges in it, when the payment is fixed.
    pub charges: Option<Charges>,
}

impl Instalment {
    /// The interest and the tax inside it that the bank has written no line of.
    fn uncharged_minor(&self) -> i64 {
        self.charges.map_or(0, |all| {
            [all.interest, all.tax]
                .iter()
                .filter(|one| one.transaction.is_none())
                .map(|one| one.amount_minor)
                .sum()
        })
    }
}

/// The interest inside an instalment, and the tax on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Charges {
    pub interest: Charged,
    pub tax: Charged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Charged {
    pub amount_minor: i64,
    /// The bank's line of it, whose amount it then is. Without one it is worked
    /// out.
    pub transaction: Option<Uuid>,
    /// The user said which line it is.
    pub by_hand: bool,
}

/// A plan with its instalments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worked {
    /// `None` until the user says it is one.
    pub plan: Option<Uuid>,
    /// The whole purchase, or the newest line seen.
    pub transaction: Uuid,
    pub name: String,
    /// The purchase as the bank booked it, when it is one line.
    pub purchase_minor: Option<i64>,
    pub total_minor: i64,
    /// Set when the payment is fixed, with this inside.
    pub interest: Option<Interest>,
    pub ended: Option<NaiveDate>,
    /// All of them, in order.
    pub instalments: Vec<Instalment>,
}

impl Worked {
    pub fn count(&self) -> u32 {
        u32::try_from(self.instalments.len()).unwrap_or(u32::MAX)
    }

    /// The transactions of the record it is made of.
    pub fn transactions(&self) -> Vec<Uuid> {
        if self.purchase_minor.is_some() {
            return std::iter::once(self.transaction)
                .chain(self.charge_lines())
                .collect();
        }
        self.instalments
            .iter()
            .filter_map(|one| one.transaction)
            .collect()
    }

    /// The bank's lines of the interest and the tax inside its instalments.
    pub fn charge_lines(&self) -> impl Iterator<Item = Uuid> {
        self.instalments
            .iter()
            .filter_map(|one| one.charges)
            .flat_map(|charges| [charges.interest.transaction, charges.tax.transaction])
            .flatten()
    }

    /// Whether the user may say that instalment `number` has this capital: with
    /// the others they said, it can't pass what is paid off, and something has to
    /// have the rest.
    pub fn may_have(&self, number: u32, capital_minor: i64) -> bool {
        let billed = || {
            self.instalments
                .iter()
                .filter(|one| one.state != State::Dropped)
        };
        // The one it ends at has the rest, whatever it is.
        let end = self.ended.and(billed().next_back()).map(|one| one.number);
        if end == Some(number) || !billed().any(|one| one.number == number) {
            return false;
        }
        let whole: i64 = billed().map(|one| one.capital_minor).sum();
        let others = || billed().filter(|one| one.number != number);
        let said: i64 = others()
            .filter(|one| one.by_hand)
            .map(|one| one.capital_minor)
            .sum();
        let rest = whole - said - capital_minor;
        capital_minor >= 0 && (rest == 0 || (rest > 0 && others().any(|one| !one.by_hand)))
    }

    /// What is still to be paid.
    pub fn ahead(&self) -> impl Iterator<Item = &Instalment> {
        self.instalments.iter().filter(|one| one.state.is_ahead())
    }
}

/// An id for an instalment that has no transaction of its own; the same every
/// time.
pub fn key(plan: Uuid, number: u32) -> Uuid {
    Uuid::from_u128(plan.as_u128() ^ u128::from(number))
}

/// The instalments of one card.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Instalments {
    pub plans: Vec<Worked>,
    /// Lines that look like instalments, to ask about.
    pub found: Vec<Worked>,
    /// The ones the user said are not.
    pub declined: Vec<Worked>,
}

impl Instalments {
    /// `declined` has one transaction of each that was said to be no instalment.
    pub fn of(
        plans: &[Plan],
        declined: &HashSet<Uuid>,
        purchases: &[Purchase],
        calendar: &Calendar,
        today: NaiveDate,
    ) -> Self {
        let mut all = Self::default();
        let by_id: HashMap<Uuid, &Purchase> = purchases.iter().map(|one| (one.id, one)).collect();
        let split: HashSet<Uuid> = plans
            .iter()
            .filter(|plan| plan.split.is_some())
            .map(|plan| plan.transaction)
            .collect();
        let charged = charged(plans, &by_id, calendar, today);
        let charges: HashSet<Uuid> = charged.values().map(|(line, _)| line.id).collect();
        let mut lines: Vec<Written> = purchases
            .iter()
            .filter(|one| !split.contains(&one.id) && !charges.contains(&one.id))
            .filter_map(Written::of)
            .collect();
        lines.sort_by_key(|line| (line.purchase.booked_on, line.purchase.id));

        for plan in plans {
            let Some(purchase) = by_id.get(&plan.transaction) else {
                continue;
            };
            if let Some(how) = plan.split {
                all.plans
                    .push(split_up(purchase, plan, how, &charged, calendar, today));
            } else if let Some(at) = lines
                .iter()
                .position(|line| line.purchase.id == plan.transaction)
            {
                let same = take_same(&mut lines, at);
                all.plans.push(Worked {
                    plan: Some(plan.id),
                    ..from_lines(&same, plan.ended, calendar, today)
                });
            }
        }
        while !lines.is_empty() {
            let same = take_same(&mut lines, 0);
            let worked = from_lines(&same, None, calendar, today);
            if same.iter().any(|one| declined.contains(&one.purchase.id)) {
                all.declined.push(worked);
            } else if worth_asking(&same, &worked, today) {
                all.found.push(worked);
            }
        }
        all
    }

    /// The plan and the instalment each of the bank's own lines is.
    pub fn of_line(&self) -> HashMap<Uuid, (Uuid, u32)> {
        let lines = |worked: &Worked| {
            let plan = worked.plan;
            let numbered = |one: &Instalment| Some((one.transaction?, (plan?, one.number)));
            worked
                .instalments
                .iter()
                .filter_map(numbered)
                .collect::<Vec<_>>()
        };
        self.plans.iter().flat_map(lines).collect()
    }

    /// What the statements bill: `lines` with each purchase the user split, and
    /// the bank's lines of its interest, replaced by its instalments, on the
    /// closing dates of their statements.
    pub fn billed(&self, lines: &[Line]) -> Vec<Line> {
        let split: HashSet<Uuid> = self.splits().flat_map(Worked::transactions).collect();
        let numbered = self.of_line();
        let own = self.plans.iter().flat_map(|worked| &worked.instalments);
        let booked: HashMap<Uuid, NaiveDate> = own
            .filter_map(|one| Some((one.transaction?, one.on)))
            .collect();
        let mut billed: Vec<Line> = lines
            .iter()
            .filter(|line| !split.contains(&line.id))
            .cloned()
            .map(|mut line| {
                if let Some(&(plan, number)) = numbered.get(&line.id) {
                    line.kind = LineKind::Instalment { plan, number };
                    line.on = booked.get(&line.id).copied().unwrap_or(line.on);
                }
                line
            })
            .collect();
        for worked in self.splits() {
            let Some(plan) = worked.plan else { continue };
            let lines = worked.instalments.iter();
            billed.extend(
                lines
                    .filter(|one| one.state != State::Dropped)
                    .map(|one| Line {
                        id: worked.transaction,
                        on: one.on,
                        amount_minor: -one.amount_minor,
                        kind: LineKind::Instalment {
                            plan,
                            number: one.number,
                        },
                    }),
            );
        }
        billed.sort_by_key(|line| line.on);
        billed
    }

    /// What is not billed yet, and the charges that no line has.
    pub fn to_come(&self) -> ToCome {
        let mut all = ToCome::default();
        for worked in &self.plans {
            for one in &worked.instalments {
                match one.state {
                    State::Open => all.open_charges_minor += one.uncharged_minor(),
                    State::Billed => all.billed_charges_minor += one.uncharged_minor(),
                    State::Unseen | State::ToCome | State::Dropped => {}
                }
            }
            for one in worked.ahead() {
                let sum = match (worked.purchase_minor, one.state) {
                    (None, _) => &mut all.each_minor,
                    (Some(_), State::Open) => &mut all.open_minor,
                    (Some(_), _) => &mut all.whole_minor,
                };
                *sum += one.capital_minor;
            }
        }
        all
    }

    /// The plans of purchases booked as one line.
    pub fn splits(&self) -> impl Iterator<Item = &Worked> {
        self.plans
            .iter()
            .filter(|worked| worked.purchase_minor.is_some())
    }
}

/// The months of the statements that may bill the first instalment of what was
/// bought on `on`.
pub fn first_months(calendar: &Calendar, on: NaiveDate) -> Vec<NaiveDate> {
    let own = calendar.month_on(on);
    (0..=FIRST_LATER)
        .map(|later| own + Months::new(later))
        .collect()
}

/// What each instalment is: the first has the rounding difference, as issuers do
/// it.
fn shares(total_minor: i64, count: u32) -> impl Iterator<Item = i64> {
    let each = total_minor / i64::from(count);
    let first = total_minor - each * i64::from(count - 1);
    std::iter::once(first).chain(std::iter::repeat_n(each, count as usize - 1))
}

/// The bank's line of each charge, and whether the user said so.
type ChargeLines<'a> = HashMap<Of, (&'a Purchase, bool)>;

/// The bank's lines of what it charges in the instalments of a fixed payment: the
/// ones the user said, then the ones that are found.
fn charged<'a>(
    plans: &[Plan],
    purchases: &HashMap<Uuid, &'a Purchase>,
    calendar: &Calendar,
    today: NaiveDate,
) -> ChargeLines<'a> {
    // What is in a plan of its own is no charge.
    let mut taken: HashSet<Uuid> = plans.iter().map(|plan| plan.transaction).collect();
    let fixed: Vec<(&Plan, Split, &Purchase)> = plans
        .iter()
        .filter_map(|plan| {
            let split = plan.split.filter(|split| split.interest.is_some())?;
            Some((plan, split, *purchases.get(&plan.transaction)?))
        })
        .collect();
    let mut lines = ChargeLines::new();
    for (plan, _, _) in &fixed {
        for (number, said) in &plan.corrections {
            for charge in [Charge::Interest, Charge::Tax] {
                let line = said.line(charge).and_then(|id| purchases.get(&id));
                if let Some(line) = line.filter(|line| taken.insert(line.id)) {
                    lines.insert((plan.id, *number, charge), (*line, true));
                }
            }
        }
    }
    // What each should be, to tell the bank's lines by.
    let mut expected = Vec::new();
    for (plan, split, purchase) in fixed {
        let worked = split_up(purchase, plan, split, &lines, calendar, today);
        for one in &worked.instalments {
            let Some(charges) = one.charges else { continue };
            for (charge, charged) in [
                (Charge::Interest, charges.interest),
                (Charge::Tax, charges.tax),
            ] {
                if charged.transaction.is_none() {
                    expected.push(Expected {
                        of: (plan.id, one.number, charge),
                        month: one.month,
                        amount_minor: charged.amount_minor,
                    });
                }
            }
        }
    }
    let found = interest::lines_of(&expected, purchases.values().copied(), &taken, |on| {
        calendar.month_on(on)
    });
    lines.extend(found.into_iter().map(|(of, line)| (of, (line, false))));
    lines
}

fn split_up(
    purchase: &Purchase,
    plan: &Plan,
    split: Split,
    charged: &ChargeLines,
    calendar: &Calendar,
    today: NaiveDate,
) -> Worked {
    let open = calendar.month_on(today);
    let billed_in = |number: u32| split.first + Months::new(number - 1);
    let end = plan
        .ended
        .and_then(|ended| (1..=split.count).find(|number| ended <= billed_in(*number)));
    let last = end.unwrap_or(split.count);
    // The one it ends at has the rest, whatever was said of it before.
    let said = |number: u32| {
        plan.corrections
            .get(&number)
            .and_then(|said| said.capital_minor)
            .filter(|_| number <= last && end != Some(number))
    };
    // The last one that the user didn't set has what the others leave.
    let has_the_rest = (1..=last).rev().find(|number| said(*number).is_none());
    let mut said_later: i64 = (1..=last).filter_map(said).sum();
    let payment = split
        .interest
        .map(|interest| interest.payment(split.total_minor, split.count));

    let mut left = split.total_minor;
    let mut instalments = Vec::new();
    for (number, share) in (1..=split.count).zip(shares(split.total_minor, split.count)) {
        let month = billed_in(number);
        let state = if number > last {
            State::Dropped
        } else if month < open {
            State::Billed
        } else if month == open {
            State::Open
        } else {
            State::ToCome
        };
        let charges = split.interest.filter(|_| number <= last).map(|interest| {
            let line = |charge| charged.get(&(plan.id, number, charge));
            let one = |charge, worked_out| match line(charge) {
                Some((line, by_hand)) => Charged {
                    amount_minor: -line.amount_minor,
                    transaction: Some(line.id),
                    by_hand: *by_hand,
                },
                None => Charged {
                    amount_minor: worked_out,
                    transaction: None,
                    by_hand: false,
                },
            };
            let charged = one(Charge::Interest, interest.on(left));
            Charges {
                interest: charged,
                tax: one(Charge::Tax, interest.tax_on(charged.amount_minor)),
            }
        });
        let charges_minor =
            charges.map_or(0, |all| all.interest.amount_minor + all.tax.amount_minor);
        let by_hand = said(number);
        said_later -= by_hand.unwrap_or(0);
        let room = left - said_later;
        let capital_minor = match by_hand {
            _ if number > last => 0,
            Some(capital) => capital.min(left),
            None if has_the_rest == Some(number) => room,
            None => payment
                .map_or(share, |payment| payment - charges_minor)
                .min(room),
        };
        let capital_minor = capital_minor.max(0);
        left -= capital_minor;
        instalments.push(Instalment {
            number,
            month,
            on: calendar.closes_on(month),
            amount_minor: capital_minor + charges_minor,
            state,
            transaction: None,
            capital_minor,
            by_hand: by_hand.is_some(),
            charges,
        });
    }
    Worked {
        plan: Some(plan.id),
        transaction: purchase.id,
        name: purchase
            .counterparty
            .clone()
            .unwrap_or_else(|| purchase.description.clone()),
        purchase_minor: Some(-purchase.amount_minor),
        total_minor: instalments.iter().map(|one| one.amount_minor).sum(),
        interest: split.interest,
        ended: plan.ended,
        instalments,
    }
}

/// The lines of one purchase, each with its own number, worked out. There is at
/// least one.
fn from_lines(
    lines: &[Written],
    ended: Option<NaiveDate>,
    calendar: &Calendar,
    today: NaiveDate,
) -> Worked {
    let last = lines
        .iter()
        .max_by_key(|line| line.number)
        .expect("a purchase has a line");
    let usual = -last.purchase.amount_minor;
    let instalments: Vec<Instalment> = (1..=last.count)
        .map(|number| {
            let seen = lines.iter().find(|line| line.number == number);
            let on = match seen {
                Some(line) => line.purchase.booked_on,
                None => months_after(
                    last.purchase.booked_on,
                    i64::from(number) - i64::from(last.number),
                ),
            };
            let month = calendar.month_on(on);
            let amount_minor = seen.map_or(usual, |line| -line.purchase.amount_minor);
            Instalment {
                number,
                month,
                on,
                amount_minor,
                capital_minor: amount_minor,
                by_hand: false,
                charges: None,
                state: if seen.is_some() {
                    State::Billed
                } else if number < last.number {
                    State::Unseen
                } else if ended.is_some_and(|ended| ended <= month) {
                    State::Dropped
                } else {
                    State::ToCome
                },
                transaction: seen.map(|line| line.purchase.id),
            }
        })
        .collect();
    debug_assert!(last.purchase.booked_on <= today);
    Worked {
        plan: None,
        transaction: last.purchase.id,
        name: last.name.clone(),
        purchase_minor: None,
        total_minor: instalments.iter().map(|one| one.amount_minor).sum(),
        interest: None,
        ended,
        instalments,
    }
}

fn months_after(day: NaiveDate, months: i64) -> NaiveDate {
    let by = Months::new(u32::try_from(months.unsigned_abs()).unwrap_or(0));
    if months < 0 { day - by } else { day + by }
}

/* -------------------------------------------------- what the bank writes */

/// A line that says which instalment it is.
#[derive(Debug, Clone)]
struct Written<'a> {
    purchase: &'a Purchase,
    number: u32,
    count: u32,
    /// Who it is from, as it is shown and as it is compared.
    name: String,
    said: Vec<String>,
}

impl<'a> Written<'a> {
    fn of(purchase: &'a Purchase) -> Option<Self> {
        let who = purchase.counterparty.as_deref().unwrap_or_default();
        let what = purchase.description.as_str();
        let tail = tail(what).or_else(|| tail(who))?;
        let without = |text: &str| tail_of(text).trim().to_owned();
        let (who, what) = (without(who), without(what));
        Some(Self {
            purchase,
            number: tail.number,
            count: tail.count,
            said: [words(&who), words(&what)].concat(),
            name: [who, what]
                .into_iter()
                .find(|text| !text.is_empty())
                .unwrap_or_else(|| purchase.description.clone()),
        })
    }

    /// The month the first one was in, if one came each month.
    fn began(&self) -> NaiveDate {
        month_of(self.purchase.booked_on) - Months::new(self.number - 1)
    }

    fn is_same_purchase(&self, other: &Self) -> bool {
        let apart = (self.began() - other.began()).num_days().abs();
        self.count == other.count
            // One booked a few days early or late is in another month.
            && apart <= 31
            // The first one has the rounding difference.
            && self.purchase.amount_minor.abs_diff(other.purchase.amount_minor)
                < u64::from(self.count)
            && self.said == other.said
    }

    /// Whether what was read as "3 of 6" may be a date: "LOJA 05/12".
    fn may_be_a_date(&self) -> bool {
        let booked = self.purchase.booked_on;
        let about = |day: NaiveDate| {
            (day.day() == self.number && day.month() == self.count)
                || (day.month() == self.number && u32::try_from(day.year() % 100) == Ok(self.count))
        };
        (0..=DATE_DAYS_BEFORE).any(|back| about(booked - Days::new(back)))
    }
}

/// How long before its booking a line may say it was bought.
const DATE_DAYS_BEFORE: u64 = 7;

/// Takes the line at `at` out, with the others of the same purchase: at most one
/// of each number, the closest in amount.
fn take_same<'a>(lines: &mut Vec<Written<'a>>, at: usize) -> Vec<Written<'a>> {
    let first = lines.remove(at);
    let mut same = vec![first];
    let mut others: Vec<usize> = (0..lines.len())
        .filter(|other| lines[*other].is_same_purchase(&same[0]))
        .collect();
    others.sort_by_key(|other| {
        let line = &lines[*other];
        let off = line
            .purchase
            .amount_minor
            .abs_diff(same[0].purchase.amount_minor);
        (off, *other)
    });
    let mut taken = Vec::new();
    for other in others {
        if same.iter().all(|one| one.number != lines[other].number) {
            same.push(lines[other].clone());
            taken.push(other);
        }
    }
    taken.sort_unstable();
    for other in taken.into_iter().rev() {
        lines.remove(other);
    }
    same
}

/// Not when all of it was paid already, nor when it may be only a date.
fn worth_asking(lines: &[Written], worked: &Worked, today: NaiveDate) -> bool {
    let ahead = worked.ahead().any(|one| one.on >= today - Days::new(31));
    ahead && !(lines.len() == 1 && lines[0].may_be_a_date())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Tail<'a> {
    /// What comes before it.
    before: &'a str,
    number: u32,
    count: u32,
}

/// The text without its "03/06".
fn tail_of(text: &str) -> &str {
    tail(text).map_or(text, |tail| tail.before)
}

/// Reads "LOJA 03/06", "LOJA PARC 03/06", "LOJA (3/6)" and "LOJA parcela 3 de 6".
fn tail(text: &str) -> Option<Tail<'_>> {
    const CALLED: &[&str] = &[
        "parc",
        "parcela",
        "prest",
        "prestacao",
        "prestação",
        "instalment",
        "installment",
    ];
    let end = text.trim_end_matches(|c: char| c.is_whitespace() || ")].".contains(c));
    let (rest, count) = last_number(end)?;
    let rest = rest.trim_end();
    let rest = match rest.strip_suffix('/') {
        Some(rest) => rest,
        None => {
            let (rest, word) = last_word(rest);
            matches!(word.to_lowercase().as_str(), "de" | "of").then_some(rest)?
        }
    };
    let (before, number) = last_number(rest.trim_end())?;
    // Part of a longer number or date: "2026/03/06", "10.03/06".
    if before.ends_with(|c: char| c.is_ascii_digit() || "/-.,:".contains(c)) {
        return None;
    }
    if !(COUNT_MIN..=COUNT_MAX).contains(&count) || !(1..=count).contains(&number) {
        return None;
    }
    let bare = |text: &'_ str| -> usize {
        text.trim_end_matches(|c: char| c.is_whitespace() || "([-*:.".contains(c))
            .len()
    };
    let mut before = &before[..bare(before)];
    let (without, word) = last_word(before);
    if CALLED.contains(&word.to_lowercase().as_str()) {
        before = &without[..bare(without)];
    }
    Some(Tail {
        before,
        number,
        count,
    })
}

/// The one or two digits a text ends with, and what is before them.
fn last_number(text: &str) -> Option<(&str, u32)> {
    let before = text.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &text[before.len()..];
    if !(1..=2).contains(&digits.len()) {
        return None;
    }
    Some((before, digits.parse().ok()?))
}

/// The letters a text ends with, and what is before them.
fn last_word(text: &str) -> (&str, &str) {
    let before = text.trim_end_matches(char::is_alphabetic);
    text.split_at(before.len())
}

#[cfg(test)]
#[path = "instalment_tests.rs"]
mod tests;

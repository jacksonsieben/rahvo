//! A credit card's statements (spec 07, "The statement"). Nothing here is
//! stored: a statement is worked out from the card's transactions and the days
//! it closes on.

use std::collections::{BTreeMap, HashSet};

use chrono::{Datelike, Days, Months, NaiveDate};
use uuid::Uuid;

use crate::flow::Flow;

/// The day of the month a card closes on, and the one its statement is due.
/// A short month uses its last day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terms {
    pub closing_day: u32,
    pub due_day: u32,
}

/// The closing dates the user moved, each under the month of the usual one
/// (its 1st day).
pub type Moves = BTreeMap<NaiveDate, NaiveDate>;

/// What a statement is made of. Usually a whole transaction of the card, but a
/// line has its own day and amount: a purchase in instalments is billed as one
/// line on each statement, never whole on one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The transaction it comes from.
    pub id: Uuid,
    /// The day it was bought, or the money came in.
    pub on: NaiveDate,
    /// Negative is a purchase.
    pub amount_minor: i64,
    pub kind: LineKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// Money out: a purchase, a fee, interest, a cash advance.
    Purchase,
    /// Money in that pays nothing: it lowers the statement it falls in.
    Refund,
    /// Money in from another account of the user's: it pays the statement
    /// closed before it.
    Payment,
    /// What a statement bills of a purchase paid in instalments.
    Instalment { plan: Uuid, number: u32 },
}

impl LineKind {
    pub fn of(flow: Flow, amount_minor: i64) -> Self {
        if amount_minor < 0 {
            Self::Purchase
        } else if flow.is_internal() {
            Self::Payment
        } else {
            Self::Refund
        }
    }
}

/// Where a statement stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// It hasn't closed yet.
    Open,
    /// Closed, with nothing paid and its day still to come.
    Due,
    PartlyPaid,
    Paid,
    /// Its day passed with nothing paid.
    Overdue,
}

/// What was bought between two closing dates, and what of it was paid. Amounts
/// are what is owed: above zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    /// The month it usually closes in, by its 1st day: what it is called.
    pub month: NaiveDate,
    pub from: NaiveDate,
    /// Its last day: what is bought on it is still on this statement.
    pub closes_on: NaiveDate,
    /// The same unless the user moved it.
    pub usually_closes_on: NaiveDate,
    pub due_on: NaiveDate,
    /// The purchases, instalments and refunds on it, in the order they were given.
    pub lines: Vec<Line>,
    pub purchases: usize,
    pub purchases_minor: i64,
    pub instalments: usize,
    pub instalments_minor: i64,
    pub refunds_minor: i64,
    /// Left unpaid from the statement before, or below zero when that one was
    /// paid more than it asked for.
    pub carried_minor: i64,
    pub total_minor: i64,
    /// What came in between this closing date and the next one.
    pub payments: Vec<Line>,
    pub paid_minor: i64,
    pub status: Status,
}

impl Statement {
    pub fn left_minor(&self) -> i64 {
        self.total_minor - self.paid_minor
    }

    /// Closed, and still asking for money.
    pub fn is_unpaid(&self) -> bool {
        !matches!(self.status, Status::Open | Status::Paid)
    }

    /// Paid in part, with its day gone: the rest goes on at interest.
    pub fn rolls_over(&self, today: NaiveDate) -> bool {
        self.status == Status::PartlyPaid && today > self.due_on
    }
}

/// The first day of the month `day` is in.
pub fn month_of(day: NaiveDate) -> NaiveDate {
    day - Days::new(u64::from(day.day0()))
}

/// This day of the month, or its last one when the month is shorter.
fn day_in(month: NaiveDate, day: u32) -> NaiveDate {
    let last = month + Months::new(1) - Days::new(1);
    last.with_day(day).unwrap_or(last)
}

impl Terms {
    pub fn usual_closing(&self, month: NaiveDate) -> NaiveDate {
        day_in(month, self.closing_day)
    }

    /// The first due day after the closing date.
    fn due_after(&self, usual: NaiveDate, closes_on: NaiveDate) -> NaiveDate {
        let month = month_of(usual);
        (0..)
            .map(|later| day_in(month + Months::new(later), self.due_day))
            .find(|due| *due > usual && *due > closes_on)
            .unwrap_or(closes_on)
    }

    /// When each month from `first` on closes, moved ones included. A move that
    /// no longer fits between its neighbours, because the closing day changed
    /// since, is left out.
    fn closings(&self, moves: &Moves, first: NaiveDate) -> impl Iterator<Item = Closing> {
        let mut last = self.usual_closing(first - Months::new(1));
        (0..).map(move |later| {
            let month = first + Months::new(later);
            let usual = self.usual_closing(month);
            let next = self.usual_closing(month + Months::new(1));
            let on = moves
                .get(&month)
                .copied()
                .filter(|on| last < *on && *on < next)
                .unwrap_or(usual);
            last = on;
            Closing { month, usual, on }
        })
    }

    /// Whether the statement of `month` may close on `on`: after the one before
    /// it and before the one after it.
    pub fn may_close(&self, moves: &Moves, month: NaiveDate, on: NaiveDate) -> bool {
        let around: Vec<Closing> = self
            .closings(moves, month - Months::new(1))
            .take(3)
            .collect();
        around[0].on < on && on < around[2].on && on < around[2].usual
    }
}

struct Closing {
    month: NaiveDate,
    usual: NaiveDate,
    on: NaiveDate,
}

/// When a card closes, as far as the user said. Without its days, a statement is
/// a calendar month.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Calendar {
    pub terms: Option<Terms>,
    pub moves: Moves,
}

impl Calendar {
    /// The day the statement of `month` closes on.
    pub fn closes_on(&self, month: NaiveDate) -> NaiveDate {
        self.terms
            .and_then(|terms| {
                terms
                    .closings(&self.moves, month - Months::new(1))
                    .nth(1)
                    .map(|closing| closing.on)
            })
            .unwrap_or_else(|| day_in(month, 31))
    }

    /// The month of the statement that has what was bought on `day`.
    pub fn month_on(&self, day: NaiveDate) -> NaiveDate {
        let own = month_of(day);
        self.terms
            .and_then(|terms| {
                terms
                    .closings(&self.moves, own - Months::new(2))
                    .skip(1)
                    .find(|closing| closing.on >= day)
                    .map(|closing| closing.month)
            })
            .unwrap_or(own)
    }
}

/// The statements from the one with the first transaction to the open one,
/// oldest first. Without a transaction there is only the open one.
pub fn statements(terms: Terms, moves: &Moves, lines: &[Line], today: NaiveDate) -> Vec<Statement> {
    let first = lines.iter().map(|line| line.on).min().unwrap_or(today);
    let first = first.min(today);
    let mut closings = Vec::new();
    for closing in terms.closings(moves, month_of(first) - Months::new(2)) {
        let done = closing.on >= today;
        closings.push(closing);
        if done {
            break;
        }
    }

    let mut statements: Vec<Statement> = Vec::new();
    for pair in closings.windows(2) {
        let [before, closing] = pair else { continue };
        if closing.on < first {
            continue;
        }
        let within = |line: &&Line| before.on < line.on && line.on <= closing.on;
        // What comes in while this one runs pays the one before it.
        if let Some(paid) = statements.last_mut() {
            for line in lines.iter().filter(within) {
                if line.kind == LineKind::Payment {
                    paid.payments.push(line.clone());
                    paid.paid_minor += line.amount_minor;
                }
            }
            paid.status = status(paid, today);
        }
        let is_open = closing.on >= today;
        let carried_minor = carried(&statements, is_open, today);
        let mut statement = Statement {
            month: closing.month,
            from: before.on + Days::new(1),
            closes_on: closing.on,
            usually_closes_on: closing.usual,
            due_on: terms.due_after(closing.usual, closing.on),
            lines: Vec::new(),
            purchases: 0,
            purchases_minor: 0,
            instalments: 0,
            instalments_minor: 0,
            refunds_minor: 0,
            carried_minor,
            total_minor: 0,
            payments: Vec::new(),
            paid_minor: 0,
            status: Status::Open,
        };
        for line in lines.iter().filter(within) {
            match line.kind {
                LineKind::Purchase => {
                    statement.purchases += 1;
                    statement.purchases_minor -= line.amount_minor;
                }
                LineKind::Instalment { .. } => {
                    statement.instalments += 1;
                    statement.instalments_minor -= line.amount_minor;
                }
                LineKind::Refund => statement.refunds_minor += line.amount_minor,
                LineKind::Payment => continue,
            }
            statement.lines.push(line.clone());
        }
        statement.total_minor = statement.purchases_minor + statement.instalments_minor
            - statement.refunds_minor
            + statement.carried_minor;
        statement.status = status(&statement, today);
        statements.push(statement);
    }
    statements
}

/// What the last of `before` leaves to the statement after it.
fn carried(before: &[Statement], into_open: bool, today: NaiveDate) -> i64 {
    let Some(last) = before.last() else { return 0 };
    let left = last.left_minor();
    // The history may start halfway through the first statement, so paying it
    // in full looks like paying too much.
    if left < 0 && before.len() == 1 {
        return 0;
    }
    // Until its day comes it may still be paid.
    if left > 0 && into_open && today <= last.due_on {
        return 0;
    }
    left
}

fn status(statement: &Statement, today: NaiveDate) -> Status {
    if today <= statement.closes_on {
        Status::Open
    } else if statement.left_minor() <= 0 {
        Status::Paid
    } else if statement.paid_minor > 0 {
        Status::PartlyPaid
    } else if today <= statement.due_on {
        Status::Due
    } else {
        Status::Overdue
    }
}

/// The statement to look at first: the last closed one until it is paid, then
/// the open one.
pub fn in_focus(statements: &[Statement]) -> Option<&Statement> {
    last_closed(statements)
        .filter(|statement| statement.is_unpaid())
        .or(statements.last())
}

/// What is owed on a card, and when it is asked for. Above zero is owed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owed {
    /// All that is left to pay, the instalments to come included.
    pub total_minor: i64,
    /// Left of the last closed statement.
    pub closed_minor: i64,
    /// On the open statement so far.
    pub open_minor: i64,
    /// The instalments of the statements after it.
    pub to_come_minor: i64,
}

/// What the instalments not billed yet pay of their purchases, by how the bank
/// writes them. The interest of the ones to come isn't owed yet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ToCome {
    /// On the open statement, of purchases booked whole.
    pub open_minor: i64,
    /// On the ones after it, of purchases booked whole.
    pub whole_minor: i64,
    /// Of purchases with a line for each instalment.
    pub each_minor: i64,
    /// Interest and tax with no line of their own, in the instalments of the open
    /// statement.
    pub open_charges_minor: i64,
    /// The same, in the ones already billed.
    pub billed_charges_minor: i64,
}

/// What is owed on a card whose balance is `balance_minor` (below zero is owed).
///
/// A balance worked out from the card's own lines has the purchases booked whole
/// and lacks the instalments that have no line yet. A bank's may have either or
/// neither: some count only what they have billed, so a card with instalments to
/// come says that nothing is owed. What the balance has beyond the statements
/// tells which it is, and what it lacks is added.
///
/// No balance has the interest inside an instalment before there is a line of it.
/// What a bank has billed is in its balance, whatever the line says.
pub fn owed(
    balance_minor: i64,
    from_bank: bool,
    statements: &[Statement],
    to_come: ToCome,
    today: NaiveDate,
) -> Owed {
    let whole = to_come.open_minor + to_come.whole_minor;
    let each = to_come.each_minor;
    let closed = last_closed(statements).filter(|last| last.is_unpaid());
    let closed_minor = closed.map_or(0, Statement::left_minor);
    let open = statements.last().filter(|one| one.status == Status::Open);
    // Past its day, what the closed one lacks is on the open one too.
    let carried = closed.is_some_and(|last| today > last.due_on);
    let open_minor = open.map_or(0, Statement::left_minor) - if carried { closed_minor } else { 0 };
    let counted = if from_bank && !statements.is_empty() {
        let instalments = to_come.open_minor + to_come.open_charges_minor;
        let beyond = -balance_minor - closed_minor - (open_minor - instalments);
        [0, whole, each, whole + each]
            .into_iter()
            .min_by_key(|counted| (beyond - counted).abs())
            .unwrap_or(0)
    } else {
        whole
    };
    let charges = to_come.open_charges_minor
        + if from_bank {
            0
        } else {
            to_come.billed_charges_minor
        };
    Owed {
        total_minor: whole + each - counted - balance_minor + charges,
        closed_minor,
        open_minor,
        to_come_minor: to_come.whole_minor + each,
    }
}

pub fn last_closed(statements: &[Statement]) -> Option<&Statement> {
    statements
        .iter()
        .rev()
        .find(|statement| statement.status != Status::Open)
}

/// The statement whose total a balance reported as of `on` is: the last one
/// closed by then. The bank may close a few days before Rahvo thinks.
pub fn reported_on(statements: &[Statement], on: NaiveDate) -> Option<&Statement> {
    const BANK_EARLIER_DAYS: u64 = 3;
    let until = on + Days::new(BANK_EARLIER_DAYS);
    statements
        .iter()
        .rev()
        .find(|statement| statement.status != Status::Open && statement.closes_on <= until)
}

/// The lines that one version of a statement has and the other doesn't.
pub fn only_in<'a>(this: &'a Statement, other: &Statement) -> Vec<&'a Line> {
    let there: HashSet<Uuid> = other.lines.iter().map(|line| line.id).collect();
    this.lines
        .iter()
        .filter(|line| !there.contains(&line.id))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOLD: Terms = Terms {
        closing_day: 27,
        due_day: 10,
    };

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn line(n: u128, on: &str, amount_minor: i64, flow: Flow) -> Line {
        Line {
            id: Uuid::from_u128(n),
            on: day(on),
            amount_minor,
            kind: LineKind::of(flow, amount_minor),
        }
    }

    fn ids(lines: &[Line]) -> Vec<u128> {
        lines.iter().map(|line| line.id.as_u128()).collect()
    }

    /// Two statements of purchases, the first of them paid.
    fn december() -> Vec<Line> {
        vec![
            line(1, "2026-11-10", -30_000, Flow::Expense),
            line(2, "2026-11-27", -5_000, Flow::Expense),
            line(3, "2026-11-28", -20_000, Flow::Expense),
            line(4, "2026-12-08", 35_000, Flow::Transfer),
            line(5, "2026-12-12", 2_500, Flow::Expense),
            line(6, "2026-12-27", -10_000, Flow::Expense),
        ]
    }

    fn on(today: &str, lines: &[Line]) -> Vec<Statement> {
        statements(GOLD, &Moves::new(), lines, day(today))
    }

    fn billed(on: &str, amount_minor: i64, number: u32) -> Line {
        Line {
            kind: LineKind::Instalment {
                plan: Uuid::from_u128(9),
                number,
            },
            ..line(9, on, amount_minor, Flow::Expense)
        }
    }

    /// €600.00 in 6 from November: that one is paid, December's is on the open
    /// statement and four are to come.
    const SIX: ToCome = ToCome {
        open_minor: 10_000,
        whole_minor: 40_000,
        each_minor: 0,
        open_charges_minor: 0,
        billed_charges_minor: 0,
    };

    fn one_of_six_paid() -> Vec<Statement> {
        let lines = [
            billed("2026-11-27", -10_000, 1),
            line(1, "2026-12-08", 10_000, Flow::Transfer),
            billed("2026-12-27", -10_000, 2),
        ];
        on("2026-12-20", &lines)
    }

    #[test]
    fn a_bank_that_says_nothing_is_owed_leaves_the_instalments_out() {
        let owed = owed(0, true, &one_of_six_paid(), SIX, day("2026-12-20"));
        assert_eq!(
            owed,
            Owed {
                total_minor: 50_000,
                closed_minor: 0,
                open_minor: 10_000,
                to_come_minor: 40_000,
            }
        );
    }

    #[test]
    fn a_balance_with_the_whole_purchase_in_it_is_not_added_to() {
        let all = one_of_six_paid();
        let today = day("2026-12-20");
        // A coffee that Rahvo has not read yet changes nothing.
        for balance in [-50_000, -50_120] {
            let bank = owed(balance, true, &all, SIX, today);
            assert_eq!(bank.total_minor, -balance);
        }
        let by_hand = owed(-50_000, false, &all, SIX, today);
        assert_eq!(by_hand.total_minor, 50_000);
    }

    #[test]
    fn instalments_with_a_line_each_are_added_until_the_line_comes() {
        let to_come = ToCome {
            each_minor: 8_000,
            ..SIX
        };
        let all = one_of_six_paid();
        let today = day("2026-12-20");
        // The purchase booked whole is in the balance and these are not, ...
        for from_bank in [true, false] {
            let some = owed(-50_000, from_bank, &all, to_come, today);
            assert_eq!(some.total_minor, 58_000);
            assert_eq!(some.to_come_minor, 48_000);
        }
        // ... all of them are, or none is.
        assert_eq!(
            owed(-58_000, true, &all, to_come, today).total_minor,
            58_000
        );
        assert_eq!(owed(0, true, &all, to_come, today).total_minor, 58_000);
    }

    #[test]
    fn what_a_closed_statement_lacks_is_owed_once() {
        let lines = [
            line(1, "2026-11-10", -30_000, Flow::Expense),
            line(2, "2026-12-01", -5_000, Flow::Expense),
        ];
        // Until its day, and then on the open one too.
        for today in ["2026-12-05", "2026-12-15"] {
            let owed = owed(
                -35_000,
                true,
                &on(today, &lines),
                ToCome::default(),
                day(today),
            );
            assert_eq!(
                (owed.total_minor, owed.closed_minor, owed.open_minor),
                (35_000, 30_000, 5_000),
                "{today}"
            );
        }
    }

    #[test]
    fn without_statements_only_the_balance_is_known() {
        let today = day("2026-12-20");
        let owed = owed(-1_000, true, &[], ToCome::default(), today);
        assert_eq!((owed.total_minor, owed.open_minor), (1_000, 0));
    }

    #[test]
    fn a_statement_is_what_was_bought_between_two_closing_dates() {
        let all = on("2026-12-18", &december()[..5]);
        assert_eq!(all.len(), 2);
        let november = &all[0];
        assert_eq!(november.month, day("2026-11-01"));
        assert_eq!(november.from, day("2026-10-28"));
        assert_eq!(november.closes_on, day("2026-11-27"));
        assert_eq!(november.due_on, day("2026-12-10"));
        assert_eq!(ids(&november.lines), [1, 2]);
        assert_eq!(november.total_minor, 35_000);
        assert_eq!(ids(&november.payments), [4]);
        assert_eq!(november.status, Status::Paid);

        let december = &all[1];
        assert_eq!(december.status, Status::Open);
        assert_eq!(december.purchases, 1);
        assert_eq!(december.refunds_minor, 2_500);
        assert_eq!(december.carried_minor, 0);
        assert_eq!(december.total_minor, 17_500);
        assert_eq!(in_focus(&all), Some(december));
    }

    #[test]
    fn it_is_open_through_its_closing_date_and_then_due() {
        let lines = december();
        assert_eq!(on("2026-12-27", &lines)[1].status, Status::Open);
        let all = on("2026-12-28", &lines);
        assert_eq!(all[1].status, Status::Due);
        assert_eq!(all[1].total_minor, 27_500);
        assert_eq!(all[2].status, Status::Open);
        assert!(all[2].lines.is_empty());
        assert_eq!(in_focus(&all), Some(&all[1]), "until it is paid");
        assert_eq!(on("2027-01-10", &lines)[1].status, Status::Due);
        assert_eq!(on("2027-01-11", &lines)[1].status, Status::Overdue);
    }

    #[test]
    fn what_is_left_unpaid_goes_on_once_its_day_passed() {
        let mut lines = december();
        lines.push(line(7, "2027-01-08", 20_000, Flow::Transfer));
        let before = on("2027-01-09", &lines);
        assert_eq!(before[1].status, Status::PartlyPaid);
        assert!(!before[1].rolls_over(day("2027-01-09")));
        assert_eq!(before[2].total_minor, 0, "it may still be paid");

        let after = on("2027-01-11", &lines);
        assert!(after[1].rolls_over(day("2027-01-11")));
        assert_eq!(after[1].left_minor(), 7_500);
        assert_eq!(after[2].carried_minor, 7_500);
        assert_eq!(after[2].total_minor, 7_500);
        assert_eq!(after[2].purchases, 0, "the purchases already counted");

        // A second payment before the next closing date still pays this one.
        lines.push(line(8, "2027-01-20", 7_500, Flow::Transfer));
        let paid = on("2027-01-21", &lines);
        assert_eq!(paid[1].status, Status::Paid);
        assert_eq!(paid[2].total_minor, 0);
    }

    #[test]
    fn one_never_paid_is_all_on_the_next() {
        let all = on("2027-02-01", &december());
        assert_eq!(all[1].status, Status::Overdue);
        assert_eq!(all[2].carried_minor, 27_500);
        assert_eq!(all[2].status, Status::Due);
        assert_eq!(all[3].total_minor, 0);
    }

    #[test]
    fn paying_too_much_lowers_the_next_one() {
        let mut lines = december();
        lines.push(line(7, "2027-01-08", 30_000, Flow::Transfer));
        let all = on("2027-01-09", &lines);
        assert_eq!(all[1].status, Status::Paid);
        assert_eq!(all[2].carried_minor, -2_500);
        assert_eq!(all[2].total_minor, -2_500);
        // Nothing is owed, so there is nothing to pay.
        let later = on("2027-01-28", &lines);
        assert_eq!(later[2].status, Status::Paid);
    }

    #[test]
    fn a_history_that_starts_halfway_gives_no_credit() {
        // October's purchases are not all there, and neither is September's
        // statement, which the first payment is for.
        let lines = [
            line(1, "2026-10-08", 40_000, Flow::Transfer),
            line(2, "2026-10-20", -10_000, Flow::Expense),
            line(3, "2026-11-08", 45_000, Flow::Transfer),
        ];
        let all = on("2026-11-20", &lines);
        assert_eq!(ids(&all[0].payments), [3]);
        assert_eq!(all[0].status, Status::Paid);
        assert_eq!(all[1].total_minor, 0);
    }

    #[test]
    fn a_purchase_may_be_billed_a_part_at_a_time() {
        // One purchase of 600.00, a third of it on each statement.
        let bill = |on: &str| line(1, on, -20_000, Flow::Expense);
        let lines = [bill("2026-10-27"), bill("2026-11-27"), bill("2026-12-27")];
        let all = on("2026-12-28", &lines);
        for statement in &all[..3] {
            assert_eq!(ids(&statement.lines), [1]);
            assert_eq!(statement.purchases_minor, 20_000);
        }
    }

    #[test]
    fn a_new_card_has_its_open_statement_only() {
        let all = on("2026-12-28", &[]);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].status, Status::Open);
        assert_eq!(all[0].closes_on, day("2027-01-27"));
        assert_eq!(all[0].month, day("2027-01-01"));
        assert!(last_closed(&all).is_none());
    }

    #[test]
    fn a_short_month_closes_on_its_last_day() {
        let terms = Terms {
            closing_day: 31,
            due_day: 30,
        };
        let lines = [line(1, "2027-02-10", -100, Flow::Expense)];
        let all = statements(terms, &Moves::new(), &lines, day("2027-03-01"));
        assert_eq!(all[0].closes_on, day("2027-02-28"));
        assert_eq!(all[0].due_on, day("2027-03-30"));
        assert_eq!(all[1].from, day("2027-03-01"));
        assert_eq!(all[1].closes_on, day("2027-03-31"));
        // The due day falls in the same month when it is later.
        let store = Terms {
            closing_day: 5,
            due_day: 15,
        };
        let all = statements(store, &Moves::new(), &[], day("2026-12-18"));
        assert_eq!(all[0].closes_on, day("2027-01-05"));
        assert_eq!(all[0].due_on, day("2027-01-15"));
    }

    #[test]
    fn moving_a_closing_date_moves_the_purchases_around_it() {
        let mut lines = december();
        lines.push(line(7, "2026-12-28", -1_240, Flow::Expense));
        let moves = Moves::from([(day("2026-12-01"), day("2026-12-28"))]);
        let usual = on("2026-12-29", &lines);
        let moved = statements(GOLD, &moves, &lines, day("2026-12-29"));
        assert_eq!(usual[1].total_minor, 27_500);
        assert_eq!(moved[1].total_minor, 28_740);
        assert_eq!(moved[1].usually_closes_on, day("2026-12-27"));
        assert_eq!(moved[1].month, day("2026-12-01"));
        assert_eq!(moved[2].from, day("2026-12-29"));
        assert_eq!(only_in(&moved[1], &usual[1]), [&lines[6]]);
        assert!(only_in(&usual[1], &moved[1]).is_empty());

        // Into the next month, it is still December's.
        let moves = Moves::from([(day("2026-12-01"), day("2027-01-02"))]);
        let moved = statements(GOLD, &moves, &lines, day("2027-01-03"));
        assert_eq!(moved[1].month, day("2026-12-01"));
        assert_eq!(moved[1].due_on, day("2027-01-10"));
    }

    #[test]
    fn a_closing_date_stays_between_its_neighbours() {
        let december = day("2026-12-01");
        let none = Moves::new();
        assert!(GOLD.may_close(&none, december, day("2026-12-28")));
        assert!(GOLD.may_close(&none, december, day("2026-11-28")));
        assert!(!GOLD.may_close(&none, december, day("2026-11-27")));
        assert!(!GOLD.may_close(&none, december, day("2027-01-27")));
        let moved = Moves::from([(day("2027-01-01"), day("2027-01-20"))]);
        assert!(!GOLD.may_close(&moved, december, day("2027-01-20")));
        // One that no longer fits, after the closing day changed, is left out.
        let stale = Moves::from([(december, day("2027-02-10"))]);
        let all = statements(GOLD, &stale, &[], day("2026-12-18"));
        assert_eq!(all[0].closes_on, day("2026-12-27"));
    }

    #[test]
    fn the_banks_total_is_the_last_closed_statements() {
        let all = on("2027-01-20", &december());
        let month = |on: &str| reported_on(&all, day(on)).map(|found| found.month);
        assert_eq!(month("2026-12-28"), Some(day("2026-12-01")));
        assert_eq!(
            month("2026-12-25"),
            Some(day("2026-12-01")),
            "closed early at the bank"
        );
        assert_eq!(month("2026-12-20"), Some(day("2026-11-01")));
        assert_eq!(month("2026-10-01"), None);
    }

    #[test]
    fn money_in_is_a_refund_or_a_payment() {
        assert_eq!(LineKind::of(Flow::Expense, 1), LineKind::Refund);
        assert_eq!(LineKind::of(Flow::Ignored, 1), LineKind::Refund);
        assert_eq!(LineKind::of(Flow::Transfer, 1), LineKind::Payment);
        assert_eq!(LineKind::of(Flow::Transfer, -1), LineKind::Purchase);
    }
}

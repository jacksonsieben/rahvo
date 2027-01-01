//! Plan items that don't come every month (spec 01 and 04, "Items that don't come
//! every month"): when each one comes, which payment was which time, and what it
//! takes from every period until then.
//!
//! Nothing of this is stored. An item is followed period by period, from the first
//! one it was in the plan: [`Followed`] is what is known of it at the end of each.

use std::collections::{HashMap, HashSet};

use chrono::{Days, Months, NaiveDate};
use uuid::Uuid;

use super::cascade::{ItemLine, ItemStatus};
use super::period::Period;
use super::plan::{PlanItem, PlanItemType, PlanVersion};
use super::{Ledger, Tx};
use crate::flow::Flow;

/// From this many months (or weeks) apart, an item puts a part aside every month
/// unless the user says otherwise.
const SPREAD_FROM_MONTHS: u32 = 3;
const SPREAD_FROM_WEEKS: u32 = 13;
/// The longest an item may take to come back.
pub const MOST_MONTHS: u32 = 120;
pub const MOST_WEEKS: u32 = 104;
/// What is coming is pointed out in the last days of a period…
pub const COMING_DAYS: u64 = 10;
/// …when it is at least this much, in minor units.
pub const COMING_MIN_MINOR: i64 = 5_000;

/// How often it comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    /// Every so many months, on the calendar; 12 is every year.
    Months(u32),
    /// So many weeks after the last payment.
    Weeks(u32),
    /// Between so many and so many weeks after the last payment.
    AboutWeeks(u32, u32),
    /// Only on its date.
    Once,
}

impl Pace {
    pub fn is_valid(self) -> bool {
        match self {
            Self::Months(every) => (2..=MOST_MONTHS).contains(&every),
            Self::Weeks(every) => (1..=MOST_WEEKS).contains(&every),
            Self::AboutWeeks(from, to) => from >= 1 && from < to && to <= MOST_WEEKS,
            Self::Once => true,
        }
    }

    /// Whether an item of `kind` at this pace may put a part aside every month.
    pub fn may_spread(self, kind: PlanItemType) -> bool {
        self != Self::Once && matches!(kind, PlanItemType::Fixed | PlanItemType::Variable)
    }

    /// Whether it does so until the user chooses.
    pub fn spreads(self, kind: PlanItemType) -> bool {
        self.may_spread(kind)
            && match self {
                Self::Months(every) => every >= SPREAD_FROM_MONTHS,
                Self::Weeks(every) | Self::AboutWeeks(every, _) => every >= SPREAD_FROM_WEEKS,
                Self::Once => false,
            }
    }

    /// Its first and last day, so many weeks after `from`. `None` for the ones that
    /// follow the calendar.
    fn after(self, from: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
        match self {
            Self::Weeks(every) => Some((weeks(from, every), weeks(from, every))),
            Self::AboutWeeks(first, last) => Some((weeks(from, first), weeks(from, last))),
            Self::Months(_) | Self::Once => None,
        }
    }
}

/// An item that doesn't come every month.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rhythm {
    pub pace: Pace,
    /// The next time it comes; for [`Pace::AboutWeeks`], the last time it came.
    pub on: NaiveDate,
    /// A part is put aside every month, instead of all of it in the month it
    /// comes.
    pub spread: bool,
}

/// A part of an occurrence still ahead, put aside this period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub minor: i64,
    /// All that is put aside for it, this part included.
    pub put_aside_minor: i64,
    /// When it comes, at the latest.
    pub on: NaiveDate,
    pub until: NaiveDate,
}

/// What an [`ItemLine`] has besides when the item doesn't come every month.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RhythmLine {
    /// `None` when it comes every month now, and gives back what it had put aside.
    pub rhythm: Option<Rhythm>,
    /// Each time.
    pub amount_minor: i64,
    /// The last day of the occurrence [`ItemLine::due_on`] begins.
    pub until: Option<NaiveDate>,
    /// Put aside by earlier periods for what this one pays: it counts in those.
    pub before_minor: i64,
    pub part: Option<Part>,
    /// Still to be paid in this period, whatever was put aside for it.
    pub to_come_minor: i64,
    /// The next one after this period, when it is known.
    pub next: Option<(NaiveDate, NaiveDate)>,
    /// The last payment of it, in this period or before.
    pub last_paid_on: Option<NaiveDate>,
}

/// One time an item comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fall {
    pub on: NaiveDate,
    /// The same day, unless it comes about then.
    pub until: NaiveDate,
    pub amount_minor: i64,
    pub paid: bool,
    /// So far, up to the end of the open period.
    pub put_aside_minor: i64,
}

/// What is ahead of an item, from the open period on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemOutlook {
    pub id: Uuid,
    pub kind: PlanItemType,
    pub name: String,
    pub rhythm: Rhythm,
    pub amount_minor: i64,
    pub last_paid_on: Option<NaiveDate>,
    /// The next one to be paid.
    pub next: Option<Fall>,
    /// Every one, in the periods looked at, by the index of its period.
    pub falls: Vec<(usize, Fall)>,
    /// What each period puts aside.
    pub parts: Vec<i64>,
}

/// The periods from the open one on, and what falls in them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outlook {
    pub periods: Vec<Period>,
    pub items: Vec<ItemOutlook>,
}

/// An occurrence as it is followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Due {
    on: NaiveDate,
    until: NaiveDate,
    amount: i64,
    /// Paid on it, less what came back.
    paid: i64,
    /// What periods counted for it so far, on the item's line and as overrun.
    counted: i64,
    over: i64,
    /// The first payment of it.
    filled_on: Option<NaiveDate>,
    skipped: bool,
    /// Nothing more is reserved for it.
    done: bool,
}

impl Due {
    fn new((on, until): (NaiveDate, NaiveDate), amount: i64) -> Self {
        Self {
            on,
            until,
            amount,
            paid: 0,
            counted: 0,
            over: 0,
            filled_on: None,
            skipped: false,
            done: false,
        }
    }

    fn is_expected(&self) -> bool {
        self.filled_on.is_none() && !self.skipped && !self.done
    }

    /// The day it most likely comes.
    fn middle(&self) -> NaiveDate {
        self.on + Days::new((self.until - self.on).num_days().unsigned_abs() / 2)
    }

    fn fall(&self) -> Fall {
        Fall {
            on: self.on,
            until: self.until,
            amount_minor: self.amount,
            paid: self.filled_on.is_some(),
            put_aside_minor: self.counted,
        }
    }
}

/// A payment of an item (or money back on it, below zero).
#[derive(Debug, Clone, Copy)]
struct Payment {
    on: NaiveDate,
    minor: i64,
}

/// The period an item is followed through.
struct Span {
    start: NaiveDate,
    /// The open one reaches today, also when its salary is late.
    end: NaiveDate,
    closed: bool,
    today: NaiveDate,
}

impl Span {
    fn of(period: &Period, today: NaiveDate) -> Self {
        let closed = period.is_closed();
        Self {
            start: period.start,
            end: if closed {
                period.end
            } else {
                period.end.max(today)
            },
            closed,
            today,
        }
    }

    fn has(&self, day: NaiveDate) -> bool {
        (self.start..=self.end).contains(&day)
    }
}

/// What a period has of an item.
#[derive(Debug, Default)]
struct Step {
    line: Option<Line>,
    /// What an item that no longer puts anything aside gives back.
    returned: i64,
    falls: Vec<Fall>,
}

#[derive(Debug)]
struct Line {
    planned: i64,
    counted: i64,
    over: i64,
    status: ItemStatus,
    due_on: Option<NaiveDate>,
    of: RhythmLine,
}

/// What is known of an item at the end of a period.
#[derive(Debug, Default)]
struct Followed {
    rhythm: Option<Rhythm>,
    /// In the order they were found. At most one is expected at a pace in weeks;
    /// on the calendar, every one up to the first after the period.
    dues: Vec<Due>,
    /// On the calendar: how many intervals after `on` the last one found is.
    reached: u32,
}

impl Followed {
    fn step(
        &mut self,
        kind: PlanItemType,
        version: Option<&PlanVersion>,
        span: &Span,
        payments: &[Payment],
        skipped: bool,
        left: impl Fn(NaiveDate) -> i64,
    ) -> Step {
        let Some((version, rhythm)) = version.and_then(|one| Some((one, one.rhythm?))) else {
            return Step {
                returned: self.forget(),
                ..Step::default()
            };
        };
        let amount = version.amount_minor;
        // Before the plan nothing was expected: only what was paid counts.
        let expects = !version.before_plan;
        let mut moved = 0;
        if !expects {
            self.forget();
        } else if self.rhythm.map(|was| (was.pace, was.on)) != Some((rhythm.pace, rhythm.on)) {
            moved = self.forget();
            self.begin(rhythm, amount, span);
        }
        if expects {
            self.rhythm = Some(rhythm);
            self.reach(rhythm, amount, span.end);
        }
        for due in self.dues.iter_mut().filter(|due| !due.done) {
            due.amount = amount;
        }

        let first = self.dues.iter().position(Due::is_expected);
        if let Some(first) = first {
            self.dues[first].counted += moved;
        }
        let mut paid_now: HashSet<usize> = HashSet::new();
        for payment in payments {
            let known = self.dues.len();
            let (at, before_it) = self.fill(rhythm, payment, amount);
            paid_now.insert(at);
            // Paid before the date was moved: what was put aside was for that one.
            if before_it && at >= known && moved != 0 {
                if let Some(first) = first {
                    self.dues[first].counted -= moved;
                }
                self.dues[at].counted += moved;
                moved = 0;
            }
        }
        if expects && matches!(rhythm.pace, Pace::Months(_)) {
            self.reach(rhythm, amount, span.end);
        }
        if skipped {
            self.skip(rhythm, amount, span.end);
        }

        let step = self.count(kind, rhythm, amount, span, &paid_now, left);
        for due in &mut self.dues {
            let settled = match kind {
                PlanItemType::Variable => span.closed && due.on <= span.end,
                _ => true,
            };
            due.done |= due.skipped || (due.filled_on.is_some() && settled) || !expects;
        }
        step
    }

    /// Drops what was expected, and returns what was put aside for it.
    fn forget(&mut self) -> i64 {
        let put_aside = self
            .dues
            .iter()
            .filter(|due| !due.done && due.filled_on.is_none())
            .map(|due| due.counted)
            .sum();
        self.dues.retain(|due| due.done || due.filled_on.is_some());
        for due in &mut self.dues {
            due.done = true;
        }
        self.rhythm = None;
        put_aside
    }

    fn begin(&mut self, rhythm: Rhythm, amount: i64, span: &Span) {
        self.reached = 0;
        let paid = self.last_paid_on().filter(|last| *last >= rhythm.on);
        let first = match rhythm.pace {
            Pace::AboutWeeks(..) => rhythm.pace.after(paid.unwrap_or(rhythm.on)),
            Pace::Weeks(_) => match paid {
                Some(last) => rhythm.pace.after(last),
                None => Some((rhythm.on, rhythm.on)),
            },
            Pace::Once => Some((rhythm.on, rhythm.on)),
            Pace::Months(every) => {
                // A date from before the period is the last time it came.
                while on_calendar(rhythm.on, every, self.reached) < span.start {
                    self.reached += 1;
                }
                let on = on_calendar(rhythm.on, every, self.reached);
                Some((on, on))
            }
        };
        self.dues.extend(first.map(|days| Due::new(days, amount)));
    }

    /// On the calendar, finds every occurrence up to `end` and the first one after
    /// it still to be paid.
    fn reach(&mut self, rhythm: Rhythm, amount: i64, end: NaiveDate) {
        let Pace::Months(every) = rhythm.pace else {
            return;
        };
        loop {
            let on = on_calendar(rhythm.on, every, self.reached);
            let settled = |due: &Due| due.on == on && !due.is_expected();
            if on > end && !self.dues.iter().any(settled) {
                break;
            }
            self.reached += 1;
            let on = on_calendar(rhythm.on, every, self.reached);
            if !self.dues.iter().any(|due| due.on == on) {
                self.dues.push(Due::new((on, on), amount));
            }
        }
    }

    /// Gives a payment to the occurrence it is of. Says which, and whether it is
    /// from before the one the item begins with.
    fn fill(&mut self, rhythm: Rhythm, payment: &Payment, amount: i64) -> (usize, bool) {
        let at = if payment.minor < 0 {
            // Money back is of the last one paid.
            let last = (0..self.dues.len())
                .filter(|at| self.dues[*at].filled_on.is_some())
                .max_by_key(|at| self.dues[*at].filled_on);
            (last, payment.on, true)
        } else {
            match rhythm.pace {
                Pace::Once => (
                    self.dues.iter().position(|due| due.on == rhythm.on),
                    rhythm.on,
                    false,
                ),
                Pace::Months(every) => {
                    let on = nearest(rhythm.on, every, payment.on);
                    (
                        self.dues.iter().rposition(|due| due.on == on),
                        on,
                        on < rhythm.on,
                    )
                }
                Pace::Weeks(every) | Pace::AboutWeeks(every, _) => {
                    let half = Days::new(u64::from(every) * 7 / 2);
                    let expected = self.dues.iter().position(Due::is_expected);
                    let near = expected.filter(|at| payment.on >= self.dues[*at].on - half);
                    // Soon after the last one, it is still of that one.
                    let again = (0..self.dues.len()).rev().find(|at| {
                        self.dues[*at]
                            .filled_on
                            .is_some_and(|on| on <= payment.on && payment.on < on + half)
                    });
                    (near.or(again), payment.on, near.is_none())
                }
            }
        };
        let (found, on, before) = at;
        let at = found.unwrap_or_else(|| {
            self.dues.push(Due::new((on, on), amount));
            self.dues.len() - 1
        });
        let was_expected = self.dues[at].is_expected();
        let due = &mut self.dues[at];
        due.paid += payment.minor;
        due.filled_on = due.filled_on.or(Some(payment.on));
        if was_expected && found.is_some() {
            let next = rhythm.pace.after(payment.on);
            self.dues.extend(next.map(|days| Due::new(days, amount)));
        }
        (at, before)
    }

    /// "Not this time": what is expected by `end` won't come.
    fn skip(&mut self, rhythm: Rhythm, amount: i64, end: NaiveDate) {
        let mut last = None;
        for due in &mut self.dues {
            if due.is_expected() && due.on <= end {
                due.skipped = true;
                last = Some(due.middle());
            }
        }
        // In weeks, the next one is counted from it, and is not in this period.
        let mut next = last.and_then(|from| rhythm.pace.after(from));
        while let Some((on, _)) = next.filter(|(on, _)| *on <= end) {
            next = rhythm.pace.after(on);
        }
        self.dues.extend(next.map(|days| Due::new(days, amount)));
    }

    /// Takes what was expected by the end of the period as paid on its day, to look
    /// at the periods after it.
    fn assume(&mut self, span: &Span) {
        let Some(rhythm) = self.rhythm else { return };
        while let Some(due) = self
            .dues
            .iter_mut()
            .find(|due| due.is_expected() && due.on <= span.end)
        {
            let on = due.middle().max(span.today);
            let amount = due.amount;
            due.filled_on = Some(on);
            due.paid = amount;
            let next = rhythm.pace.after(on);
            self.dues.extend(next.map(|days| Due::new(days, amount)));
        }
        for due in &mut self.dues {
            due.done |= due.filled_on.is_some();
        }
    }

    /// The period's figures of the item.
    fn count(
        &mut self,
        kind: PlanItemType,
        rhythm: Rhythm,
        amount: i64,
        span: &Span,
        paid_now: &HashSet<usize>,
        left: impl Fn(NaiveDate) -> i64,
    ) -> Step {
        let variable = kind == PlanItemType::Variable;
        let income = kind == PlanItemType::ExpectedIncome;
        // The part of the next one starts in the period after this one's.
        let came = match rhythm.pace {
            Pace::Months(_) | Pace::Once => self
                .dues
                .iter()
                .any(|due| span.has(due.on) || (due.on > span.end && !due.is_expected())),
            Pace::Weeks(_) | Pace::AboutWeeks(..) => {
                let paid = self.dues.iter().filter_map(|due| due.filled_on);
                let said = matches!(rhythm.pace, Pace::AboutWeeks(..)).then_some(rhythm.on);
                paid.chain(said).any(|on| span.has(on))
            }
        };

        let mut step = Step::default();
        let mut of = RhythmLine {
            rhythm: Some(rhythm),
            amount_minor: amount,
            until: None,
            before_minor: 0,
            part: None,
            to_come_minor: 0,
            next: None,
            last_paid_on: self.last_paid_on(),
        };
        let (mut planned, mut counted, mut over) = (0, 0, 0);
        let mut waiting: Option<Due> = None;
        let mut settled: Option<Due> = None;
        let mut here = false;
        let mut skipped = false;
        for (at, due) in self.dues.iter_mut().enumerate() {
            let falls = due.on <= span.end;
            let paid_here = paid_now.contains(&at);
            if !paid_here && (due.done || !falls) {
                // The next one: a part of it, or nothing yet.
                if falls || !due.is_expected() {
                    continue;
                }
                of.next = of.next.or(Some((due.on, due.until)));
                if rhythm.spread && !came && of.part.is_none() {
                    let still = due.amount - due.counted;
                    let minor = if still < 0 {
                        still
                    } else {
                        still / left(due.on).max(1)
                    };
                    due.counted += minor;
                    counted += minor;
                    of.part = Some(Part {
                        minor,
                        put_aside_minor: due.counted,
                        on: due.on,
                        until: due.until,
                    });
                }
                continue;
            }
            here = true;
            skipped |= due.skipped;
            let before = due.counted;
            let spent = due.paid.min(due.amount);
            let reserved = if falls { due.amount } else { due.counted };
            let filled = due.filled_on.is_some();
            let target = if income {
                0
            } else if due.done || due.skipped {
                spent
            } else if variable && filled && !(span.closed && falls) {
                spent.max(reserved)
            } else if filled {
                spent
            } else {
                reserved
            };
            let above = if income {
                0
            } else {
                (due.paid - due.amount).max(0)
            };
            counted += target - due.counted;
            over += above - due.over;
            due.counted = target;
            due.over = above;
            of.before_minor += before;
            planned += due.amount;
            if !span.closed && !due.done && !due.skipped {
                if variable && filled && falls {
                    of.to_come_minor += (due.amount - due.paid).max(0);
                } else if !filled {
                    of.to_come_minor += due.amount;
                }
            }
            if due.is_expected() {
                waiting = waiting.or(Some(*due));
            } else {
                settled = Some(*due);
            }
            if !due.skipped && !due.done {
                step.falls.push(Fall {
                    put_aside_minor: before,
                    ..due.fall()
                });
            }
        }

        // In weeks, one more may still fit in the period after the one expected.
        if let Some(first) = waiting.filter(|_| !span.closed) {
            let mut from = first.middle().max(span.today);
            while let Some((on, until)) = rhythm.pace.after(from).filter(|(on, _)| *on <= span.end)
            {
                let due = Due::new((on, until), amount);
                planned += amount;
                counted += if income { 0 } else { amount };
                of.to_come_minor += amount;
                step.falls.push(due.fall());
                from = due.middle();
            }
        }

        let status = match (&waiting, &settled) {
            _ if !here => ItemStatus::PutAside,
            (Some(_), _) if span.closed && !income => ItemStatus::Moved,
            _ if income => ItemStatus::Envelope,
            (Some(due), _) if due.until < span.today => ItemStatus::Missing,
            (None, _) if skipped && variable => ItemStatus::Skipped,
            _ if variable => ItemStatus::Envelope,
            (Some(_), _) => ItemStatus::Due,
            (None, Some(due)) if due.skipped => ItemStatus::Skipped,
            (None, _) => ItemStatus::Paid,
        };
        if here || of.part.is_some() {
            let about = waiting.or(settled);
            of.until = about.map(|due| due.until);
            let due_on = match (&about, &of.part) {
                (Some(due), _) => Some(due.on),
                (None, Some(part)) => Some(part.on),
                (None, None) => None,
            };
            if of.until.is_none() {
                of.until = of.part.map(|part| part.until);
            }
            step.line = Some(Line {
                planned: if here { planned } else { counted },
                counted,
                over,
                status,
                due_on,
                of,
            });
        }
        step
    }

    /// Whether the item has nothing more to expect, and no version yet to begin.
    fn is_finished(&self, item: &PlanItem, open: &Period) -> bool {
        let last = item.versions.iter().max_by_key(|one| one.applies_from);
        self.rhythm.is_some_and(|one| one.pace == Pace::Once)
            && !self.dues.iter().any(Due::is_expected)
            && last == item.in_period(open)
    }
}

/// `count` weeks later.
fn weeks(from: NaiveDate, count: u32) -> NaiveDate {
    from + Days::new(u64::from(count) * 7)
}

/// `on`, so many intervals of `every` months later.
fn on_calendar(on: NaiveDate, every: u32, intervals: u32) -> NaiveDate {
    on + Months::new(every.saturating_mul(intervals))
}

/// The day on the calendar of an item nearest to `day`, before its first one too.
fn nearest(on: NaiveDate, every: u32, day: NaiveDate) -> NaiveDate {
    let away = |one: &NaiveDate| (*one - day).num_days().abs();
    let mut best = on;
    for next in (1..).map(|intervals| {
        if day < on {
            on - Months::new(every * intervals)
        } else {
            on_calendar(on, every, intervals)
        }
    }) {
        if away(&next) >= away(&best) {
            break;
        }
        best = next;
    }
    best
}

/// The lines of the items that don't come every month, by item and by the first
/// day of the period.
#[derive(Debug, Default)]
pub(super) struct Rhythms(HashMap<(Uuid, NaiveDate), (Option<Line>, i64)>);

impl Rhythms {
    /// The line of an item that is not expected every month, if the period has
    /// anything of it.
    pub fn line(
        &self,
        item: &PlanItem,
        version: Option<&PlanVersion>,
        period: &Period,
        payments: &[&Tx],
    ) -> Option<ItemLine> {
        let (line, returned) = self.0.get(&(item.id, period.start))?;
        let base = |name: &str| ItemLine {
            id: item.id,
            kind: item.kind,
            name: name.to_owned(),
            planned_minor: 0,
            actual_minor: -payments.iter().map(|tx| tx.amount_minor).sum::<i64>(),
            counted_minor: 0,
            over_minor: 0,
            status: ItemStatus::Ended,
            due_on: None,
            payments: payments.iter().map(|tx| tx.id).collect(),
            last_payment_on: payments.last().map(|tx| tx.booked_on),
            rhythm: None,
        };
        if let (Some(line), Some(version)) = (line, version) {
            return Some(ItemLine {
                planned_minor: line.planned,
                counted_minor: line.counted,
                over_minor: line.over,
                status: line.status,
                due_on: line.due_on,
                rhythm: Some(line.of.clone()),
                ..base(&version.name)
            });
        }
        let last = item
            .versions
            .iter()
            .filter(|one| one.applies_from <= period.end)
            .max_by_key(|one| one.applies_from)?;
        (version.is_none() && *returned != 0).then(|| ItemLine {
            counted_minor: -returned,
            rhythm: Some(given_back(*returned)),
            ..base(&last.name)
        })
    }

    /// What an item that now comes every month had put aside.
    pub fn returned(&self, item: Uuid, period: &Period) -> i64 {
        self.0
            .get(&(item, period.start))
            .map_or(0, |(_, returned)| *returned)
    }
}

pub(super) fn given_back(minor: i64) -> RhythmLine {
    RhythmLine {
        rhythm: None,
        amount_minor: 0,
        until: None,
        before_minor: minor,
        part: None,
        to_come_minor: 0,
        next: None,
        last_paid_on: None,
    }
}

/// The periods known and the ones expected, to count how many are left.
struct Ahead {
    periods: Vec<Period>,
}

impl Ahead {
    /// From the period at `at` to the one holding `day`, both included.
    fn left(&self, at: usize, day: NaiveDate) -> i64 {
        let known = self.periods[at..]
            .iter()
            .take_while(|period| period.start <= day)
            .count();
        let after = self
            .periods
            .last()
            .map_or(0, |last| (day - last.end).num_days().max(0) / 30);
        i64::try_from(known).unwrap_or(1) + after
    }
}

impl Ledger {
    fn has_rhythms(&self) -> bool {
        self.plan.iter().any(is_rhythmic)
    }

    fn ahead(&self, periods: &[Period]) -> Ahead {
        let mut all = periods.to_vec();
        if let Some(open) = periods.last() {
            all.extend(self.periods_from(open).take(MOST_MONTHS as usize));
        }
        Ahead { periods: all }
    }

    /// What was paid on an item by `until`, oldest first, as the cascade counts it.
    fn payments_of(&self, item: &PlanItem, until: NaiveDate) -> Vec<Payment> {
        let income = item.kind == PlanItemType::ExpectedIncome;
        let mut payments: Vec<Payment> = self
            .booked_by(until)
            .filter(|tx| tx.plan_item == Some(item.id) && !self.instalments.contains(&tx.id))
            .filter(|tx| match tx.flow {
                Flow::Transfer | Flow::Ignored => false,
                Flow::Saving => !tx.on_savings_account,
                Flow::Income | Flow::Expense => true,
            })
            .map(|tx| Payment {
                on: tx.booked_on,
                minor: if income {
                    tx.amount_minor
                } else {
                    -tx.amount_minor
                },
            })
            .collect();
        payments.sort_by_key(|payment| payment.on);
        payments
    }

    /// Follows an item through `periods`, all of them known.
    fn follow(
        &self,
        item: &PlanItem,
        periods: &[Period],
        ahead: &Ahead,
        until: NaiveDate,
        mut each: impl FnMut(&Period, Step),
    ) -> Followed {
        let payments = self.payments_of(item, until);
        let mut followed = Followed::default();
        for (at, period) in periods.iter().enumerate() {
            let span = Span::of(period, self.today);
            let paid: Vec<Payment> = payments
                .iter()
                .filter(|payment| period.contains(payment.on))
                .copied()
                .collect();
            let step = followed.step(
                item.kind,
                item.in_period(period),
                &span,
                &paid,
                self.skips(item.id, period),
                |day| ahead.left(at, day),
            );
            each(period, step);
        }
        followed
    }

    pub(super) fn skips(&self, item: Uuid, period: &Period) -> bool {
        self.skips
            .iter()
            .any(|skip| skip.plan_item == item && period.contains(skip.day))
    }

    /// The lines of every item that doesn't come every month, with what was paid by
    /// `until`.
    pub(super) fn rhythms(&self, periods: &[Period], until: NaiveDate) -> Rhythms {
        if !self.has_rhythms() {
            return Rhythms::default();
        }
        let ahead = self.ahead(periods);
        let mut lines = HashMap::new();
        for item in self.plan.iter().filter(|item| is_rhythmic(item)) {
            self.follow(item, periods, &ahead, until, |period, step| {
                lines.insert((item.id, period.start), (step.line, step.returned));
            });
        }
        Rhythms(lines)
    }

    /// The one-off items that were paid or won't happen: they have left the plan,
    /// and stay in the months they had.
    pub fn finished(&self) -> HashSet<Uuid> {
        if !self.has_rhythms() {
            return HashSet::new();
        }
        let periods = self.periods();
        let Some(open) = periods.last() else {
            return HashSet::new();
        };
        let ahead = self.ahead(&periods);
        self.plan
            .iter()
            .filter(|item| is_rhythmic(item))
            .filter(|item| {
                self.follow(item, &periods, &ahead, self.today, |_, _| {})
                    .is_finished(item, open)
            })
            .map(|item| item.id)
            .collect()
    }

    /// What falls in the open period and the ones after it, `count` in all, of the
    /// items that don't come every month. What is expected is taken as paid on its
    /// day.
    pub fn outlook(&self, count: usize) -> Outlook {
        let known = self.periods();
        let Some(open) = known.last() else {
            return Outlook::default();
        };
        let periods: Vec<Period> = std::iter::once(*open)
            .chain(self.periods_from(open))
            .take(count)
            .collect();
        let ahead = self.ahead(&known);
        let items = self
            .plan
            .iter()
            .filter(|item| is_rhythmic(item))
            .filter_map(|item| self.item_outlook(item, &known, &periods, &ahead))
            .collect();
        Outlook { periods, items }
    }

    fn item_outlook(
        &self,
        item: &PlanItem,
        known: &[Period],
        periods: &[Period],
        ahead: &Ahead,
    ) -> Option<ItemOutlook> {
        let mut now = Step::default();
        let mut followed = self.follow(item, known, ahead, self.today, |_, step| now = step);
        let (at, version) = periods
            .iter()
            .enumerate()
            .filter_map(|(at, period)| Some((at, item.in_period(period)?)))
            .find(|(_, version)| version.rhythm.is_some())?;
        let rhythm = version.rhythm?;
        if followed.is_finished(item, &periods[0]) {
            return None;
        }
        let part = |step: &Step| {
            let line = step.line.as_ref()?;
            line.of.rhythm?;
            Some(match line.status {
                ItemStatus::PutAside => line.counted,
                // The last part, in the period it falls in.
                _ if rhythm.spread => line.counted.max(0),
                _ => 0,
            })
        };
        let last_paid_on = followed.last_paid_on();
        let mut next = followed.expected();
        let put_aside: HashMap<NaiveDate, i64> = followed
            .dues
            .iter()
            .filter(|due| due.is_expected())
            .map(|due| (due.on, due.counted))
            .collect();
        let mut falls: Vec<(usize, Fall)> = now.falls.iter().map(|fall| (0, *fall)).collect();
        let mut parts = vec![part(&now).unwrap_or(0)];
        followed.assume(&Span::of(&periods[0], self.today));
        for (ahead_by, period) in periods.iter().enumerate().skip(1) {
            let span = Span::of(period, period.start);
            let step = followed.step(
                item.kind,
                item.in_period(period),
                &span,
                &[],
                false,
                |day| ahead.left(known.len() - 1 + ahead_by, day),
            );
            if ahead_by == at {
                // It enters the plan then.
                next = next.or(step.falls.first().copied().or_else(|| followed.expected()));
            }
            parts.push(part(&step).unwrap_or(0));
            falls.extend(step.falls.into_iter().map(|fall| {
                let put_aside_minor = put_aside.get(&fall.on).copied().unwrap_or(0);
                (
                    ahead_by,
                    Fall {
                        put_aside_minor,
                        ..fall
                    },
                )
            }));
            followed.assume(&span);
        }
        Some(ItemOutlook {
            id: item.id,
            kind: item.kind,
            name: version.name.clone(),
            rhythm,
            amount_minor: version.amount_minor,
            last_paid_on,
            next,
            falls,
            parts,
        })
    }
}

impl Followed {
    fn last_paid_on(&self) -> Option<NaiveDate> {
        self.dues.iter().filter_map(|due| due.filled_on).max()
    }

    fn expected(&self) -> Option<Fall> {
        self.dues
            .iter()
            .filter(|due| due.is_expected())
            .min_by_key(|due| due.on)
            .map(Due::fall)
    }
}

impl Outlook {
    /// What is pointed out: what falls in the next period and is worth it, in the
    /// last days of this one.
    pub fn coming_up(&self, today: NaiveDate) -> impl Iterator<Item = (&ItemOutlook, &Fall)> {
        let near = self.is_near_the_end(today);
        self.coming_next()
            .filter(move |(_, fall)| near && fall.amount_minor >= COMING_MIN_MINOR)
    }

    /// What falls in the period after the open one: the first time of each item
    /// that is money to have ready.
    pub fn coming_next(&self) -> impl Iterator<Item = (&ItemOutlook, &Fall)> {
        self.items
            .iter()
            .filter(|item| item.kind != PlanItemType::ExpectedIncome)
            .filter_map(|item| {
                let (_, fall) = item.falls.iter().find(|(at, _)| *at == 1)?;
                Some((item, fall))
            })
    }

    /// Whether the open period is in its last days, when what is coming is said.
    fn is_near_the_end(&self, today: NaiveDate) -> bool {
        self.periods
            .first()
            .is_some_and(|open| today + Days::new(COMING_DAYS) > open.end)
    }
}

fn is_rhythmic(item: &PlanItem) -> bool {
    item.versions.iter().any(|version| version.rhythm.is_some())
}

#[cfg(test)]
#[path = "rhythm_tests.rs"]
mod tests;

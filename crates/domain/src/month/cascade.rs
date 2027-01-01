//! The cascade (spec 04, "The cascade"): from what came in to what is free now.

use std::collections::HashMap;

use chrono::NaiveDate;
use uuid::Uuid;

use super::period::Period;
use super::plan::{self, PlanItemType};
use super::rhythm::{RhythmLine, Rhythms, given_back};
use super::{Ledger, Tx};
use crate::flow::Flow;

/// Where a plan item stands in a period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemStatus {
    /// Fixed or saving, with at least one payment.
    Paid,
    /// Fixed or saving, still to come.
    Due,
    /// Its day has passed, or the period closed, with no payment.
    Missing,
    /// The user said it does not happen this month.
    Skipped,
    /// An envelope, or money expected.
    Envelope,
    /// Comes in a later period: only a part is put aside in this one.
    PutAside,
    /// The period closed without it: it is still expected, in the next one.
    Moved,
    /// No longer in the plan: what it had put aside came back.
    Ended,
}

/// A plan item in one period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemLine {
    pub id: Uuid,
    pub kind: PlanItemType,
    pub name: String,
    pub planned_minor: i64,
    /// What was spent or put aside; refunds reduce it.
    pub actual_minor: i64,
    /// What it takes on its own line: at most what was planned.
    pub counted_minor: i64,
    /// What went above the plan. It counts on the Overrun line and nowhere else.
    pub over_minor: i64,
    pub status: ItemStatus,
    pub due_on: Option<NaiveDate>,
    /// Oldest first.
    pub payments: Vec<Uuid>,
    pub last_payment_on: Option<NaiveDate>,
    /// Of an item that doesn't come every month.
    pub rhythm: Option<RhythmLine>,
}

/// The lines, in minor units. Spending is positive: the cascade subtracts it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cascade {
    pub income_minor: i64,
    /// `None` in the first period: there is none before it.
    pub carried_minor: Option<i64>,
    /// The plan's fixed items, and the instalments of card purchases.
    pub fixed_minor: i64,
    pub saving_minor: i64,
    pub variable_minor: i64,
    pub free_to_spend_minor: i64,
    pub unplanned_minor: i64,
    pub overrun_minor: i64,
    /// Not booked yet, open month only: an estimate, already in Free now.
    pub pending_minor: i64,
    pub pending_count: usize,
    /// Free now while open, the result once closed. May be negative.
    pub free_now_minor: i64,

    /// What each line is made of, oldest first.
    pub income: Vec<Uuid>,
    /// Every plan item of the period, in the order of the plan.
    pub items: Vec<ItemLine>,
    /// The part of the Fixed line that is instalments, the ones still to come in
    /// an open period included.
    pub instalments_minor: i64,
    /// Oldest first. The ones to come are in [`Ledger::to_come`].
    pub instalments: Vec<Uuid>,
    /// Savings linked to no plan item: they still count as saving.
    pub other_saving_minor: i64,
    pub other_saving: Vec<Uuid>,
    /// Money taken out of investments to spend: it lowers the Saving line, which
    /// may go below zero.
    pub taken_from_savings_minor: i64,
    pub taken_from_savings: Vec<Uuid>,
    pub unplanned: Vec<Uuid>,
}

impl Cascade {
    pub fn items_of(&self, kind: PlanItemType) -> impl Iterator<Item = &ItemLine> {
        self.items.iter().filter(move |item| item.kind == kind)
    }

    /// What went outside the plan.
    pub fn outside_plan_minor(&self) -> i64 {
        self.unplanned_minor + self.overrun_minor
    }

    /// Counts what is not booked yet in Free now, as an estimate.
    pub(super) fn add_pending(&mut self, amounts: &[i64]) {
        self.pending_count = amounts.len();
        self.pending_minor = -amounts.iter().sum::<i64>();
        self.free_now_minor -= self.pending_minor;
    }

    /// Free now spread over the days left. `None` when nothing is free, or when
    /// there is no end date to count to.
    pub fn per_day_minor(&self, days_left: Option<i64>) -> Option<i64> {
        let days = days_left.filter(|days| *days > 0)?;
        (self.free_now_minor > 0).then(|| self.free_now_minor / days)
    }
}

impl Ledger {
    /// The cascade of `period` with what was booked by `until`.
    pub(super) fn cascade(
        &self,
        period: &Period,
        carried: Option<i64>,
        until: NaiveDate,
        rhythms: &Rhythms,
    ) -> Cascade {
        let mut txs: Vec<&Tx> = self
            .booked_by(until)
            .filter(|tx| period.contains(tx.booked_on))
            .collect();
        txs.sort_by_key(|tx| (tx.booked_on, tx.id));

        let mut cascade = Cascade {
            carried_minor: carried,
            ..Cascade::default()
        };
        let plan: HashMap<Uuid, PlanItemType> = self
            .plan
            .iter()
            .filter(|item| item.in_period(period).is_some())
            .map(|item| (item.id, item.kind))
            .collect();
        let mut linked: HashMap<Uuid, Vec<&Tx>> = HashMap::new();
        for tx in txs {
            let item = tx.plan_item.and_then(|id| Some((id, *plan.get(&id)?)));
            match (tx.flow, item) {
                (Flow::Transfer, _) if tx.taken_from_savings => {
                    // The side that arrived is positive, the one that left isn't.
                    cascade.taken_from_savings_minor += tx.amount_minor.abs();
                    cascade.taken_from_savings.push(tx.id);
                }
                // Neither income nor spending, whatever it is linked to.
                (Flow::Transfer | Flow::Ignored, _) => {}
                // The side that left the checking account counted it already.
                (Flow::Saving, _) if tx.on_savings_account => {}
                // Committed when it was bought, whatever it is linked to.
                _ if self.instalments.contains(&tx.id) => {
                    cascade.instalments_minor -= tx.amount_minor;
                    cascade.instalments.push(tx.id);
                }
                // Money back on something planned is a refund, not income.
                (_, Some((id, kind))) if kind != PlanItemType::ExpectedIncome => {
                    linked.entry(id).or_default().push(tx);
                }
                (Flow::Income, _) => {
                    cascade.income_minor += tx.amount_minor;
                    cascade.income.push(tx.id);
                }
                (Flow::Saving, _) => {
                    cascade.other_saving_minor -= tx.amount_minor;
                    cascade.other_saving.push(tx.id);
                }
                (Flow::Expense, _) => {
                    cascade.unplanned_minor -= tx.amount_minor;
                    cascade.unplanned.push(tx.id);
                }
            }
        }

        if !period.is_closed() {
            for tx in self.to_come_in(period.start, period.end) {
                cascade.instalments_minor -= tx.amount_minor;
                cascade.instalments.push(tx.id);
            }
        }

        cascade.items = self
            .plan
            .iter()
            .filter_map(|item| {
                let payments = linked.remove(&item.id).unwrap_or_default();
                self.item_line(item, period, &payments, rhythms)
            })
            .collect();

        let counted = |kind| {
            cascade
                .items_of(kind)
                .map(|item| item.counted_minor)
                .sum::<i64>()
        };
        let fixed = counted(PlanItemType::Fixed) + cascade.instalments_minor;
        let saving = counted(PlanItemType::Saving) + cascade.other_saving_minor
            - cascade.taken_from_savings_minor;
        let variable = counted(PlanItemType::Variable);
        cascade.fixed_minor = fixed;
        cascade.saving_minor = saving;
        cascade.variable_minor = variable;
        cascade.overrun_minor = cascade.items.iter().map(|item| item.over_minor).sum();
        cascade.free_to_spend_minor =
            cascade.income_minor + carried.unwrap_or(0) - fixed - saving - variable;
        cascade.free_now_minor = cascade.free_to_spend_minor - cascade.outside_plan_minor();
        cascade
    }

    fn item_line(
        &self,
        item: &super::plan::PlanItem,
        period: &Period,
        payments: &[&Tx],
        rhythms: &Rhythms,
    ) -> Option<ItemLine> {
        let version = item.in_period(period);
        let Some(plan) = version.filter(|version| version.rhythm.is_none()) else {
            return rhythms.line(item, version, period, payments);
        };
        let returned = rhythms.returned(item.id, period);
        let planned = plan.amount_minor;
        let actual: i64 = -payments.iter().map(|tx| tx.amount_minor).sum::<i64>();
        let due_on = plan.due_on(period).or_else(|| match item.kind {
            PlanItemType::Fixed => self.usual_due_on(item.id, period),
            _ => None,
        });
        let closed = period.is_closed();
        let paid = !payments.is_empty();
        let skipped = self.skips(item.id, period);

        let status = match item.kind {
            PlanItemType::ExpectedIncome => ItemStatus::Envelope,
            // A skipped envelope reserves nothing; what was already spent on
            // it still counts.
            PlanItemType::Variable if skipped => ItemStatus::Skipped,
            PlanItemType::Variable => ItemStatus::Envelope,
            _ if paid => ItemStatus::Paid,
            _ if skipped => ItemStatus::Skipped,
            _ if closed => ItemStatus::Missing,
            PlanItemType::Fixed if due_on.is_some_and(|due| due < self.today) => {
                ItemStatus::Missing
            }
            _ => ItemStatus::Due,
        };
        let counted = match (item.kind, status) {
            // Expected money is not money: only what arrives counts, as income.
            (PlanItemType::ExpectedIncome, _) => 0,
            // An envelope stays reserved in full; at close, what is left of it
            // returns to free.
            (PlanItemType::Variable, ItemStatus::Envelope) if !closed => planned,
            (PlanItemType::Variable, _) | (_, ItemStatus::Paid) => actual.min(planned),
            (_, ItemStatus::Skipped) => 0,
            // Reserved until paid, also past its day; never paid counts nothing.
            _ if closed => 0,
            _ => planned,
        };
        Some(ItemLine {
            id: item.id,
            kind: item.kind,
            name: plan.name.clone(),
            planned_minor: planned,
            actual_minor: actual,
            counted_minor: counted - returned,
            over_minor: (actual - planned).max(0),
            status,
            due_on,
            payments: payments.iter().map(|tx| tx.id).collect(),
            last_payment_on: payments.last().map(|tx| tx.booked_on),
            rhythm: (returned != 0).then(|| given_back(returned)),
        })
    }

    /// For an item with no due day in its plan: its usual day in `period`, from
    /// what was paid on it before the period (spec 04, "Fixed item missing").
    fn usual_due_on(&self, item: Uuid, period: &Period) -> Option<NaiveDate> {
        let paid_on = self
            .booked_by(self.today)
            .filter(|tx| tx.plan_item == Some(item) && tx.booked_on < period.start)
            .filter(|tx| tx.amount_minor < 0 && !matches!(tx.flow, Flow::Transfer | Flow::Ignored))
            .map(|tx| tx.booked_on);
        plan::usual_day(paid_on).map(|day| plan::due_in(period, day))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::month::Committed;
    use crate::month::Month;
    use crate::month::plan::Skip;
    use crate::month::testing::{
        credit, d, expense, in_instalments, item_id, linked, normal, over, saving,
    };

    fn december(ledger: &Ledger) -> Month {
        ledger.months().pop().unwrap()
    }

    fn item<'a>(month: &'a Month, name: &str) -> &'a ItemLine {
        month
            .cascade
            .items
            .iter()
            .find(|item| item.name == name)
            .unwrap()
    }

    fn sum_holds(c: &Cascade) {
        assert_eq!(
            c.free_to_spend_minor,
            c.income_minor + c.carried_minor.unwrap_or(0)
                - c.fixed_minor
                - c.saving_minor
                - c.variable_minor
        );
        assert_eq!(
            c.free_now_minor,
            c.free_to_spend_minor - c.unplanned_minor - c.overrun_minor - c.pending_minor
        );
    }

    #[test]
    fn pending_counts_in_free_now_of_the_open_month_only() {
        let before = normal().months();
        let mut ledger = normal();
        ledger.pending = vec![-4_210, -1_000, 500];
        let after = ledger.months();
        let (open, closed) = (after.last().unwrap(), &after[0]);
        assert_eq!(open.cascade.pending_count, 3);
        assert_eq!(open.cascade.pending_minor, 4_710);
        assert_eq!(
            open.cascade.free_now_minor,
            before.last().unwrap().cascade.free_now_minor - 4_710
        );
        sum_holds(&open.cascade);
        assert_eq!(closed.cascade.pending_count, 0, "a closed month has none");
        assert_eq!(
            closed.cascade.free_now_minor,
            before[0].cascade.free_now_minor
        );
    }

    #[test]
    fn the_approved_month_to_the_cent() {
        let month = december(&normal());
        let c = &month.cascade;
        assert_eq!(c.income_minor, 249_500);
        assert_eq!(c.carried_minor, Some(-8_000));
        assert_eq!(c.fixed_minor, 123_240);
        assert_eq!(c.saving_minor, 30_000);
        assert_eq!(c.variable_minor, 66_000);
        assert_eq!(c.free_to_spend_minor, 22_260);
        assert_eq!(c.unplanned_minor, 8_840);
        assert_eq!(c.overrun_minor, 2_150);
        assert_eq!(c.free_now_minor, 11_270);
        assert_eq!(
            c.per_day_minor(month.period.days_left(d("2026-12-18"))),
            Some(1_252)
        );
        sum_holds(c);
    }

    #[test]
    fn money_taken_from_savings_lowers_the_saving_line() {
        // €250.00 from the investments to the checking account on 17 December.
        let withdrawal = |on, amount_minor| Tx {
            flow: Flow::Transfer,
            taken_from_savings: true,
            ..saving(on, amount_minor)
        };
        let mut ledger = normal();
        ledger.txs.push(withdrawal("2026-12-17", 25_000));
        let c = december(&ledger).cascade;
        assert_eq!(c.saving_minor, 5_000);
        assert_eq!(c.taken_from_savings_minor, 25_000);
        assert_eq!(c.taken_from_savings.len(), 1);
        assert_eq!(c.income_minor, 249_500, "it is no income");
        assert_eq!(c.free_now_minor, 36_270);
        sum_holds(&c);

        // Put aside and taken back in one month: nothing was saved.
        ledger.txs.push(saving("2026-12-10", 25_000));
        let c = december(&ledger).cascade;
        assert_eq!(c.saving_minor, 30_000);
        assert_eq!(c.free_now_minor, 11_270);

        // More taken than put aside, known only by the side that arrived.
        ledger.txs.push(withdrawal("2026-12-18", -40_000));
        let c = december(&ledger).cascade;
        assert_eq!(c.saving_minor, -10_000);
        assert_eq!(c.free_now_minor, 51_270);
        sum_holds(&c);
    }

    #[test]
    fn of_an_investment_account_only_what_is_taken_out_is_seen() {
        use crate::{month::is_seen, record::AccountKind};
        assert!(is_seen(AccountKind::Checking, false));
        assert!(is_seen(AccountKind::Savings, false));
        assert!(!is_seen(AccountKind::Investment, false));
        assert!(is_seen(AccountKind::Investment, true));
    }

    #[test]
    fn free_now_may_be_negative_and_there_is_no_amount_a_day_then() {
        let month = december(&over());
        assert_eq!(month.cascade.free_now_minor, -11_350);
        assert_eq!(month.cascade.per_day_minor(Some(5)), None);
        sum_holds(&month.cascade);
    }

    #[test]
    fn the_approved_closed_november() {
        let november = normal().months().remove(0);
        let c = &november.cascade;
        assert_eq!(c.free_now_minor, -8_000);
        sum_holds(c);
    }

    // "Fixed": planned until paid, then the actual.

    #[test]
    fn a_fixed_item_counts_its_plan_until_paid_then_what_it_cost() {
        let month = december(&normal());
        let insurance = item(&month, "Home insurance");
        assert_eq!(insurance.status, ItemStatus::Due);
        assert_eq!(insurance.due_on, Some(d("2026-12-22")));
        assert_eq!((insurance.counted_minor, insurance.over_minor), (12_000, 0));
        let power = item(&month, "Electricity and water");
        assert_eq!(power.status, ItemStatus::Paid);
        assert_eq!((power.planned_minor, power.counted_minor), (14_000, 13_240));
    }

    #[test]
    fn a_fixed_item_above_its_plan_counts_the_plan_and_the_rest_is_overrun() {
        let mut ledger = normal();
        let before = december(&ledger);
        ledger
            .txs
            .push(linked("Home insurance", "2026-12-18", 15_000));
        let after = december(&ledger);
        let insurance = item(&after, "Home insurance");
        assert_eq!(
            (insurance.counted_minor, insurance.over_minor),
            (12_000, 3_000)
        );
        assert_eq!(after.cascade.fixed_minor, before.cascade.fixed_minor);
        // Once, not twice.
        assert_eq!(
            after.cascade.free_now_minor,
            before.cascade.free_now_minor - 3_000
        );
    }

    #[test]
    fn a_fixed_item_past_its_day_stays_reserved_and_is_missing() {
        let mut ledger = normal();
        ledger.today = d("2026-12-22");
        assert_eq!(
            item(&december(&ledger), "Home insurance").status,
            ItemStatus::Due
        );
        ledger.today = d("2026-12-23");
        let month = december(&ledger);
        let insurance = item(&month, "Home insurance");
        assert_eq!(insurance.status, ItemStatus::Missing);
        assert_eq!(insurance.counted_minor, 12_000);
    }

    fn undated(ledger: &mut Ledger, name: &str) {
        let item = ledger
            .plan
            .iter_mut()
            .find(|item| item.id == item_id(name))
            .unwrap();
        item.versions[0].due_day = None;
    }

    #[test]
    fn a_fixed_item_without_a_due_day_is_due_on_its_usual_day() {
        let mut ledger = normal();
        undated(&mut ledger, "Home insurance");
        // Paid on 22 Nov only: one month is not enough to know.
        assert_eq!(item(&december(&ledger), "Home insurance").due_on, None);
        ledger
            .txs
            .push(linked("Home insurance", "2026-10-21", 12_000));
        ledger.today = d("2026-12-21");
        let month = december(&ledger);
        let insurance = item(&month, "Home insurance");
        // The median of 21 Oct and 22 Nov.
        assert_eq!(insurance.due_on, Some(d("2026-12-21")));
        assert_eq!(insurance.status, ItemStatus::Due);
        ledger.today = d("2026-12-22");
        let month = december(&ledger);
        let insurance = item(&month, "Home insurance");
        assert_eq!(insurance.status, ItemStatus::Missing);
        assert_eq!(insurance.counted_minor, 12_000);
    }

    #[test]
    fn the_usual_day_counts_only_payments_before_the_period() {
        let mut ledger = normal();
        undated(&mut ledger, "Phone");
        // Paid on 5 Nov and 5 Dec: December's own payment does not count.
        assert_eq!(item(&december(&ledger), "Phone").due_on, None);
        // Transfers, ignored transactions and refunds are not payments.
        for flow in [Flow::Transfer, Flow::Ignored] {
            let mut moved = linked("Phone", "2026-10-05", 2_500);
            moved.flow = flow;
            ledger.txs.push(moved);
        }
        ledger.txs.push(linked("Phone", "2026-09-05", -2_500));
        assert_eq!(item(&december(&ledger), "Phone").due_on, None);
        ledger.txs.push(linked("Phone", "2026-10-06", 2_500));
        assert_eq!(
            item(&december(&ledger), "Phone").due_on,
            Some(d("2026-12-05"))
        );
    }

    #[test]
    fn a_due_day_in_the_plan_wins_over_the_usual_day() {
        let mut ledger = normal();
        ledger
            .txs
            .push(linked("Home insurance", "2026-10-10", 12_000));
        ledger
            .txs
            .push(linked("Home insurance", "2026-09-10", 12_000));
        let insurance = item(&december(&ledger), "Home insurance").clone();
        assert_eq!(insurance.due_on, Some(d("2026-12-22")));
    }

    #[test]
    fn a_fixed_item_never_paid_counts_nothing_at_close_and_is_flagged() {
        let november = normal().months().remove(0);
        let gym = item(&november, "Gym");
        assert_eq!(gym.status, ItemStatus::Missing);
        assert_eq!(gym.counted_minor, 0);
    }

    #[test]
    fn a_skipped_item_reserves_nothing() {
        let mut ledger = normal();
        let before = december(&ledger).cascade.free_now_minor;
        ledger.skips.push(Skip {
            plan_item: item_id("Home insurance"),
            day: d("2026-12-12"),
        });
        let month = december(&ledger);
        assert_eq!(item(&month, "Home insurance").status, ItemStatus::Skipped);
        assert_eq!(month.cascade.free_now_minor, before + 12_000);
        // Paid after all: the payment counts.
        ledger
            .txs
            .push(linked("Home insurance", "2026-12-18", 12_000));
        assert_eq!(december(&ledger).cascade.free_now_minor, before);
    }

    #[test]
    fn a_skipped_envelope_reserves_only_what_was_spent() {
        let mut ledger = normal();
        let before = december(&ledger);
        let spent = item(&before, "Personal").actual_minor;
        ledger.skips.push(Skip {
            plan_item: item_id("Personal"),
            day: d("2026-12-01"),
        });
        let month = december(&ledger);
        let personal = item(&month, "Personal");
        assert_eq!(personal.status, ItemStatus::Skipped);
        assert_eq!(personal.counted_minor, spent.min(8_000));
        assert_eq!(
            month.cascade.variable_minor,
            before.cascade.variable_minor - 8_000 + spent.min(8_000)
        );
        assert_eq!(
            month.cascade.free_now_minor,
            before.cascade.free_now_minor + 8_000 - spent.min(8_000)
        );
        sum_holds(&month.cascade);
    }

    // "Saving".

    #[test]
    fn saving_counts_its_plan_until_done() {
        let month = december(&normal());
        assert_eq!(item(&month, "Wise Jar").status, ItemStatus::Paid);
        assert_eq!(item(&month, "Emergency fund").status, ItemStatus::Due);
        assert_eq!(month.cascade.saving_minor, 30_000);
    }

    #[test]
    fn saving_linked_to_no_plan_item_still_counts_as_saving() {
        let mut ledger = normal();
        let before = december(&ledger).cascade;
        ledger.txs.push(saving("2026-12-10", 5_000));
        let after = december(&ledger).cascade;
        assert_eq!(after.other_saving_minor, 5_000);
        assert_eq!(after.saving_minor, before.saving_minor + 5_000);
        assert_eq!(after.unplanned_minor, before.unplanned_minor);
        assert_eq!(after.free_now_minor, before.free_now_minor - 5_000);
    }

    /// "Emergency fund" goes into the account `JAR` from December on.
    fn into_jar(ledger: &mut Ledger) {
        let fund = ledger
            .plan
            .iter_mut()
            .find(|item| item.id == item_id("Emergency fund"))
            .unwrap();
        let mut from_december = fund.versions[0].clone();
        from_december.applies_from = d("2026-11-27");
        from_december.account = Some(JAR);
        fund.versions.push(from_december);
    }

    const JAR: Uuid = Uuid::from_u128(0x5a7e);

    fn into(account: Uuid, on: &str, saved_minor: i64) -> Tx {
        Tx {
            saved_into: Some(account),
            ..saving(on, saved_minor)
        }
    }

    fn linked_by_account(ledger: &mut Ledger) {
        let found = ledger.items_by_account();
        for tx in &mut ledger.txs {
            tx.plan_item = tx.plan_item.or(found.get(&tx.id).copied());
        }
    }

    #[test]
    fn a_saving_into_the_account_of_an_item_is_that_item_done() {
        let mut ledger = normal();
        into_jar(&mut ledger);
        let before = december(&ledger).cascade;
        ledger.txs.push(into(JAR, "2026-12-10", 10_000));
        linked_by_account(&mut ledger);
        let month = december(&ledger);
        let fund = item(&month, "Emergency fund");
        assert_eq!(fund.status, ItemStatus::Paid);
        assert_eq!(fund.actual_minor, 10_000);
        // Reserved before, done now: the Saving line is the same.
        assert_eq!(month.cascade.saving_minor, before.saving_minor);
        assert_eq!(month.cascade.other_saving_minor, 0);
        assert_eq!(month.cascade.free_now_minor, before.free_now_minor);
        sum_holds(&month.cascade);
    }

    #[test]
    fn less_saved_than_planned_counts_what_was_saved_and_more_is_overrun() {
        let mut ledger = normal();
        into_jar(&mut ledger);
        let before = december(&ledger).cascade;
        ledger.txs.push(into(JAR, "2026-12-10", 4_000));
        linked_by_account(&mut ledger);
        let month = december(&ledger);
        assert_eq!(item(&month, "Emergency fund").counted_minor, 4_000);
        assert_eq!(month.cascade.saving_minor, before.saving_minor - 6_000);

        ledger.txs.push(into(JAR, "2026-12-12", 8_000));
        linked_by_account(&mut ledger);
        let month = december(&ledger);
        assert_eq!(item(&month, "Emergency fund").counted_minor, 10_000);
        assert_eq!(month.cascade.saving_minor, before.saving_minor);
        assert_eq!(month.cascade.overrun_minor, before.overrun_minor + 2_000);
        sum_holds(&month.cascade);
    }

    #[test]
    fn a_saving_into_another_account_or_before_the_version_is_not_the_item() {
        let mut ledger = normal();
        into_jar(&mut ledger);
        ledger
            .txs
            .push(into(Uuid::from_u128(0xbeef), "2026-12-10", 10_000));
        // November's plan has no account yet.
        ledger.txs.push(into(JAR, "2026-11-10", 10_000));
        let found = ledger.items_by_account();
        assert!(found.is_empty());
    }

    #[test]
    fn a_saving_linked_by_hand_keeps_its_item() {
        let mut ledger = normal();
        into_jar(&mut ledger);
        let mut by_hand = into(JAR, "2026-12-10", 10_000);
        by_hand.plan_item = Some(item_id("Wise Jar"));
        ledger.txs.push(by_hand);
        assert!(ledger.items_by_account().is_empty());
    }

    #[test]
    fn the_receiving_side_of_a_saving_is_not_counted_again() {
        let mut ledger = normal();
        let before = december(&ledger).cascade;
        let mut received = saving("2026-11-28", -20_000);
        received.on_savings_account = true;
        ledger.txs.push(received);
        assert_eq!(december(&ledger).cascade, before);
    }

    // "Variable".

    #[test]
    fn an_envelope_stays_reserved_in_full_while_open() {
        let month = december(&normal());
        let groceries = item(&month, "Groceries");
        assert_eq!(
            (groceries.actual_minor, groceries.counted_minor),
            (26_830, 40_000)
        );
        let eating_out = item(&month, "Eating out");
        assert_eq!(
            (eating_out.counted_minor, eating_out.over_minor),
            (12_000, 2_150)
        );
    }

    #[test]
    fn at_close_what_is_left_of_an_envelope_returns_to_free() {
        let november = normal().months().remove(0);
        let transport = item(&november, "Transport");
        assert_eq!(
            (transport.planned_minor, transport.counted_minor),
            (6_000, 4_130)
        );
        let groceries = item(&november, "Groceries");
        assert_eq!(
            (groceries.counted_minor, groceries.over_minor),
            (40_000, 5_500)
        );
    }

    // "Expected income", "Unplanned", refunds and transfers.

    #[test]
    fn expected_income_counts_only_once_it_arrives() {
        let mut ledger = normal();
        let before = december(&ledger).cascade;
        let mut bonus = ledger.plan[0].clone();
        bonus.id = item_id("Bonus");
        bonus.kind = PlanItemType::ExpectedIncome;
        bonus.versions[0].name = "Bonus".to_owned();
        ledger.plan.push(bonus);
        assert_eq!(
            december(&ledger).cascade.free_now_minor,
            before.free_now_minor
        );
        let mut arrived = credit("Northwind Ltd", "2026-12-16", 30_000);
        arrived.plan_item = Some(item_id("Bonus"));
        ledger.txs.push(arrived);
        let after = december(&ledger).cascade;
        assert_eq!(after.income_minor, before.income_minor + 30_000);
        assert_eq!(after.free_now_minor, before.free_now_minor + 30_000);
    }

    #[test]
    fn every_expense_without_a_plan_item_is_unplanned() {
        let mut ledger = normal();
        let before = december(&ledger).cascade;
        ledger.txs.push(expense("2026-12-18", 1_000));
        // Linked to an item that is not in the plan this month.
        let mut stray = expense("2026-12-18", 500);
        stray.plan_item = Some(item_id("Nothing like it"));
        ledger.txs.push(stray);
        let after = december(&ledger).cascade;
        assert_eq!(after.unplanned_minor, before.unplanned_minor + 1_500);
        assert_eq!(after.unplanned.len(), before.unplanned.len() + 2);
    }

    #[test]
    fn a_refund_reduces_the_line_it_belongs_to() {
        let mut ledger = normal();
        let before = december(&ledger).cascade;
        // Unplanned: an expense with a positive amount.
        ledger.txs.push(expense("2026-12-17", -2_400));
        // Planned: money back on an envelope, also before anyone marks its flow.
        let mut back = credit("Restaurant", "2026-12-17", 2_150);
        back.plan_item = Some(item_id("Eating out"));
        ledger.txs.push(back);
        let after = december(&ledger).cascade;
        assert_eq!(after.income_minor, before.income_minor);
        assert_eq!(after.unplanned_minor, before.unplanned_minor - 2_400);
        assert_eq!(after.overrun_minor, 0);
        assert_eq!(after.free_now_minor, before.free_now_minor + 4_550);
    }

    #[test]
    fn transfers_and_ignored_transactions_count_nowhere() {
        let mut ledger = normal();
        let before = december(&ledger).cascade;
        for flow in [Flow::Transfer, Flow::Ignored] {
            let mut out = expense("2026-12-10", 50_000);
            out.flow = flow;
            let mut back = credit("Alex", "2026-12-10", 50_000);
            back.flow = flow;
            back.plan_item = Some(item_id("Groceries"));
            ledger.txs.extend([out, back]);
        }
        assert_eq!(december(&ledger).cascade, before);
    }

    #[test]
    fn what_is_booked_after_today_has_not_happened() {
        let mut ledger = normal();
        let before = december(&ledger).cascade;
        ledger.txs.push(expense("2026-12-19", 50_000));
        assert_eq!(december(&ledger).cascade, before);
    }

    #[test]
    fn income_is_every_credit_of_the_period() {
        let mut ledger = normal();
        let first = ledger.months().remove(0).cascade;
        assert_eq!(first.income.len(), 2);
        // The day before the salary is still November.
        ledger.txs.push(credit("Marketplace", "2026-11-26", 1_000));
        let months = ledger.months();
        assert_eq!(months[0].cascade.income_minor, first.income_minor + 1_000);
        assert_eq!(months[1].cascade.income_minor, 249_500);
    }

    #[test]
    fn instalments_are_on_the_fixed_line_before_they_are_billed() {
        let mut ledger = normal();
        let before = ledger.months();
        in_instalments(
            &mut ledger,
            &[
                ("2026-11-20", 4_001),
                ("2026-12-05", 4_000),
                ("2026-12-24", 10_000),
                ("2027-01-24", 10_000),
                ("2027-01-05", 4_000),
                ("2027-02-24", 10_000),
            ],
        );
        let months = ledger.months();
        let (november, december) = (&months[0].cascade, &months[1].cascade);
        assert_eq!(november.instalments_minor, 4_001);
        assert_eq!(
            november.free_now_minor,
            before[0].cascade.free_now_minor - 4_001
        );
        assert_eq!(december.instalments_minor, 14_000);
        assert_eq!(december.instalments.len(), 2);
        assert_eq!(december.fixed_minor, before[1].cascade.fixed_minor + 14_000);
        assert_eq!(december.unplanned_minor, before[1].cascade.unplanned_minor);
        sum_holds(december);
        // January runs from the 27th to the 26th.
        assert_eq!(
            ledger.committed_next(),
            Some(Committed {
                count: 2,
                amount_minor: 14_000
            })
        );
    }

    #[test]
    fn an_instalment_counts_against_no_plan_item() {
        let mut ledger = normal();
        let before = december(&ledger).cascade;
        let one = linked("Groceries", "2026-12-10", 4_000);
        ledger.instalments.insert(one.id);
        ledger.txs.push(one);
        let after = december(&ledger).cascade;
        assert_eq!(after.items, before.items);
        assert_eq!(after.fixed_minor, before.fixed_minor + 4_000);
    }

    #[test]
    fn a_late_instalment_stays_expected_while_its_period_is_open() {
        let mut ledger = normal();
        ledger.to_come.push(expense("2026-12-10", 4_000));
        ledger.to_come.push(expense("2026-11-10", 4_000));
        let months = ledger.months();
        assert_eq!(months[1].cascade.instalments_minor, 4_000);
        assert_eq!(months[0].cascade.instalments_minor, 0, "it never came");
        assert_eq!(ledger.committed_next(), None);
    }
}

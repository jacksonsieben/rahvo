//! A month as the API sends it.

use std::collections::HashSet;

use api_types::{
    card::CardSignal,
    category::CategoryTotal,
    instalment::{CommittedNext, InstalmentOf, MonthInstalment},
    month as api,
};
use chrono::NaiveDate;
use rahvo_domain::month::{
    Month, Tx,
    carry::Carry,
    cascade::{Cascade, ItemLine, ItemStatus},
    period::{Ending, Period},
    plan::PlanItemType,
    rhythm::{Fall, ItemOutlook, Outlook, RhythmLine},
    salary::{Payer, suggest},
};
use uuid::Uuid;

use super::load::Loaded;
use crate::{
    ApiError,
    plan::{kind_to_api, repeat_to_api},
    record::api_kind,
};

/// The period holding `wanted`, or the open one, which says what is owed on the
/// `cards`.
pub(crate) fn view(
    loaded: &Loaded,
    cards: Vec<CardSignal>,
    wanted: Option<NaiveDate>,
) -> Result<api::MonthView, ApiError> {
    let months = loaded.ledger.months();
    let index = match wanted {
        _ if months.is_empty() => None,
        None => Some(months.len() - 1),
        Some(day) => Some(
            months
                .iter()
                .position(|month| month.period.contains(day))
                .ok_or_else(super::no_period)?,
        ),
    };
    Ok(api::MonthView {
        today: loaded.ledger.today,
        currency: loaded.currency.clone(),
        month: index.map(|index| month(loaded, cards, &months, index)),
    })
}

fn month(loaded: &Loaded, cards: Vec<CardSignal>, months: &[Month], index: usize) -> api::Month {
    let ledger = &loaded.ledger;
    let this = &months[index];
    let arrivals = loaded.arrivals();
    let open = !this.period.is_closed();
    // The open month and the one after it.
    let outlook = if open {
        ledger.outlook(2)
    } else {
        Outlook::default()
    };
    let previous = index.checked_sub(1).map(|before| &months[before]);
    let transactions = |ids: &[Uuid]| transactions(loaded, &arrivals, ids);
    let mut instalments: Vec<MonthInstalment> = this
        .cascade
        .instalments
        .iter()
        .filter_map(|id| loaded.instalments.get(id).cloned())
        .collect();
    instalments.sort_by_key(|one| (one.on, one.plan_id, one.number));

    api::Month {
        period: period(loaded, &this.period),
        previous: previous.map(closed),
        next: months.get(index + 1).map(|next| api::PeriodRef {
            start: next.period.start,
            month: next.period.month,
        }),
        just_closed: open
            && previous.is_some_and(|month| !month.carry_chosen)
            && nothing_spent(&this.cascade),
        cascade: cascade(
            &this.cascade,
            this.cascade
                .per_day_minor(this.period.days_left(ledger.today)),
        ),
        income: transactions(&this.cascade.income),
        items: this
            .cascade
            .items
            .iter()
            .map(|line| item(line, transactions(&line.payments)))
            .collect(),
        instalments,
        committed_next: open
            .then(|| ledger.committed_next())
            .flatten()
            .map(|next| CommittedNext {
                count: count(next.count),
                amount_minor: next.amount_minor,
            }),
        coming_next: outlook
            .coming_next()
            .map(|(item, fall)| coming_up(item, fall))
            .collect(),
        other_saving: transactions(&this.cascade.other_saving),
        taken_from_savings: transactions(&this.cascade.taken_from_savings),
        left_invested: left_invested(loaded, &this.period),
        unplanned: transactions(&this.cascade.unplanned),
        categories: category_totals(loaded, &this.period),
        signals: api::Signals {
            heavier: open
                .then(|| ledger.heavier(months))
                .flatten()
                .map(|heavier| api::Heavier {
                    so_far_minor: heavier.so_far_minor,
                    usual_minor: heavier.usual_minor,
                    day: heavier.day,
                }),
            missing: this.missing().map(|item| item.id).collect(),
            coming_up: outlook
                .coming_up(ledger.today)
                .map(|(item, _)| item.id)
                .collect(),
            suggestion: open.then(|| suggestion(loaded)).flatten(),
            cards: if open { cards } else { Vec::new() },
        },
        main_income: main_income(loaded),
        other_currencies: count(
            loaded
                .other_currencies
                .iter()
                .filter(|(_, tx)| this.period.contains(tx.booked_on))
                .count(),
        ),
        gaps: loaded
            .gaps
            .iter()
            .filter(|gap| gap.from_on <= this.period.end && gap.to_on >= this.period.start)
            .map(|gap| api::MonthGap {
                account: gap.account.clone(),
                from: gap.from_on,
                to: gap.to_on,
            })
            .collect(),
    }
}

/// In the order the categories are kept.
fn category_totals(loaded: &Loaded, period: &Period) -> Vec<CategoryTotal> {
    let totals = loaded.ledger.category_totals(period);
    loaded
        .ledger
        .categories
        .ids()
        .filter_map(|id| {
            Some(CategoryTotal {
                category: id.to_string(),
                total_minor: *totals.get(&id)?,
            })
        })
        .collect()
}

/// Neither an expense nor a saving yet; the salary itself doesn't count.
fn nothing_spent(cascade: &Cascade) -> bool {
    cascade.unplanned.is_empty()
        && cascade.other_saving.is_empty()
        && cascade
            .items
            .iter()
            .all(|item| item.kind == PlanItemType::ExpectedIncome || item.payments.is_empty())
}

pub(crate) fn period(loaded: &Loaded, period: &Period) -> api::Period {
    let today = loaded.ledger.today;
    let open = !period.is_closed();
    api::Period {
        start: period.start,
        end: period.end,
        month: period.month,
        ending: match period.ending {
            Ending::Closed => api::PeriodEnding::Closed,
            Ending::Salary { .. } => api::PeriodEnding::Salary,
            Ending::CalendarMonth => api::PeriodEnding::CalendarMonth,
        },
        days: period.len_days(),
        day: open.then(|| period.day_number(today)),
        days_left: period.days_left(today),
        expected: match period.ending {
            Ending::Salary { expected, late } => Some(api::ExpectedIncome {
                on: expected.on,
                from: expected.from,
                to: expected.to,
                late,
            }),
            _ => None,
        },
        start_set: loaded
            .ledger
            .start_overrides
            .iter()
            .any(|moved| moved.starts_on == period.start),
    }
}

fn closed(month: &Month) -> api::ClosedPeriod {
    api::ClosedPeriod {
        start: month.period.start,
        end: month.period.end,
        month: month.period.month,
        result_minor: month.cascade.free_now_minor,
        carry: match month.carry {
            Carry::All => api::Carry::All,
            Carry::Nothing => api::Carry::Nothing,
            Carry::Part(amount_minor) => api::Carry::Part { amount_minor },
        },
    }
}

fn cascade(cascade: &Cascade, per_day_minor: Option<i64>) -> api::Cascade {
    api::Cascade {
        income_minor: cascade.income_minor,
        carried_minor: cascade.carried_minor,
        fixed_minor: cascade.fixed_minor,
        instalments_minor: cascade.instalments_minor,
        saving_minor: cascade.saving_minor,
        taken_from_savings_minor: cascade.taken_from_savings_minor,
        variable_minor: cascade.variable_minor,
        free_to_spend_minor: cascade.free_to_spend_minor,
        unplanned_minor: cascade.unplanned_minor,
        overrun_minor: cascade.overrun_minor,
        pending_minor: cascade.pending_minor,
        pending_count: u32::try_from(cascade.pending_count).unwrap_or(u32::MAX),
        free_now_minor: cascade.free_now_minor,
        per_day_minor,
    }
}

fn item(line: &ItemLine, payments: Vec<api::MonthTransaction>) -> api::MonthItem {
    api::MonthItem {
        id: line.id,
        kind: kind_to_api(line.kind),
        name: line.name.clone(),
        planned_minor: line.planned_minor,
        actual_minor: line.actual_minor,
        counted_minor: line.counted_minor,
        over_minor: line.over_minor,
        status: match line.status {
            ItemStatus::Paid => api::ItemStatus::Paid,
            ItemStatus::Due => api::ItemStatus::Due,
            ItemStatus::Missing => api::ItemStatus::Missing,
            ItemStatus::Skipped => api::ItemStatus::Skipped,
            ItemStatus::Envelope => api::ItemStatus::Envelope,
            ItemStatus::PutAside => api::ItemStatus::PutAside,
            ItemStatus::Moved => api::ItemStatus::Moved,
            ItemStatus::Ended => api::ItemStatus::Ended,
        },
        due_on: line.due_on,
        last_payment_on: line.last_payment_on,
        payments,
        rhythm: line.rhythm.as_ref().map(rhythm),
    }
}

fn window((on, until): (NaiveDate, NaiveDate)) -> api::Window {
    api::Window { on, until }
}

fn rhythm(of: &RhythmLine) -> api::ItemRhythm {
    api::ItemRhythm {
        repeat: of.rhythm.as_ref().map(repeat_to_api),
        amount_minor: of.amount_minor,
        until: of.until,
        before_minor: of.before_minor,
        part: of.part.map(|part| api::ItemPart {
            amount_minor: part.minor,
            put_aside_minor: part.put_aside_minor,
            due: window((part.on, part.until)),
        }),
        next: of.next.map(window),
        last_paid_on: of.last_paid_on,
    }
}

fn coming_up(item: &ItemOutlook, fall: &Fall) -> api::ComingUp {
    api::ComingUp {
        id: item.id,
        kind: kind_to_api(item.kind),
        name: item.name.clone(),
        amount_minor: fall.amount_minor,
        due: window((fall.on, fall.until)),
        put_aside_minor: fall.put_aside_minor,
    }
}

pub(crate) fn transactions(
    loaded: &Loaded,
    arrivals: &HashSet<Uuid>,
    ids: &[Uuid],
) -> Vec<api::MonthTransaction> {
    loaded
        .ledger
        .txs
        .iter()
        .filter(|tx| ids.contains(&tx.id))
        .map(|tx| transaction(loaded, tx, arrivals.contains(&tx.id)))
        .collect()
}

pub(crate) fn transaction(loaded: &Loaded, tx: &Tx, main_income: bool) -> api::MonthTransaction {
    let label = loaded.labels.get(&tx.id);
    let instalment = loaded.instalments.get(&tx.id);
    api::MonthTransaction {
        id: instalment.map_or(tx.id, |one| one.transaction_id),
        booked_on: tx.booked_on,
        amount_minor: tx.amount_minor,
        name: label.map(|label| label.name.clone()).unwrap_or_default(),
        account: label.map(|label| label.account.clone()).unwrap_or_default(),
        main_income,
        category: tx.category.map(|id| id.to_string()),
        other_side: label
            .and_then(|label| label.other_side.clone())
            .map(|side| api::OtherSide {
                account_id: side.account_id,
                account: side.account,
                kind: api_kind(side.kind),
                booked_on: side.booked_on,
                amount_minor: side.amount_minor,
                currency: side.currency,
            }),
        instalment: instalment.map(|one| InstalmentOf {
            plan_id: one.plan_id,
            number: one.number,
            count: count(one.states.len()),
        }),
    }
}

/// The dividends and interest of a period, by account.
fn left_invested(loaded: &Loaded, period: &Period) -> Vec<api::LeftInvested> {
    let mut accounts: Vec<api::LeftInvested> = Vec::new();
    for paid in loaded.kept.iter().filter(|p| period.contains(p.booked_on)) {
        match accounts
            .iter_mut()
            .find(|a| a.account_id == paid.account_id)
        {
            Some(account) => account.amount_minor += paid.amount_minor,
            None => accounts.push(api::LeftInvested {
                account_id: paid.account_id,
                account: paid.account.clone(),
                amount_minor: paid.amount_minor,
            }),
        }
    }
    accounts
}

fn suggestion(loaded: &Loaded) -> Option<api::IncomeSuggestion> {
    let ledger = &loaded.ledger;
    if ledger.main_income.is_some() {
        return None;
    }
    let found = suggest(&ledger.txs, ledger.today, &loaded.declined)?;
    Some(api::IncomeSuggestion {
        transaction_id: found.arrivals.first()?.0,
        payer: payer_name(&found.payer),
        account: described_on(loaded, &found.payer),
        amount_minor: found.amount_minor,
        arrived_on: found.arrivals.iter().map(|(_, on)| *on).collect(),
    })
}

fn main_income(loaded: &Loaded) -> Option<api::MainIncome> {
    let habit = loaded.ledger.salary_habit()?;
    let source = loaded.ledger.main_income.as_ref()?;
    Some(api::MainIncome {
        payer: payer_name(&source.payer),
        account: described_on(loaded, &source.payer),
        from_minor: habit.from_minor,
        to_minor: habit.to_minor,
        day: habit.day,
        arrived_on: habit.arrivals,
    })
}

fn payer_name(payer: &Payer) -> String {
    match payer.described() {
        Some((description, _)) => description,
        None => payer
            .name
            .clone()
            .or_else(|| payer.iban.clone())
            .unwrap_or_default(),
    }
}

/// The name of the account a payer nobody named is known on.
fn described_on(loaded: &Loaded, payer: &Payer) -> Option<String> {
    let (_, account) = payer.described()?;
    loaded
        .ledger
        .txs
        .iter()
        .filter(|tx| tx.payer.account == Some(account))
        .find_map(|tx| loaded.labels.get(&tx.id))
        .map(|label| label.account.clone())
}

pub(crate) fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

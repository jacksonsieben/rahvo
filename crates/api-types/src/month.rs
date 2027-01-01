//! The month (docs/spec/04-month.md) and what it is made of: accounts,
//! transactions and plan items. Amounts are integers in minor units (cents) and
//! dates are `YYYY-MM-DD`.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::{
    bank::AccountGap,
    card::{CardAccount, CardSettings, CardSignal},
    category::{CategorySuggestion, CategoryTotal, given},
    instalment::{CommittedNext, InstalmentOf, InstalmentsEnd, MonthInstalment, NewInstalments},
    review::{ReviewAnswer, ReviewTransaction, TransferSignal},
};

/// Body of `GET /api/month`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct MonthView {
    /// The day the figures are for.
    #[ts(type = "string")]
    pub today: NaiveDate,
    /// The one currency every amount here is in (`EUR`).
    pub currency: String,
    /// Null while the user has no transaction and no plan item.
    pub month: Option<Month>,
}

/// One period, with everything behind its figures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Month {
    pub period: Period,
    /// The period before this one, whose result this one carries.
    pub previous: Option<ClosedPeriod>,
    pub next: Option<PeriodRef>,
    /// The period before has closed, nothing was spent in this one yet and what
    /// to carry was not chosen: the moment to choose it.
    pub just_closed: bool,
    pub cascade: Cascade,
    /// Money in, oldest first.
    pub income: Vec<MonthTransaction>,
    pub items: Vec<MonthItem>,
    /// The instalments of card purchases on the Fixed line, oldest first; in an
    /// open month, the ones to come too.
    pub instalments: Vec<MonthInstalment>,
    /// Of the month after the open one. Null when nothing is, and in a closed
    /// month.
    pub committed_next: Option<CommittedNext>,
    /// What falls in the month after the open one, of the items that don't come
    /// every month; none in a closed month.
    pub coming_next: Vec<ComingUp>,
    /// Savings linked to no plan item: they count on the Saving line.
    pub other_saving: Vec<MonthTransaction>,
    /// Money taken out of investments to spend: it lowers the Saving line. One
    /// side of each transfer, the one that left when Rahvo has it.
    pub taken_from_savings: Vec<MonthTransaction>,
    /// The dividends and interest that stayed in each investment account. Not in
    /// any figure here.
    pub left_invested: Vec<LeftInvested>,
    /// Expenses linked to no plan item.
    pub unplanned: Vec<MonthTransaction>,
    /// The categories that count something this month.
    pub categories: Vec<CategoryTotal>,
    pub signals: Signals,
    pub main_income: Option<MainIncome>,
    /// Transactions of this period in another currency, left out of the figures.
    pub other_currencies: u32,
    /// Days of this period that the bank of an account never gave.
    pub gaps: Vec<MonthGap>,
}

/// Days missing from an account that counts in the month, both included. They
/// may begin before the period or end after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct MonthGap {
    /// The account's name.
    pub account: String,
    #[ts(type = "string")]
    pub from: NaiveDate,
    #[ts(type = "string")]
    pub to: NaiveDate,
}

/// What an investment account was paid in a period, and kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct LeftInvested {
    pub account_id: Uuid,
    /// The account's name.
    pub account: String,
    /// Dividends and interest.
    #[ts(type = "number")]
    pub amount_minor: i64,
}

/// From one arrival of the main income to the day before the next, or a
/// calendar month until a main income is confirmed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Period {
    #[ts(type = "string")]
    pub start: NaiveDate,
    /// The last day: the real one when closed, else the one expected.
    #[ts(type = "string")]
    pub end: NaiveDate,
    /// The 1st of the calendar month it is named after.
    #[ts(type = "string")]
    pub month: NaiveDate,
    pub ending: PeriodEnding,
    /// Days from `start` to `end`.
    #[ts(type = "number")]
    pub days: i64,
    /// Which day of the period today is; null when closed.
    #[ts(type = "number | null")]
    pub day: Option<i64>,
    /// Days to the salary or to the month's end; null when closed, and when the
    /// expected day has come and the salary has not.
    #[ts(type = "number | null")]
    pub days_left: Option<i64>,
    /// When the salary is expected; null when closed or without a main income.
    pub expected: Option<ExpectedIncome>,
    /// The user set this start.
    pub start_set: bool,
}

/// What ends a period.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum PeriodEnding {
    /// It ended already.
    Closed,
    /// Open until the salary arrives.
    Salary,
    /// Open until the calendar month ends.
    CalendarMonth,
}

/// The next salary: the day, and the window that is still on time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ExpectedIncome {
    #[ts(type = "string")]
    pub on: NaiveDate,
    #[ts(type = "string")]
    pub from: NaiveDate,
    #[ts(type = "string")]
    pub to: NaiveDate,
    /// Three days have passed since the window ended.
    pub late: bool,
}

/// Enough of a period to name it and open it (`GET /api/month?period=<start>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct PeriodRef {
    #[ts(type = "string")]
    pub start: NaiveDate,
    #[ts(type = "string")]
    pub month: NaiveDate,
}

/// A closed period and what happens to its result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ClosedPeriod {
    #[ts(type = "string")]
    pub start: NaiveDate,
    #[ts(type = "string")]
    pub end: NaiveDate,
    #[ts(type = "string")]
    pub month: NaiveDate,
    /// Its free now when it closed.
    #[ts(type = "number")]
    pub result_minor: i64,
    pub carry: Carry,
}

/// How much of a closed period's result goes into the next. Also the body of
/// `PUT /api/periods/{day}/carry`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum Carry {
    All,
    Nothing,
    /// This much of it, without a sign.
    Part {
        #[ts(type = "number")]
        amount_minor: i64,
    },
}

/// The lines, from what came in to what is free now. Spending and saving are
/// positive: the screen subtracts them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Cascade {
    #[ts(type = "number")]
    pub income_minor: i64,
    /// Null in the first period: there is none before it.
    #[ts(type = "number | null")]
    pub carried_minor: Option<i64>,
    #[ts(type = "number")]
    pub fixed_minor: i64,
    /// The part of `fixed_minor` that is instalments of card purchases.
    #[ts(type = "number")]
    pub instalments_minor: i64,
    /// What was taken from savings is already off it: it may be negative.
    #[ts(type = "number")]
    pub saving_minor: i64,
    /// Taken out of investments to spend, positive.
    #[ts(type = "number")]
    pub taken_from_savings_minor: i64,
    #[ts(type = "number")]
    pub variable_minor: i64,
    #[ts(type = "number")]
    pub free_to_spend_minor: i64,
    #[ts(type = "number")]
    pub unplanned_minor: i64,
    #[ts(type = "number")]
    pub overrun_minor: i64,
    /// Not booked yet at the bank, spending positive: an estimate, already
    /// counted in `free_now_minor`. Zero once closed.
    #[ts(type = "number")]
    pub pending_minor: i64,
    pub pending_count: u32,
    /// The result, once closed. May be negative.
    #[ts(type = "number")]
    pub free_now_minor: i64,
    /// Null when nothing is free, and when there is no end date to count to.
    #[ts(type = "number | null")]
    pub per_day_minor: Option<i64>,
}

/// A transaction as a line of the month shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct MonthTransaction {
    pub id: Uuid,
    #[ts(type = "string")]
    pub booked_on: NaiveDate,
    /// Negative is money out.
    #[ts(type = "number")]
    pub amount_minor: i64,
    /// Who it was with, else its description; may be empty.
    pub name: String,
    /// The account's name.
    pub account: String,
    /// An arrival of the main income.
    pub main_income: bool,
    /// The category it counts in.
    pub category: Option<String>,
    /// The other side of a transfer; null when it is none.
    pub other_side: Option<OtherSide>,
    /// Set when it is one instalment: `id` is then the purchase it comes from,
    /// which may be on several lines.
    pub instalment: Option<InstalmentOf>,
}

/// Where the money of a transfer went, or came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct OtherSide {
    pub account_id: Uuid,
    /// The account's name.
    pub account: String,
    pub kind: AccountKind,
    /// When it was booked there and how much; null while it isn't seen there.
    #[ts(type = "string | null")]
    pub booked_on: Option<NaiveDate>,
    #[ts(type = "number | null")]
    pub amount_minor: Option<i64>,
    pub currency: String,
}

/// A plan item in one period.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct MonthItem {
    pub id: Uuid,
    #[serde(rename = "type")]
    pub kind: PlanItemType,
    pub name: String,
    #[ts(type = "number")]
    pub planned_minor: i64,
    /// What was spent or put aside; refunds reduce it.
    #[ts(type = "number")]
    pub actual_minor: i64,
    /// What it takes on its own line, at most what was planned.
    #[ts(type = "number")]
    pub counted_minor: i64,
    /// What went over the plan: on the Overrun line only.
    #[ts(type = "number")]
    pub over_minor: i64,
    pub status: ItemStatus,
    #[ts(type = "string | null")]
    pub due_on: Option<NaiveDate>,
    #[ts(type = "string | null")]
    pub last_payment_on: Option<NaiveDate>,
    /// The transactions linked to it in this period, oldest first; refunds too.
    pub payments: Vec<MonthTransaction>,
    /// Of an item that doesn't come every month, or that gives back what it had
    /// put aside while it didn't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rhythm: Option<ItemRhythm>,
}

/// How often a plan item comes, when it isn't every month, and the date that goes
/// with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum Repeat {
    /// On the same day every so many months; 12 is every year.
    EveryMonths {
        every: u32,
        /// The next time.
        #[ts(type = "string")]
        on: NaiveDate,
    },
    /// So many weeks after the last payment.
    EveryWeeks {
        every: u32,
        /// The next time, until there is a payment.
        #[ts(type = "string")]
        on: NaiveDate,
    },
    /// Between so many and so many weeks after the last payment.
    AboutWeeks {
        every: u32,
        to: u32,
        /// The last time, until there is a payment.
        #[ts(type = "string")]
        on: NaiveDate,
    },
    /// Only on its date.
    Once {
        #[ts(type = "string")]
        on: NaiveDate,
    },
}

/// What a period has of an item that doesn't come every month.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ItemRhythm {
    /// Null when it comes every month now, or has ended, and only gives back what
    /// it had put aside.
    pub repeat: Option<Repeat>,
    /// Each time.
    #[ts(type = "number")]
    pub amount_minor: i64,
    /// The last day it may come, when `due_on` is the first one.
    #[ts(type = "string | null")]
    pub until: Option<NaiveDate>,
    /// Put aside in the periods before for what this one pays or gives back: it
    /// counted there.
    #[ts(type = "number")]
    pub before_minor: i64,
    /// Put aside in this period for the next time.
    pub part: Option<ItemPart>,
    /// The next time after this period.
    pub next: Option<Window>,
    /// The last payment of it, in this period or before.
    #[ts(type = "string | null")]
    pub last_paid_on: Option<NaiveDate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ItemPart {
    #[ts(type = "number")]
    pub amount_minor: i64,
    /// So far, this part too.
    #[ts(type = "number")]
    pub put_aside_minor: i64,
    pub due: Window,
}

/// The days something comes between: the same one twice when its date is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Window {
    #[ts(type = "string")]
    pub on: NaiveDate,
    #[ts(type = "string")]
    pub until: NaiveDate,
}

/// What falls in the month after the open one, of the items that don't come every
/// month.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ComingUp {
    /// The plan item.
    pub id: Uuid,
    #[serde(rename = "type")]
    pub kind: PlanItemType,
    pub name: String,
    #[ts(type = "number")]
    pub amount_minor: i64,
    pub due: Window,
    #[ts(type = "number")]
    pub put_aside_minor: i64,
}

/// Body of `GET /api/plan-items/outlook`: the next twelve months, the open one
/// first, and what falls in them of the items that don't come every month.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct PlanOutlook {
    pub months: Vec<PeriodRef>,
    pub items: Vec<PlanItemOutlook>,
    /// One-off items paid, or that won't happen: they have left the plan, and stay
    /// in the months they had.
    pub finished: Vec<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct PlanItemOutlook {
    pub id: Uuid,
    #[serde(rename = "type")]
    pub kind: PlanItemType,
    pub name: String,
    pub repeat: Repeat,
    pub spread: bool,
    #[ts(type = "number")]
    pub amount_minor: i64,
    #[ts(type = "string | null")]
    pub last_paid_on: Option<NaiveDate>,
    /// The next one to be paid.
    pub next: Option<Occurrence>,
    pub occurrences: Vec<Occurrence>,
    /// What each of the months puts aside.
    #[ts(type = "Array<number>")]
    pub parts_minor: Vec<i64>,
}

/// One time an item comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Occurrence {
    /// Which of the months it falls in, from 0. Null when it is after them.
    pub month: Option<u32>,
    pub due: Window,
    #[ts(type = "number")]
    pub amount_minor: i64,
    pub paid: bool,
    /// So far, with the open month's part.
    #[ts(type = "number")]
    pub put_aside_minor: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum PlanItemType {
    /// An expense the user commits to.
    Fixed,
    /// Money the user commits to put aside.
    Saving,
    /// An envelope for spending.
    Variable,
    /// Money the user expects; never counted before it arrives.
    ExpectedIncome,
}

/// Where a plan item stands in a period.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum ItemStatus {
    Paid,
    Due,
    /// Its day passed, or the period closed, with no payment.
    Missing,
    Skipped,
    /// An envelope, or money expected: nothing to pay off.
    Envelope,
    /// Comes in a later period: only a part is put aside in this one.
    PutAside,
    /// The period closed without it: it is still expected, in the next one.
    Moved,
    /// No longer in the plan: what it had put aside came back.
    Ended,
}

/// What the screen points out; each is null or empty when there is nothing to say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Signals {
    pub heavier: Option<Heavier>,
    /// The fixed items whose usual day passed with no payment, and the ones of any
    /// type that don't come every month and are late.
    pub missing: Vec<Uuid>,
    /// Which of `coming_next` to point out: in the last days of the open period,
    /// the ones worth it.
    pub coming_up: Vec<Uuid>,
    /// A payer that looks like a salary, while no main income is confirmed.
    pub suggestion: Option<IncomeSuggestion>,
    /// The credit cards with something to pay; none in a closed period.
    pub cards: Vec<CardSignal>,
}

/// More was spent outside the plan than usual by this day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Heavier {
    /// Unplanned and overrun so far.
    #[ts(type = "number")]
    pub so_far_minor: i64,
    /// The median of the last closed periods at the same day.
    #[ts(type = "number")]
    pub usual_minor: i64,
    #[ts(type = "number")]
    pub day: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct IncomeSuggestion {
    /// The newest arrival: what `PUT /api/main-income` takes to confirm it.
    pub transaction_id: Uuid,
    /// The payer's name, or the description of its credits when `account` is set.
    pub payer: String,
    /// Set when the bank names no payer: the credits are known by `payer`, their
    /// description, on this account (its name).
    pub account: Option<String>,
    #[ts(type = "number")]
    pub amount_minor: i64,
    /// Newest first.
    #[ts(type = "string[]")]
    pub arrived_on: Vec<NaiveDate>,
}

/// The confirmed salary and what an arrival of it looks like.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct MainIncome {
    /// The payer's name, or the description of its credits when `account` is set.
    pub payer: String,
    /// Set when the bank names no payer: the credits are known by `payer`, their
    /// description, on this account (its name).
    pub account: Option<String>,
    #[ts(type = "number")]
    pub from_minor: i64,
    #[ts(type = "number")]
    pub to_minor: i64,
    /// Around this day of the month, 1 to 31.
    pub day: u32,
    /// The last arrivals, oldest first, at most six.
    #[ts(type = "string[]")]
    pub arrived_on: Vec<NaiveDate>,
}

/// Body of `PUT /api/main-income` ("yes, it is my salary") and of
/// `POST /api/main-income/declined` ("no"): one credit from that payer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct MainIncomeRequest {
    pub transaction_id: Uuid,
}

/// Body of `PUT /api/period-starts/{day}`: a period starts on that day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct PeriodStartRequest {
    /// The start it moves. Null: the nearest one less than half a month away,
    /// if any.
    #[ts(type = "string | null")]
    pub replaces: Option<NaiveDate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum AccountKind {
    Checking,
    Savings,
    Investment,
    CreditCard,
    /// A meal card (Edenred Refeição): only a connection adds one.
    MealCard,
}

/// A place where money sits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Account {
    pub id: Uuid,
    pub name: String,
    pub kind: AccountKind,
    pub currency: String,
    /// Kept by hand: transactions can be written on it.
    pub by_hand: bool,
    /// The bank connection it is synced from; null when kept by hand.
    pub connection_id: Option<Uuid>,
    /// Whether it counts in the month. An untracked account is still synced.
    pub tracked: bool,
    /// As the bank gives it, or null.
    pub iban: Option<String>,
    /// What it holds now; null while no balance was ever given. Below zero is
    /// what is owed on a credit card.
    #[ts(type = "number | null")]
    pub balance_minor: Option<i64>,
    /// How many transactions it has, without the deleted ones.
    pub transactions: u32,
    #[ts(type = "string | null")]
    pub last_booked_on: Option<NaiveDate>,
    /// Not booked yet, as the bank reported at the last sync.
    pub pending: u32,
    /// The earliest day its history is known from; null before its first sync
    /// and when kept by hand.
    #[ts(type = "string | null")]
    pub history_start: Option<NaiveDate>,
    /// What the bank reported at the last sync minus what Rahvo derived: not
    /// zero, a transaction is missing or doubled. Null when not checked.
    #[ts(type = "number | null")]
    pub balance_off_minor: Option<i64>,
    /// False: its connection was renewed without it, so it no longer syncs.
    pub shared: bool,
    /// Days missing from its history, oldest first.
    pub gaps: Vec<AccountGap>,
    /// What a Trading 212 account is worth, once read. Null for any other.
    pub investment: Option<InvestmentValue>,
    /// Only for a credit card.
    pub card: Option<CardAccount>,
}

/// What an investment account is worth, in the account's currency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct InvestmentValue {
    /// When it was read: markets move, so it is only true as of then.
    #[ts(type = "string")]
    pub read_at: DateTime<Utc>,
    #[ts(type = "number")]
    pub cash_minor: i64,
    #[ts(type = "number")]
    pub invested_minor: i64,
    /// How many different holdings it has.
    pub holdings: u32,
}

/// Body of `POST /api/accounts`: an account kept by hand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct NewAccount {
    pub name: String,
    pub kind: AccountKind,
    /// Three letters (`EUR`).
    pub currency: String,
    /// What is in it today; without it the account shows no balance.
    #[ts(type = "number | null")]
    pub balance_minor: Option<i64>,
    /// Money to and from this IBAN is then a transfer, though nothing is
    /// written on the account.
    #[serde(default)]
    #[ts(optional)]
    pub iban: Option<String>,
    /// Only for a credit card.
    #[serde(default)]
    #[ts(optional)]
    pub card: Option<CardSettings>,
}

/// What a transaction is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum Flow {
    Income,
    Expense,
    /// Between two of the user's accounts.
    Transfer,
    /// Into a savings or investment account. Worked out, not set by hand.
    Saving,
    Ignored,
}

/// An item of `GET /api/transactions`, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct Transaction {
    pub id: Uuid,
    pub account_id: Uuid,
    /// Written by hand, so it can be edited and deleted.
    pub manual: bool,
    /// Deleted by the user: it doesn't count, and can be brought back.
    pub deleted: bool,
    /// An arrival of the main income.
    pub main_income: bool,
    #[ts(type = "string")]
    pub booked_on: NaiveDate,
    #[ts(type = "number")]
    pub amount_minor: i64,
    pub currency: String,
    pub description: String,
    pub counterparty_name: Option<String>,
    pub flow: Flow,
    /// The plan item it was linked to by itself.
    pub plan_item_id: Option<Uuid>,
    /// The user said it is in no plan item, though one covers its category.
    pub outside_plan: bool,
    /// The plan item it counts against because of its category or, a saving,
    /// the account it went into, when neither of the two above says otherwise.
    pub category_item_id: Option<Uuid>,
    /// The category it counts in.
    pub category: Option<String>,
    /// A category it was given that doesn't count, because of what the
    /// transaction is now.
    pub idle_category: Option<String>,
    /// The rule that gave it its category, when the user chose none.
    pub category_rule_id: Option<Uuid>,
    /// The category Rahvo found: `category` too when it is accepted, else only a
    /// question.
    pub suggestion: Option<CategorySuggestion>,
    /// The other side, when it is one of a transfer between the user's accounts.
    pub transfer: Option<TransactionTransfer>,
    /// What Edenred says besides of a movement of a meal card. Absent for any
    /// other transaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub meal_card: Option<MealCardMovement>,
}

/// A movement of a meal card, as Edenred gives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct MealCardMovement {
    /// When it happened, to the millisecond: the order of a day's movements.
    #[ts(type = "string")]
    pub at: DateTime<Utc>,
    /// What was on the card after it.
    #[ts(type = "number")]
    pub balance_minor: i64,
    /// The shop's merchant category code; null for a top-up.
    pub mcc: Option<String>,
}

/// The other side of a transfer, as seen from one of its transactions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct TransactionTransfer {
    /// The account the money went to, or came from.
    pub account_id: Uuid,
    /// The transaction there; null when that account shows none, or none yet.
    pub transaction_id: Option<Uuid>,
    #[ts(type = "string | null")]
    pub booked_on: Option<NaiveDate>,
    /// Matched by Rahvo, without asking.
    pub auto: bool,
    /// The rule that matched it.
    pub rule_id: Option<Uuid>,
    /// It left for a synced account and hasn't shown up there yet.
    pub in_transit: bool,
    /// How sure the match is, in percent; null when the user made it.
    pub confidence_pct: Option<u32>,
}

/// Answer of `GET /api/transactions/{id}/transfer`: why Rahvo took two
/// transactions for one movement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct TransferWhy {
    /// How sure it is, in percent; at most 100, whatever the reasons add up to.
    pub confidence_pct: u32,
    pub reasons: Vec<TransferReason>,
    /// The statement it pays, when it is the payment of a card.
    pub statement: Option<PaidStatement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct TransferReason {
    pub why: TransferSignal,
    /// What it adds, in percent; below zero it takes away.
    pub pct: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct PaidStatement {
    pub account_id: Uuid,
    /// The month it is named after, by its 1st day.
    #[ts(type = "string")]
    pub month: NaiveDate,
    #[ts(type = "number")]
    pub total_minor: i64,
}

/// Answer of `DELETE /api/transactions/{id}/transfer`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct TransferUndone {
    /// What `DELETE /api/transfers/rejected/{id}` takes back; null when the user
    /// had made the transfer.
    pub rejection_id: Option<Uuid>,
}

/// An item of `GET /api/transfers/rejected`: two of the first three are no two
/// sides of a transfer; or `iban`, alone, is no account of the user's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct RejectedTransfer {
    pub id: Uuid,
    pub debit: Option<ReviewTransaction>,
    pub credit: Option<ReviewTransaction>,
    /// The account that stands for the side without a transaction.
    pub account_id: Option<Uuid>,
    pub iban: Option<String>,
    #[ts(type = "string")]
    pub rejected_at: DateTime<Utc>,
}

/// Body of `POST /api/transactions` and `PUT /api/transactions/{id}`, in the
/// account's currency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct NewTransaction {
    pub account_id: Uuid,
    #[ts(type = "string")]
    pub booked_on: NaiveDate,
    /// Negative is money out.
    #[ts(type = "number")]
    pub amount_minor: i64,
    pub description: String,
    pub counterparty_name: Option<String>,
    pub plan_item_id: Option<Uuid>,
    /// It counts against no plan item, even if one covers its category.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub outside_plan: bool,
    /// What it is, when it is not the default (out: expense, in: income);
    /// `saving` is refused.
    pub flow: Option<Flow>,
    /// Null for none. Left out, an edited transaction keeps the one it had.
    #[serde(
        default,
        deserialize_with = "given",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional, type = "string | null")]
    pub category: Option<Option<String>>,
}

/// What happened to a transaction written by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum TransactionEventKind {
    Written,
    Edited,
    Deleted,
    Restored,
}

/// An item of `GET /api/transactions/{id}/history`, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct TransactionEvent {
    pub kind: TransactionEventKind,
    /// When, in RFC 3339.
    #[ts(type = "string")]
    pub at: DateTime<Utc>,
    /// The transaction as it was from then on.
    pub transaction: Transaction,
}

/// Body of `PUT /api/transactions/{id}/flow`; `saving` is refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct FlowRequest {
    pub flow: Flow,
}

/// Body of `PUT /api/transactions/{id}/plan-item`; null unlinks it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct PlanItemLinkRequest {
    pub plan_item_id: Option<Uuid>,
    /// Without a plan item: in none, even if one covers its category.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub outside_plan: bool,
}

/// An item of `GET /api/plan-items`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct PlanItem {
    pub id: Uuid,
    #[serde(rename = "type")]
    pub kind: PlanItemType,
    /// Oldest first.
    pub versions: Vec<PlanItemVersion>,
}

/// What a plan item is from one period on. Also the body of
/// `POST /api/plan-items/{id}/versions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct PlanItemVersion {
    /// Holds from the period that starts around this day.
    #[ts(type = "string")]
    pub applies_from: NaiveDate,
    pub name: String,
    #[ts(type = "number")]
    pub amount_minor: i64,
    /// Roughly when in the month, 1 to 31.
    pub due_day: Option<u32>,
    /// False ends the item.
    pub active: bool,
    /// The categories whose transactions count against it. A parent stands for
    /// its children too.
    #[serde(default)]
    pub categories: Vec<String>,
    /// Of a saving item: the savings or investment account the money goes into.
    /// What is saved into it counts against the item.
    #[serde(default)]
    pub account_id: Option<Uuid>,
    /// Written by `history_from`, for months from before the user had a plan.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub before_plan: bool,
    /// How often it comes. Null, or left out: every month.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repeat: Option<Repeat>,
    /// Of a fixed or variable item that comes again, but not every month: whether a
    /// part is put aside every month, instead of all of it in the month it comes.
    /// Left out: yes from every three months on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub spread: Option<bool>,
}

/// Body of `PUT /api/plan-items/{id}/versions`: all of them, at least one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct PlanItemVersions {
    pub versions: Vec<PlanItemVersion>,
    /// Also holds, as the last version has it, in the months from before the
    /// user had a plan, from the one holding this day: one of
    /// `GET /api/plan-items/history`.
    #[serde(default)]
    #[ts(optional, type = "string | null")]
    pub history_from: Option<NaiveDate>,
}

/// Body of `GET /api/plan-items/history`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct PlanHistory {
    /// The closed months from before the user had a plan, oldest first.
    pub months: Vec<PeriodRef>,
}

/// Body of `POST /api/plan-items`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct NewPlanItem {
    #[serde(rename = "type")]
    pub kind: PlanItemType,
    #[ts(type = "string")]
    pub applies_from: NaiveDate,
    pub name: String,
    #[ts(type = "number")]
    pub amount_minor: i64,
    pub due_day: Option<u32>,
    /// As in a [`PlanItemVersion`].
    #[serde(default)]
    pub categories: Vec<String>,
    /// As in a [`PlanItemVersion`].
    #[serde(default)]
    pub account_id: Option<Uuid>,
    /// As in a [`PlanItemVersion`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repeat: Option<Repeat>,
    /// As in a [`PlanItemVersion`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub spread: Option<bool>,
    /// As in [`PlanItemVersions`].
    #[serde(default)]
    #[ts(optional, type = "string | null")]
    pub history_from: Option<NaiveDate>,
}

/// Body of `POST /api/month/preview`: a change that is tried, never saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "change", rename_all = "snake_case")]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub enum Change {
    AddTransaction {
        transaction: NewTransaction,
    },
    EditTransaction {
        id: Uuid,
        transaction: NewTransaction,
    },
    DeleteTransaction {
        id: Uuid,
    },
    AddPlanItem {
        item: NewPlanItem,
    },
    SetPlanItemVersions {
        id: Uuid,
        versions: Vec<PlanItemVersion>,
        #[serde(default)]
        #[ts(optional, type = "string | null")]
        history_from: Option<NaiveDate>,
    },
    /// What `PUT /api/transactions/{id}/flow` saves.
    SetFlow {
        id: Uuid,
        flow: Flow,
    },
    /// What `PUT /api/transactions/{id}/plan-item` saves; null unlinks it.
    LinkPlanItem {
        id: Uuid,
        plan_item_id: Option<Uuid>,
        #[serde(default)]
        #[ts(optional, as = "Option<bool>")]
        outside_plan: bool,
    },
    /// What `PUT /api/transactions/{id}/category` saves.
    SetCategory {
        id: Uuid,
        category: Option<String>,
    },
    /// What `PUT /api/plan-items/{id}/skips/{day}` saves.
    SkipPlanItem {
        id: Uuid,
        #[ts(type = "string")]
        day: NaiveDate,
    },
    /// What `DELETE /api/plan-items/{id}/skips/{day}` saves.
    UnskipPlanItem {
        id: Uuid,
        #[ts(type = "string")]
        day: NaiveDate,
    },
    /// What `POST /api/review/answers` saves.
    AnswerReview {
        answer: ReviewAnswer,
    },
    /// What `DELETE /api/transactions/{id}/transfer` does.
    UndoTransfer {
        id: Uuid,
    },
    /// What `POST /api/instalments` saves.
    SplitPurchase {
        split: NewInstalments,
    },
    /// What `PUT /api/instalments/{id}/end` saves.
    EndInstalments {
        id: Uuid,
        end: InstalmentsEnd,
    },
}

/// The open month without a change and with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct MonthPreview {
    pub before: MonthView,
    pub after: MonthView,
    /// The closed months it changes a figure or a plan item of, oldest first.
    pub closed: Vec<ClosedMonthPreview>,
}

/// A closed month without a change and with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ClosedMonthPreview {
    #[ts(type = "string")]
    pub start: NaiveDate,
    /// The 1st of the calendar month it is named after.
    #[ts(type = "string")]
    pub month: NaiveDate,
    pub before: ClosedFigures,
    pub after: ClosedFigures,
}

/// The lines of a closed month, as in its [`Cascade`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../app/src/lib/api/generated/")]
pub struct ClosedFigures {
    #[ts(type = "number")]
    pub fixed_minor: i64,
    #[ts(type = "number")]
    pub saving_minor: i64,
    #[ts(type = "number")]
    pub variable_minor: i64,
    #[ts(type = "number")]
    pub unplanned_minor: i64,
    #[ts(type = "number")]
    pub overrun_minor: i64,
    /// What was left when it closed.
    #[ts(type = "number")]
    pub result_minor: i64,
}

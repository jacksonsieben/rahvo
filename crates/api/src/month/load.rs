//! Reads what a user's months are worked out from.

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
};

use api_types::instalment::MonthInstalment;
use chrono::NaiveDate;
use rahvo_domain::{
    flow::{Flow, Place, takes_from_savings},
    instalment,
    investment::Movement,
    month::{
        Ledger, Tx,
        carry::{Carry, CarryChoice},
        is_seen,
        period::StartOverride,
        plan::Skip,
        salary::{MainIncome, Payer},
    },
    record::AccountKind,
};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{ApiError, cards, categories, instalments, plan};

/// What a user without a transaction or an account sees amounts in.
const DEFAULT_CURRENCY: &str = "EUR";

pub(crate) struct Loaded {
    pub ledger: Ledger,
    /// The currency of everything in the ledger: the main income's, else the one
    /// most transactions are in.
    pub currency: String,
    /// How to show each transaction.
    pub labels: HashMap<Uuid, Label>,
    /// The transactions in other currencies, which are not in it.
    pub other_currencies: Vec<(String, Tx)>,
    /// The payers the user said are not a salary.
    pub declined: Vec<String>,
    /// What tracked investment accounts were paid and kept, in this currency.
    pub kept: Vec<Kept>,
    /// The plan item of each transaction that has one because of its category or,
    /// a saving, the account it went into.
    pub category_items: HashMap<Uuid, Uuid>,
    /// The instalments of card purchases, by their id in the ledger.
    pub instalments: HashMap<Uuid, MonthInstalment>,
    /// The days missing from the accounts in the ledger, oldest first.
    pub gaps: Vec<MissingDays>,
}

#[derive(sqlx::FromRow)]
pub(crate) struct MissingDays {
    pub account: String,
    pub from_on: NaiveDate,
    pub to_on: NaiveDate,
}

#[derive(Clone)]
pub(crate) struct Label {
    pub name: String,
    /// The account whose money it is, when looking at some accounts only.
    pub counts_on: Uuid,
    pub account: String,
    /// Where what was kept is: the account a transfer that counts went to, or the
    /// one it was taken out of.
    pub kept_in: Option<String>,
    pub other_side: Option<OtherSide>,
}

/// The other side of a transfer.
#[derive(Clone)]
pub(crate) struct OtherSide {
    pub account_id: Uuid,
    pub account: String,
    pub kind: AccountKind,
    pub booked_on: Option<NaiveDate>,
    pub amount_minor: Option<i64>,
    pub currency: String,
}

/// A dividend or interest that stayed in an investment account.
#[derive(sqlx::FromRow)]
pub(crate) struct Kept {
    pub account_id: Uuid,
    pub account: String,
    pub booked_on: NaiveDate,
    pub amount_minor: i64,
}

#[derive(sqlx::FromRow)]
struct TxRow {
    id: Uuid,
    counts_on: NaiveDate,
    amount_minor: i64,
    currency: String,
    description: String,
    counterparty_name: Option<String>,
    counterparty_iban: Option<String>,
    account_id: Uuid,
    account: String,
    kind: String,
    flow: Option<String>,
    plan_item_id: Option<Uuid>,
    transfer_into: Option<String>,
    transfer_into_tracked: Option<bool>,
    transfer_to: Option<String>,
    transfer_into_id: Option<Uuid>,
    saves: bool,
    other_account_id: Option<Uuid>,
    other_account: Option<String>,
    other_kind: Option<String>,
    other_tracked: Option<bool>,
    other_currency: Option<String>,
    other_booked_on: Option<NaiveDate>,
    other_amount_minor: Option<i64>,
    outside_plan: bool,
    category_id: Option<Uuid>,
    category_key: Option<String>,
}

/// A transaction that the month sees.
struct Seen {
    row: TxRow,
    flow: Flow,
    holds_savings: bool,
    on_meal_card: bool,
    other_side: Option<OtherSide>,
    /// It says money was taken out of savings.
    taken: bool,
}

impl TxRow {
    /// The other side, when the transaction is one of a transfer that counts.
    fn other_side(&self, flow: Flow) -> Result<Option<(OtherSide, Place)>, ApiError> {
        let (Some(account_id), Some(account), Some(kind), Some(tracked), Some(currency)) = (
            self.other_account_id,
            self.other_account.clone(),
            self.other_kind.as_deref(),
            self.other_tracked,
            self.other_currency.clone(),
        ) else {
            return Ok(None);
        };
        // Called something else since, it is no transfer.
        if !flow.is_internal() {
            return Ok(None);
        }
        let place = place(kind, tracked)?;
        let side = OtherSide {
            account_id,
            account,
            kind: place.kind,
            booked_on: self.other_booked_on,
            amount_minor: self.other_amount_minor,
            currency,
        };
        Ok(Some((side, place)))
    }

    /// Whether this is the side that says money was taken out of savings: the one
    /// that left, or the one that arrived when the month can't have the other
    /// (kept by hand, on an untracked account, or in another currency).
    fn takes_from_savings(&self, here: Place, other: Option<&(OtherSide, Place)>) -> bool {
        let Some((side, there)) = other else {
            return false;
        };
        if self.amount_minor < 0 {
            takes_from_savings(here, *there)
        } else {
            takes_from_savings(*there, here)
                && (side.booked_on.is_none() || !there.tracked || side.currency != self.currency)
        }
    }
}

#[derive(sqlx::FromRow)]
struct IncomeRow {
    payer_name: Option<String>,
    payer_iban: Option<String>,
    payer_description: Option<String>,
    payer_account_id: Option<Uuid>,
    currency: String,
    expected_minor: i64,
    tolerance_pct: i32,
    expected_day: i32,
    window_days: i32,
    confirmed_on: NaiveDate,
}

/// A value the database holds and this version doesn't know.
pub(crate) fn unexpected(what: &'static str, value: &str) -> ApiError {
    tracing::error!(what, value, "unexpected value in the database");
    ApiError::internal()
}

pub(crate) fn account_kind(kind: &str) -> Result<AccountKind, ApiError> {
    AccountKind::parse(kind).ok_or_else(|| unexpected("account kind", kind))
}

pub(crate) fn place(kind: &str, tracked: bool) -> Result<Place, ApiError> {
    Ok(Place {
        kind: account_kind(kind)?,
        tracked,
    })
}

/// [`Flow::of`] from what the database holds: the kind of account it is on, the
/// flow the user or a rule stated, and the account a transfer that counts went
/// into (its kind, and whether it is tracked).
pub(crate) fn flow_of(
    on: &str,
    stated: Option<&str>,
    into: Option<(&str, bool)>,
    saves: bool,
    amount_minor: i64,
) -> Result<Flow, ApiError> {
    let stated = stated
        .map(|flow| Flow::parse(flow).ok_or_else(|| unexpected("flow", flow)))
        .transpose()?;
    let into = into
        .map(|(kind, tracked)| place(kind, tracked))
        .transpose()?;
    Ok(Flow::of(
        account_kind(on)?,
        stated,
        into,
        saves,
        amount_minor,
    ))
}

/// The ledger of `user_id` as of `today`, in `currency` if it is given.
pub(crate) async fn load(
    db: &mut PgConnection,
    user_id: Uuid,
    today: NaiveDate,
    currency: Option<String>,
) -> Result<Loaded, ApiError> {
    let income: Option<IncomeRow> = sqlx::query_as(
        "SELECT payer_name, payer_iban, payer_description, payer_account_id, currency,
                expected_minor, tolerance_pct, expected_day,
                window_days, confirmed_on
         FROM income_sources WHERE user_id = $1 AND is_main",
    )
    .bind(user_id)
    .fetch_optional(&mut *db)
    .await?;
    let rows: Vec<TxRow> = sqlx::query_as(
        "SELECT t.id, d.counts_on, t.amount_minor, t.currency, t.description,
                t.counterparty_name, t.counterparty_iban, t.account_id, a.name AS account,
                a.kind, f.flow, l.plan_item_id, x.kind AS transfer_into, x.name AS transfer_to,
                x.id AS transfer_into_id,
                x.tracked AS transfer_into_tracked, o.id AS other_account_id,
                o.name AS other_account, o.kind AS other_kind, o.tracked AS other_tracked,
                o.currency AS other_currency, s.other_booked_on,
                ot.amount_minor AS other_amount_minor,
                COALESCE(i.type = 'saving', false) AS saves,
                (l.transaction_id IS NOT NULL AND l.plan_item_id IS NULL) AS outside_plan,
                c.category_id, c.category_key
         FROM transactions t
         JOIN accounts a ON a.id = t.account_id AND a.user_id = t.user_id
         -- What is bought with a credit card counts on the day it was bought.
         CROSS JOIN LATERAL (SELECT counts_on(a.kind, t.booked_on, t.raw)) d(counts_on)
         LEFT JOIN transaction_flows f
             ON f.transaction_id = t.id AND f.user_id = t.user_id AND f.source <> 'suggestion'
         LEFT JOIN transaction_plan_items l
             ON l.transaction_id = t.id AND l.user_id = t.user_id AND l.source <> 'suggestion'
         LEFT JOIN plan_items i ON i.id = l.plan_item_id AND i.user_id = l.user_id
         LEFT JOIN transfer_sides s
             ON s.transaction_id = t.id AND s.user_id = t.user_id AND s.review IS NULL
         LEFT JOIN accounts x ON x.id = s.to_account_id AND x.user_id = s.user_id
         LEFT JOIN accounts o ON o.id = s.other_account_id AND o.user_id = s.user_id
         LEFT JOIN transactions ot
             ON ot.id = s.other_transaction_id AND ot.user_id = s.user_id
         LEFT JOIN transaction_categories c
             ON c.transaction_id = t.id AND c.user_id = t.user_id
                 AND (c.source <> 'suggestion' OR c.accepted)
         WHERE t.user_id = $1 AND t.voided_at IS NULL AND a.tracked AND d.counts_on <= $2
         ORDER BY d.counts_on, t.id",
    )
    .bind(user_id)
    .bind(today)
    .fetch_all(&mut *db)
    .await?;

    // What happens inside an investment account shows there, not here.
    let mut seen = Vec::with_capacity(rows.len());
    for row in rows {
        let flow = flow_of(
            &row.kind,
            row.flow.as_deref(),
            row.transfer_into.as_deref().zip(row.transfer_into_tracked),
            row.saves,
            row.amount_minor,
        )?;
        let here = place(&row.kind, true)?;
        let other = row.other_side(flow)?;
        let taken = row.takes_from_savings(here, other.as_ref());
        if is_seen(here.kind, taken) {
            seen.push(Seen {
                holds_savings: here.kind.holds_savings(),
                on_meal_card: here.kind == AccountKind::MealCard,
                row,
                flow,
                other_side: other.map(|(side, _)| side),
                taken,
            });
        }
    }

    let currency = match currency.or_else(|| income.as_ref().map(|row| row.currency.clone())) {
        Some(currency) => currency,
        None => match most_common(seen.iter().map(|seen| seen.row.currency.as_str())) {
            Some(currency) => currency,
            None => first_account_currency(db, user_id).await?,
        },
    };

    let categories = categories::load(db, user_id).await?;
    let mut labels = HashMap::new();
    let mut outside_plan = HashSet::new();
    let mut txs = Vec::new();
    let mut other_currencies = Vec::new();
    for seen in seen {
        let Seen { row, flow, .. } = seen;
        let description = row.description;
        let name = row.counterparty_name.clone().unwrap_or(description.clone());
        // Money taken out of savings counts where it arrived, and lowers what is
        // kept where it left.
        let (account_id, kept_in) = match &seen.other_side {
            Some(side) if seen.taken && row.amount_minor < 0 => {
                (side.account_id, Some(row.account.clone()))
            }
            Some(side) if seen.taken => (row.account_id, Some(side.account.clone())),
            _ => (row.account_id, row.transfer_to),
        };
        labels.insert(
            row.id,
            Label {
                name,
                counts_on: account_id,
                account: row.account,
                kept_in,
                other_side: seen.other_side,
            },
        );
        let category = categories::maybe_id(row.category_id, row.category_key.as_deref())?
            .and_then(|given| categories.counted(given, flow));
        if row.outside_plan {
            outside_plan.insert(row.id);
        }
        let tx = Tx {
            id: row.id,
            booked_on: row.counts_on,
            amount_minor: row.amount_minor,
            flow,
            plan_item: row.plan_item_id,
            category,
            on_savings_account: seen.holds_savings,
            on_meal_card: seen.on_meal_card,
            taken_from_savings: seen.taken,
            saved_into: row.transfer_into_id,
            payer: Payer {
                name: row.counterparty_name,
                iban: row.counterparty_iban,
                description: Some(description),
                account: Some(row.account_id),
            },
        };
        if row.currency == currency {
            txs.push(tx);
        } else {
            other_currencies.push((row.currency, tx));
        }
    }

    let mut ledger = Ledger::new(today);
    ledger.txs = txs;
    let instalments =
        in_instalments(db, user_id, &mut ledger, &mut other_currencies, &mut labels).await?;
    ledger.categories = categories;
    ledger.plan = plan::load(db, user_id).await?;
    ledger.skips = skips(db, user_id).await?;
    // A salary in another currency can't be found among these transactions.
    ledger.main_income = income
        .filter(|row| row.currency == currency)
        .map(main_income)
        .transpose()?;
    ledger.start_overrides = start_overrides(db, user_id).await?;
    ledger.carry_choices = carry_choices(db, user_id).await?;
    ledger.pending = sqlx::query_scalar(
        "SELECT p.amount_minor FROM pending_transactions p
         JOIN accounts a ON a.id = p.account_id AND a.user_id = p.user_id
         WHERE p.user_id = $1 AND a.tracked AND p.currency = $2
         ORDER BY p.booked_on, p.id",
    )
    .bind(user_id)
    .bind(&currency)
    .fetch_all(&mut *db)
    .await?;

    let mut category_items = ledger.items_by_category();
    category_items.extend(ledger.items_by_account());
    category_items.retain(|tx, _| !outside_plan.contains(tx));
    for tx in &mut ledger.txs {
        tx.plan_item = tx.plan_item.or(category_items.get(&tx.id).copied());
    }

    let declined: Vec<String> =
        sqlx::query_scalar("SELECT payer_key FROM declined_payers WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(&mut *db)
            .await?;

    let kept: Vec<Kept> = sqlx::query_as(
        "SELECT a.id AS account_id, a.name AS account, t.booked_on, t.amount_minor
         FROM transactions t
         JOIN accounts a ON a.id = t.account_id AND a.user_id = t.user_id
         WHERE t.user_id = $1 AND t.voided_at IS NULL AND a.tracked AND a.kind = 'investment'
           AND t.booked_on <= $2 AND t.currency = $3
           AND (t.raw ->> 'history' = 'dividends' OR t.raw #>> '{item,type}' = ANY($4))
         ORDER BY a.created_at, a.id, t.booked_on",
    )
    .bind(user_id)
    .bind(today)
    .bind(&currency)
    .bind(Movement::INTEREST.map(Movement::as_str))
    .fetch_all(&mut *db)
    .await?;

    let gaps = sqlx::query_as(
        "SELECT a.name AS account, g.from_on, g.to_on FROM account_gaps g
         JOIN accounts a ON a.id = g.account_id AND a.user_id = g.user_id
         WHERE g.user_id = $1 AND a.tracked AND a.currency = $2
         ORDER BY g.from_on, a.name",
    )
    .bind(user_id)
    .bind(&currency)
    .fetch_all(&mut *db)
    .await?;

    Ok(Loaded {
        ledger,
        currency,
        labels,
        other_currencies,
        declined,
        kept,
        gaps,
        category_items,
        instalments,
    })
}

/// Puts the card purchases paid in instalments in the ledger as what they are: a
/// purchase the user split, with the bank's lines of its interest, is replaced by
/// its instalments, and the bank's own lines of one are marked as such. The ones
/// to come are the ledger's too.
async fn in_instalments(
    db: &mut PgConnection,
    user_id: Uuid,
    ledger: &mut Ledger,
    other_currencies: &mut Vec<(String, Tx)>,
    labels: &mut HashMap<Uuid, Label>,
) -> Result<HashMap<Uuid, MonthInstalment>, ApiError> {
    let today = ledger.today;
    let mut all = HashMap::new();
    for card in cards::cards(db, user_id, None, today).await? {
        if card.said.plans.is_empty() || !card.row.tracked {
            continue;
        }
        for worked in card.instalments(&card.calendar, today).plans {
            let Some(plan) = worked.plan else { continue };
            // Spending in the ledger, or in a currency that isn't its own.
            let of = |tx: &Tx| tx.id == worked.transaction && tx.flow == Flow::Expense;
            let at = ledger.txs.iter().position(&of);
            let elsewhere = other_currencies.iter().position(|(_, tx)| of(tx));
            let split = worked.purchase_minor.is_some();
            let (currency, bought) = match (at, elsewhere) {
                (Some(at), _) if split => (None, ledger.txs.remove(at)),
                (Some(at), _) => (None, ledger.txs[at].clone()),
                (None, Some(at)) if split => {
                    let (currency, tx) = other_currencies.remove(at);
                    (Some(currency), tx)
                }
                _ => continue,
            };
            // They count inside the instalments.
            let charges: HashSet<Uuid> = worked.charge_lines().collect();
            ledger.txs.retain(|tx| !charges.contains(&tx.id));
            other_currencies.retain(|(_, tx)| !charges.contains(&tx.id));
            let label = labels.get(&bought.id).cloned();
            let states: Vec<_> = worked
                .instalments
                .iter()
                .map(|one| instalments::state(one.state))
                .collect();
            for one in &worked.instalments {
                if matches!(
                    one.state,
                    instalment::State::Dropped | instalment::State::Unseen
                ) {
                    continue;
                }
                let id = one
                    .transaction
                    .unwrap_or_else(|| instalment::key(plan, one.number));
                all.insert(
                    id,
                    MonthInstalment {
                        plan_id: plan,
                        transaction_id: one.transaction.unwrap_or(worked.transaction),
                        name: worked.name.clone(),
                        account: card.row.name.clone(),
                        number: one.number,
                        month: one.month,
                        on: one.on,
                        amount_minor: one.amount_minor,
                        states: states.clone(),
                    },
                );
                if one.transaction.is_some() {
                    // It counts on the day of the bank's line, not of the purchase.
                    if let Some(tx) = ledger.txs.iter_mut().find(|tx| tx.id == id) {
                        tx.booked_on = one.on;
                        tx.plan_item = None;
                        ledger.instalments.insert(id);
                    }
                    continue;
                }
                let tx = Tx {
                    id,
                    booked_on: one.on,
                    amount_minor: -one.amount_minor,
                    plan_item: None,
                    ..bought.clone()
                };
                if let Some(label) = &label {
                    labels.insert(id, label.clone());
                }
                let happened = split && one.on <= today;
                match &currency {
                    Some(currency) if happened => other_currencies.push((currency.clone(), tx)),
                    Some(_) => {}
                    None if happened => {
                        ledger.instalments.insert(id);
                        ledger.txs.push(tx);
                    }
                    None => ledger.to_come.push(tx),
                }
            }
        }
    }
    ledger.txs.sort_by_key(|tx| (tx.booked_on, tx.id));
    Ok(all)
}

impl Loaded {
    /// The transactions that are arrivals of the main income.
    pub fn arrivals(&self) -> HashSet<Uuid> {
        match &self.ledger.main_income {
            Some(source) => source
                .arrivals(&self.ledger.txs)
                .iter()
                .map(|tx| tx.id)
                .collect(),
            None => HashSet::new(),
        }
    }
}

/// The first in the alphabet when two are as common.
fn most_common<'a>(currencies: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for currency in currencies {
        *counts.entry(currency).or_default() += 1;
    }
    counts
        .into_iter()
        .max_by_key(|(currency, count)| (*count, Reverse(*currency)))
        .map(|(currency, _)| currency.to_owned())
}

async fn first_account_currency(db: &mut PgConnection, user_id: Uuid) -> Result<String, ApiError> {
    let currency: Option<String> = sqlx::query_scalar(
        "SELECT currency FROM accounts WHERE user_id = $1 ORDER BY created_at, id LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&mut *db)
    .await?;
    Ok(currency.unwrap_or_else(|| DEFAULT_CURRENCY.to_owned()))
}

fn main_income(row: IncomeRow) -> Result<MainIncome, ApiError> {
    let number = |value: i32| {
        u32::try_from(value).map_err(|_| unexpected("income source", &value.to_string()))
    };
    Ok(MainIncome {
        expected_minor: row.expected_minor,
        tolerance_pct: number(row.tolerance_pct)?,
        expected_day: number(row.expected_day)?,
        window_days: number(row.window_days)?,
        confirmed_on: row.confirmed_on,
        payer: Payer {
            name: row.payer_name,
            iban: row.payer_iban,
            description: row.payer_description,
            account: row.payer_account_id,
        },
    })
}

async fn skips(db: &mut PgConnection, user_id: Uuid) -> Result<Vec<Skip>, ApiError> {
    let rows: Vec<(Uuid, NaiveDate)> =
        sqlx::query_as("SELECT plan_item_id, day FROM plan_item_skips WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(&mut *db)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(plan_item, day)| Skip { plan_item, day })
        .collect())
}

async fn start_overrides(
    db: &mut PgConnection,
    user_id: Uuid,
) -> Result<Vec<StartOverride>, ApiError> {
    let rows: Vec<(NaiveDate, Option<NaiveDate>)> =
        sqlx::query_as("SELECT starts_on, replaces FROM period_starts WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(&mut *db)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(starts_on, replaces)| StartOverride {
            starts_on,
            replaces,
        })
        .collect())
}

async fn carry_choices(db: &mut PgConnection, user_id: Uuid) -> Result<Vec<CarryChoice>, ApiError> {
    let rows: Vec<(NaiveDate, String, Option<i64>)> =
        sqlx::query_as("SELECT day, carry, part_minor FROM period_carries WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(&mut *db)
            .await?;
    rows.into_iter()
        .map(|(day, carry, part)| {
            let carry = match (carry.as_str(), part) {
                ("all", None) => Carry::All,
                ("nothing", None) => Carry::Nothing,
                ("part", Some(amount)) => Carry::Part(amount),
                _ => return Err(unexpected("carry", &carry)),
            };
            Ok(CarryChoice { day, carry })
        })
        .collect()
}

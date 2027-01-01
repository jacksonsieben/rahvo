/*
 * What is typed in the forms, and how it becomes what the API takes. No state
 * and no requests here: see desk.svelte.ts.
 */
import type {
  Account,
  AccountKind,
  CardEntry,
  CardSettings,
  Category,
  CategoryKind,
  Instalment,
  InstalmentCorrection,
  InstalmentInterest,
  InstalmentPlan,
  MonthTransaction,
  NewAccount,
  NewInstalments,
  NewPlanItem,
  NewTransaction,
  PlanItem,
  PlanItemOutlook,
  PlanItemVersion,
  Transaction,
} from '../api/client';
import { addDays } from '../dates';
import { t } from '../i18n/index.svelte';
import { parseMoney, typedMoney } from '../money';
import { checkRepeat, maySpread, repeatDraft, repeatOf, spreads, type RepeatDraft } from './repeat';

export interface TransactionDraft {
  direction: 'out' | 'in';
  amount: string;
  name: string;
  /** "none", "transfer" (no spending nor income), or the id of a category. */
  category: string;
  /**
   * What was chosen to count it against: the id of a plan item, or "none" for
   * outside the plan. Null follows the category.
   */
  what: string | null;
  date: string;
  account: string;
}

/** The month a change to the plan starts in: the open one or the one after. */
export type When = 'now' | 'next';

export interface ItemDraft {
  kind: 'fixed' | 'variable' | 'saving';
  name: string;
  amount: string;
  /** How often it comes. */
  repeat: RepeatDraft;
  due: string;
  when: When;
  /**
   * Also from this closed month on, one from before there was a plan: the day it
   * starts, or '' for none.
   */
  since: string;
  /** The categories it covers. */
  categories: string[];
  /** Of a saving: the id of the account the money goes into, or ''. */
  account: string;
}

export interface AccountDraft {
  name: string;
  kind: AccountKind;
  currency: string;
  balance: string;
}

export interface CardDraft {
  name: string;
  currency: string;
  limit: string;
  /** Days of the month, "1" to "31"; empty while not known. */
  closing: string;
  due: string;
  /** The id of the account that usually pays it, or "" to say each time. */
  payer: string;
  /** What is owed on it today, for a new one. */
  owed: string;
  entry: CardEntry;
  /** What the two signals of its payment are worth, in percent. */
  payerSignal: string;
  totalSignal: string;
}

/** A purchase the bank booked whole, about to be split in instalments. */
export interface SplitDraft {
  /** The purchase: its transaction, and what of it the form shows. */
  id: string;
  account: string;
  name: string;
  on: string;
  /** What it cost: above zero. */
  minor: number;
  currency: string;
  count: string;
  /** The first statement that bills one, by its month; "" for its own. */
  first: string;
  /** Equal parts, or the same payment each month with interest inside. */
  method: 'even' | 'fixed';
  /** In equal parts: what is paid in the end, if it is more. */
  total: string;
  /** Of a fixed payment, in percent: the interest of a year, and the tax on it. */
  rate: string;
  interestTax: string;
}

/** What is said of one instalment. Empty is as Rahvo works it out. */
export interface CorrectionDraft {
  number: number;
  capital: string;
  /** The bank's lines of its interest and of its tax, by their ids. */
  interest: string;
  tax: string;
}

export type Errors = Partial<
  Record<
    | 'amount'
    | 'name'
    | 'date'
    | 'account'
    | 'due'
    | 'every'
    | 'on'
    | 'balance'
    | 'text'
    | 'into'
    // Of a rule about categories.
    | 'payee'
    | 'iban'
    | 'description'
    | 'above'
    | 'below'
    | 'days'
    | 'shown'
    | 'limit'
    | 'closing'
    | 'payerSignal'
    | 'totalSignal'
    // Of a purchase to split.
    | 'count'
    | 'total'
    | 'rate'
    | 'interestTax'
    | 'capital',
    string
  >
>;

/** What a transaction is called on screen. */
export function nameOf(tx: Transaction | MonthTransaction): string {
  if ('name' in tx) return tx.name;
  return tx.counterparty_name || tx.description;
}

/* ---------------------------------------------------------- transactions */

export function transactionDraft(tx: Transaction): TransactionDraft {
  return {
    direction: tx.amount_minor < 0 ? 'out' : 'in',
    amount: typedMoney(Math.abs(tx.amount_minor), tx.currency),
    name: nameOf(tx),
    category: tx.flow === 'transfer' ? 'transfer' : (tx.category ?? 'none'),
    what: tx.plan_item_id ?? (tx.outside_plan ? 'none' : null),
    date: tx.booked_on,
    account: tx.account_id,
  };
}

/** The plan item a transaction counts against: linked to it, or by its category. */
export function countsIn(tx: Transaction): string | null {
  return tx.plan_item_id ?? tx.category_item_id;
}

/**
 * The kind of category a form takes, which goes with what the money is. Money
 * in on a credit card (`onCard`) is a refund unless something else is said.
 */
export function draftKind(
  draft: Pick<TransactionDraft, 'direction' | 'category' | 'what'>,
  items: readonly PlanItem[],
  categories: readonly Category[],
  onCard = false,
): CategoryKind {
  if (draft.direction === 'out') return 'expense';
  // Money back on a plan item is a spending undone, not an income.
  const type = items.find(({ id }) => id === draft.what)?.type;
  if (type === 'fixed' || type === 'variable') return 'expense';
  return (
    categories.find(({ id }) => id === draft.category)?.kind ?? (onCard ? 'expense' : 'income')
  );
}

/**
 * A transaction as it would be written again: what undoing an edit sends. A
 * category kept aside can't be sent: it stays unless `given` replaced it.
 */
export function bodyOf(tx: Transaction, given = false): NewTransaction {
  return {
    account_id: tx.account_id,
    booked_on: tx.booked_on,
    amount_minor: tx.amount_minor,
    description: tx.description,
    counterparty_name: tx.counterparty_name,
    plan_item_id: tx.plan_item_id,
    ...(tx.outside_plan && { outside_plan: true }),
    ...((given || !tx.idle_category) && { category: tx.category }),
    // A saving is worked out from its plan item, never asked for.
    flow: tx.flow === 'saving' ? null : tx.flow,
  };
}

/**
 * The transaction a form describes; `old` is the one being edited. The category
 * is only there when it was chosen: an edit keeps the one there was.
 */
export function transactionBody(
  draft: TransactionDraft,
  currency: string,
  items: readonly PlanItem[],
  old: Transaction | null = null,
  categories: readonly Category[] = [],
  onCard = false,
): NewTransaction {
  const minor = parseMoney(draft.amount, currency) ?? 0;
  const name = draft.name.trim();
  const item = items.find(({ id }) => id === draft.what);
  // The payer or shop is the name on screen when there is one: that is what
  // was changed, and the bank-style description under it stays.
  const same = old !== null && nameOf(old) === name;
  const named = old?.counterparty_name
    ? { description: old.description, counterparty_name: same ? old.counterparty_name : name }
    : { description: name, counterparty_name: null };
  const moved = draft.category === 'transfer';
  let flow: NewTransaction['flow'];
  if (moved) flow = 'transfer';
  else if (item?.type === 'saving') flow = null;
  else flow = draftKind(draft, items, categories, onCard);
  const before = old ? transactionDraft(old).category : 'none';
  const chosen = !moved && item?.type !== 'saving' && draft.category !== before;
  return {
    account_id: draft.account,
    booked_on: draft.date,
    amount_minor: draft.direction === 'out' ? 0 - minor : minor,
    ...named,
    plan_item_id: moved ? null : (item?.id ?? null),
    ...(!moved && draft.what === 'none' && { outside_plan: true }),
    flow,
    ...(chosen && { category: draft.category === 'none' ? null : draft.category }),
  };
}

export function checkTransaction(draft: TransactionDraft, currency: string, today: string): Errors {
  const errors: Errors = {};
  const amount = checkAmount(
    draft.amount,
    currency,
    t('entry.amount_signed', { example: typedMoney(1250, currency) }),
  );
  if (amount) errors.amount = amount;
  if (!draft.name.trim()) errors.name = t('entry.name_missing');
  if (!draft.date) errors.date = t('entry.date_missing');
  else if (draft.date > today) errors.date = t('entry.date_future');
  return errors;
}

function checkAmount(text: string, currency: string, notNumbers: string): string | null {
  if (!text.trim()) return t('entry.amount_missing');
  const minor = parseMoney(text, currency);
  if (minor === null) return notNumbers;
  return minor === 0 ? t('entry.amount_zero') : null;
}

/* ------------------------------------------------------------- plan items */

/**
 * A version filed this many days into a period still holds for all of it, as
 * the API reads it (spec 04): the start of a period can move.
 */
const SAME_PERIOD_DAYS = 14;

/** Where a plan item stands, seen from the open period. */
export interface ItemState {
  /** What it is in the open period; null when it isn't in the plan yet. */
  now: PlanItemVersion | null;
  /** The next change after that, if one is planned. */
  next: PlanItemVersion | null;
}

/** null when the item is in no plan any more. */
export function itemState(item: PlanItem, start: string): ItemState | null {
  const until = addDays(start, SAME_PERIOD_DAYS);
  const last = item.versions.filter((version) => version.applies_from <= until).at(-1);
  const now = last?.active ? last : null;
  const next = item.versions.find((version) => version.applies_from > until) ?? null;
  return now || next?.active ? { now, next } : null;
}

/** The item as people know it: today's version, else the one that comes. */
export function versionOf(item: PlanItem, start: string): PlanItemVersion | null {
  const state = itemState(item, start);
  return state ? (state.now ?? state.next) : (item.versions.at(-1) ?? null);
}

/** `version` from its day on; what was planned before it stays. */
export function withVersion(
  versions: readonly PlanItemVersion[],
  version: PlanItemVersion,
): PlanItemVersion[] {
  return [...versions.filter((old) => old.applies_from < version.applies_from), version];
}

/** `ahead`: when it comes next, for one that doesn't come every month. */
export function itemDraft(
  item: PlanItem,
  start: string,
  currency: string,
  ahead?: PlanItemOutlook,
): ItemDraft {
  const state = itemState(item, start);
  const version = versionOf(item, start);
  return {
    kind: item.type === 'fixed' || item.type === 'saving' ? item.type : 'variable',
    name: version?.name ?? '',
    amount: version ? typedMoney(version.amount_minor, currency) : '',
    repeat: repeatDraft(version, ahead),
    due: version?.due_day ? String(version.due_day) : '',
    when: state?.now ? 'now' : 'next',
    since: '',
    categories: [...(version?.categories ?? [])],
    account: version?.account_id ?? '',
  };
}

/**
 * A fixed item or a saving comes around a day of every month; an envelope
 * doesn't, and what comes less often has a date instead.
 */
export function hasDay(draft: ItemDraft): boolean {
  return draft.kind !== 'variable' && draft.repeat.choice === 'month';
}

export function dueDay(draft: ItemDraft): number | null {
  const day = Number(draft.due.trim());
  return hasDay(draft) && Number.isInteger(day) && day >= 1 && day <= 31 ? day : null;
}

export function itemBody(draft: ItemDraft, from: string, currency: string): NewPlanItem {
  const repeat = repeatOf(draft.repeat);
  return {
    type: draft.kind,
    applies_from: from,
    name: draft.name.trim(),
    amount_minor: parseMoney(draft.amount, currency) ?? 0,
    due_day: dueDay(draft),
    // A saving is found by the account it goes into, not by category.
    categories: draft.kind === 'saving' ? [] : [...draft.categories],
    account_id: draft.kind === 'saving' && draft.account ? draft.account : null,
    ...(repeat && { repeat }),
    ...(repeat && maySpread(draft.repeat, draft.kind) && { spread: spreads(draft.repeat) }),
    ...(draft.since && { history_from: draft.since }),
  };
}

/** `taken`: the names of the other items in the plan. */
export function checkItem(
  draft: ItemDraft,
  currency: string,
  taken: readonly string[],
  today: string,
): Errors {
  const errors: Errors = {};
  const name = draft.name.trim();
  const amount = checkAmount(
    draft.amount,
    currency,
    t('entry.amount_numbers', { example: typedMoney(1250, currency) }),
  );
  if (amount) errors.amount = amount;
  if (!name) errors.name = t('plan.name_missing');
  else if (taken.some((other) => other.toLowerCase() === name.toLowerCase()))
    errors.name = t('plan.name_taken');
  if (hasDay(draft) && draft.due.trim() && dueDay(draft) === null) errors.due = t('plan.due_wrong');
  Object.assign(errors, checkRepeat(draft.repeat, today));
  if (draft.kind === 'saving' && !draft.account) errors.account = t('plan.account_missing');
  return errors;
}

/* --------------------------------------------------------------- accounts */

export function accountBody(draft: AccountDraft): NewAccount {
  return {
    name: draft.name.trim(),
    kind: draft.kind,
    currency: draft.currency,
    balance_minor: draft.balance.trim() ? parseMoney(draft.balance, draft.currency) : null,
  };
}

export function checkAccount(draft: AccountDraft): Errors {
  const errors: Errors = {};
  if (!draft.name.trim()) errors.name = t('plan.name_missing');
  if (draft.balance.trim() && parseMoney(draft.balance, draft.currency) === null)
    errors.balance = t('accounts.balance_wrong', { example: typedMoney(5000, draft.currency) });
  return errors;
}

/* ----------------------------------------------------------- credit cards */

/** What each signal of a card's payment is worth until it is changed. */
const SIGNAL_PCT = 20;

export function emptyCard(currency: string): CardDraft {
  return {
    name: '',
    currency,
    limit: '',
    closing: '',
    due: '',
    payer: '',
    owed: '',
    entry: 'purchases',
    payerSignal: String(SIGNAL_PCT),
    totalSignal: String(SIGNAL_PCT),
  };
}

export function cardDraft({ name, currency, card }: Account): CardDraft {
  const of = card?.settings;
  const limit = of?.credit_limit_minor ?? null;
  return {
    ...emptyCard(currency),
    name,
    limit: limit === null ? '' : typedMoney(limit, currency),
    closing: String(of?.closing_day ?? ''),
    due: String(of?.due_day ?? ''),
    payer: of?.pays_from ?? '',
    entry: of?.entry ?? 'purchases',
    payerSignal: String(of?.payer_signal_pct ?? SIGNAL_PCT),
    totalSignal: String(of?.total_signal_pct ?? SIGNAL_PCT),
  };
}

export function cardSettings(draft: CardDraft): CardSettings {
  return {
    credit_limit_minor: draft.limit.trim() ? parseMoney(draft.limit, draft.currency) : null,
    closing_day: Number(draft.closing) || null,
    due_day: Number(draft.due) || null,
    pays_from: draft.payer || null,
    entry: draft.entry,
    payer_signal_pct: whole(draft.payerSignal) ?? SIGNAL_PCT,
    total_signal_pct: whole(draft.totalSignal) ?? SIGNAL_PCT,
  };
}

/** A whole number as typed; null when it is something else. */
function whole(text: string): number | null {
  return /^\d{1,3}$/.test(text.trim()) ? Number(text.trim()) : null;
}

export function cardBody(draft: CardDraft): NewAccount {
  const owed = draft.owed.trim() ? parseMoney(draft.owed, draft.currency) : null;
  return {
    name: draft.name.trim(),
    kind: 'credit_card',
    currency: draft.currency,
    // What is owed is a balance below zero; `0 - 0` and not `-0`.
    balance_minor: owed === null ? null : 0 - owed,
    card: cardSettings(draft),
  };
}

export function checkCard(draft: CardDraft): Errors {
  const errors: Errors = {};
  const wrong = (text: string) =>
    text.trim() !== '' && parseMoney(text, draft.currency) === null
      ? t('accounts.balance_wrong', { example: typedMoney(5000, draft.currency) })
      : null;
  const limit = wrong(draft.limit);
  const owed = wrong(draft.owed);
  if (!draft.name.trim()) errors.name = t('plan.name_missing');
  if (limit) errors.limit = limit;
  if (!draft.closing) errors.closing = t('cards.day_missing');
  if (!draft.due) errors.due = t('cards.day_missing');
  if (owed) errors.balance = owed;
  for (const key of ['payerSignal', 'totalSignal'] as const) {
    if ((whole(draft[key]) ?? 101) > 100) errors[key] = t('cards.weight_wrong');
  }
  return errors;
}

/* ------------------------------------------------------------ instalments */

export function emptySplit(): SplitDraft {
  return {
    id: '',
    account: '',
    name: '',
    on: '',
    minor: 0,
    currency: 'EUR',
    count: '',
    first: '',
    method: 'even',
    total: '',
    rate: '',
    interestTax: '',
  };
}

const COUNT = { min: 2, max: 99 };

/** In how many, once that is a number of instalments. */
export function countOf(draft: SplitDraft): number | null {
  const count = whole(draft.count);
  return count !== null && count >= COUNT.min && count <= COUNT.max ? count : null;
}

/** null when there is nothing typed, or it isn't at least what it cost. */
function totalOf(draft: SplitDraft): number | null {
  const total = parseMoney(draft.total, draft.currency);
  return total !== null && total >= draft.minor ? total : null;
}

/** The most of each that the API takes, in thousandths of a percent. */
const RATE_MAX = 1_000_000;
const TAX_MAX = 100_000;

/** "9,9" is 9900: thousandths of a percent. Null when it isn't a percentage. */
function millipct(text: string, max: number): number | null {
  const typed = text.replace(/[\s%]/g, '').replace(',', '.');
  if (!/^\d{1,4}(\.\d{1,3})?$/.test(typed)) return null;
  const value = Math.round(Number(typed) * 1000);
  return value <= max ? value : null;
}

/** null while there is no interest typed. An empty tax is none. */
function interestOf(draft: SplitDraft): InstalmentInterest | null {
  const rate_millipct = millipct(draft.rate, RATE_MAX);
  const tax_millipct = millipct(draft.interestTax.trim() || '0', TAX_MAX);
  return rate_millipct && tax_millipct !== null ? { rate_millipct, tax_millipct } : null;
}

export function checkSplit(draft: SplitDraft): Errors {
  const errors: Errors = {};
  if (countOf(draft) === null) errors.count = t('cards.count_wrong');
  if (draft.method === 'fixed') {
    if (!millipct(draft.rate, RATE_MAX)) errors.rate = t('cards.rate_wrong');
    if (draft.interestTax.trim() && millipct(draft.interestTax, TAX_MAX) === null)
      errors.interestTax = t('cards.interest_tax_wrong');
  } else if (draft.total.trim() && totalOf(draft) === null)
    errors.total = t('cards.total_wrong', { amount: typedMoney(draft.minor, draft.currency) });
  return errors;
}

/** What the form describes. `count`: in how many while that isn't typed. */
export function splitBody(draft: SplitDraft, count = countOf(draft)): NewInstalments | null {
  if (count === null) return null;
  return {
    transaction_id: draft.id,
    count,
    first_statement: draft.first || null,
    total_minor: draft.method === 'even' ? totalOf(draft) : null,
    interest: draft.method === 'fixed' ? interestOf(draft) : null,
  };
}

/** A split as it would be made again: what taking back its undoing sends. */
export function splitOf(plan: InstalmentPlan): NewInstalments {
  return {
    transaction_id: plan.transaction_id,
    count: plan.instalments.length,
    first_statement: plan.instalments[0]?.month ?? null,
    total_minor: plan.interest ? null : plan.total_minor,
    interest: plan.interest,
  };
}

export function emptyCorrection(): CorrectionDraft {
  return { number: 0, capital: '', interest: '', tax: '' };
}

/** What was said of an instalment before, with the capital it has now. */
export function correctionDraft(one: Instalment, currency: string): CorrectionDraft {
  const { interest_transaction_id, tax_transaction_id } = correctionOf(one);
  return {
    number: one.number,
    capital: typedMoney(one.capital_minor, currency),
    interest: interest_transaction_id ?? '',
    tax: tax_transaction_id ?? '',
  };
}

/** All that was said of an instalment, as the API takes it. */
export function correctionOf(one: Instalment): InstalmentCorrection {
  const { interest, tax } = one.charges ?? {};
  return {
    capital_minor: one.by_hand ? one.capital_minor : null,
    interest_transaction_id: interest?.by_hand ? interest.transaction_id : null,
    tax_transaction_id: tax?.by_hand ? tax.transaction_id : null,
  };
}

/** Whether anything was said of it. */
export const isCorrected = (one: Instalment) =>
  Object.values(correctionOf(one)).some((said) => said !== null);

export function checkCorrection(draft: CorrectionDraft, currency: string): Errors {
  const wrong = draft.capital.trim() !== '' && parseMoney(draft.capital, currency) === null;
  return wrong ? { capital: t('cards.capital_wrong') } : {};
}

/** The capital Rahvo worked out, left as it was, is not said by the person. */
export function correctionBody(
  draft: CorrectionDraft,
  one: Instalment,
  currency: string,
): InstalmentCorrection {
  const typed = draft.capital.trim() ? parseMoney(draft.capital, currency) : null;
  return {
    capital_minor: !one.by_hand && typed === one.capital_minor ? null : typed,
    interest_transaction_id: draft.interest || null,
    tax_transaction_id: draft.tax || null,
  };
}

/** The accounts a transaction may be written in. */
export function byHand(accounts: readonly Account[]): Account[] {
  return accounts.filter((account) => account.by_hand);
}

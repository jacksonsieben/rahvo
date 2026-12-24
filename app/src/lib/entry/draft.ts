/*
 * What is typed in the forms, and how it becomes what the API takes. No state
 * and no requests here: see desk.svelte.ts.
 */
import type {
  Account,
  AccountKind,
  Category,
  CategoryKind,
  MonthTransaction,
  NewAccount,
  NewPlanItem,
  NewTransaction,
  PlanItem,
  PlanItemVersion,
  Transaction,
} from '../api/client';
import { addDays } from '../dates';
import { t } from '../i18n/index.svelte';
import { parseMoney, typedMoney } from '../money';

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
  kind: 'fixed' | 'variable';
  name: string;
  amount: string;
  due: string;
  when: When;
  /** The categories it covers. */
  categories: string[];
}

export interface AccountDraft {
  name: string;
  kind: AccountKind;
  currency: string;
  balance: string;
}

export type Errors = Partial<
  Record<
    | 'amount'
    | 'name'
    | 'date'
    | 'account'
    | 'due'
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
    | 'shown',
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

/** The kind of category a form takes, which goes with what the money is. */
export function draftKind(
  draft: Pick<TransactionDraft, 'direction' | 'category' | 'what'>,
  items: readonly PlanItem[],
  categories: readonly Category[],
): CategoryKind {
  if (draft.direction === 'out') return 'expense';
  // Money back on a plan item is a spending undone, not an income.
  const type = items.find(({ id }) => id === draft.what)?.type;
  if (type === 'fixed' || type === 'variable') return 'expense';
  return categories.find(({ id }) => id === draft.category)?.kind ?? 'income';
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
  else flow = draftKind(draft, items, categories);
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

export function itemDraft(item: PlanItem, start: string, currency: string): ItemDraft {
  const state = itemState(item, start);
  const version = versionOf(item, start);
  return {
    kind: item.type === 'fixed' ? 'fixed' : 'variable',
    name: version?.name ?? '',
    amount: version ? typedMoney(version.amount_minor, currency) : '',
    due: version?.due_day ? String(version.due_day) : '',
    when: state?.now ? 'now' : 'next',
    categories: [...(version?.categories ?? [])],
  };
}

export function dueDay(draft: ItemDraft): number | null {
  const day = Number(draft.due.trim());
  return draft.kind === 'fixed' && Number.isInteger(day) && day >= 1 && day <= 31 ? day : null;
}

export function itemBody(draft: ItemDraft, from: string, currency: string): NewPlanItem {
  return {
    type: draft.kind,
    applies_from: from,
    name: draft.name.trim(),
    amount_minor: parseMoney(draft.amount, currency) ?? 0,
    due_day: dueDay(draft),
    categories: [...draft.categories],
  };
}

/** `taken`: the names of the other items in the plan. */
export function checkItem(draft: ItemDraft, currency: string, taken: readonly string[]): Errors {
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
  if (draft.kind === 'fixed' && draft.due.trim() && dueDay(draft) === null)
    errors.due = t('plan.due_wrong');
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

/** The accounts a transaction may be written in. */
export function byHand(accounts: readonly Account[]): Account[] {
  return accounts.filter((account) => account.by_hand);
}

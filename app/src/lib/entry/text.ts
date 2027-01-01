/* The words of what is written by hand: transactions, plan items, history. */
import type {
  AccountKind,
  Cascade,
  MonthItem,
  MonthView,
  PlanItem,
  PlanItemOutlook,
  Transaction,
  TransactionEvent,
} from '../api/client';
import { isoDay, shortDay, weekDay } from '../dates';
import { TINT, type Shape } from '../dm';
import { locale, t } from '../i18n/index.svelte';
import { mark } from '../month/cascade';
import { amount } from '../month/text';
import { planRhythm } from '../rhythm';
import { countsIn, itemState, nameOf, versionOf } from './draft';

/** Fixed items and envelopes: the two kinds of plan item edited by hand. */
export function editable(item: PlanItem | undefined): item is PlanItem {
  return item?.type === 'fixed' || item?.type === 'variable';
}

function itemOf(tx: Transaction, items: readonly PlanItem[]): PlanItem | undefined {
  const wanted = countsIn(tx);
  const item = items.find(({ id }) => id === wanted);
  return editable(item) ? item : undefined;
}

/** The line of the month a transaction counts in, as its shape. */
export function shapeOf(tx: Transaction, items: readonly PlanItem[]): string {
  const item = itemOf(tx, items);
  let shape: Shape;
  if (tx.flow === 'saving') shape = 'vbar';
  else if (tx.flow === 'transfer' || tx.flow === 'ignored') shape = 'bar';
  else if (item) shape = item.type === 'fixed' ? 'square' : 'triangle';
  else shape = tx.flow === 'income' ? 'circle' : 'quarter';
  return mark(shape, TINT[shape]);
}

/**
 * Money that came back on something: it lowers the line it belongs to, or
 * Unplanned, instead of adding to the income.
 */
export function isRefund(tx: Transaction, items: readonly PlanItem[]): boolean {
  if (tx.amount_minor <= 0) return false;
  return tx.flow === 'expense' || (tx.flow === 'income' && itemOf(tx, items) !== undefined);
}

/**
 * Whether it moved inside an investment account: a dividend, interest or a fee
 * is no income nor expense of the month (spec 08).
 */
export function isInside(
  tx: Transaction,
  accounts: readonly { id: string; kind: AccountKind }[],
): boolean {
  return (
    (tx.flow === 'income' || tx.flow === 'expense') &&
    accounts.find(({ id }) => id === tx.account_id)?.kind === 'investment'
  );
}

/** What a transaction is for, in the words of the plan. */
export function whatFor(tx: Transaction, items: readonly PlanItem[], start: string): string {
  const item = itemOf(tx, items);
  switch (tx.flow) {
    case 'ignored':
      return t('entry.what_ignored');
    case 'transfer':
      return t('entry.what_transfer');
    case 'saving':
      return t('month.line_saving');
    case 'income':
    case 'expense':
      if (isRefund(tx, items)) {
        const name = item && versionOf(item, start)?.name;
        return name ? t('entry.refund_of', { name }) : t('entry.refund_unplanned');
      }
      if (item) return versionOf(item, start)?.name ?? '';
      if (tx.flow === 'expense') return t('entry.not_planned');
      return t(tx.main_income ? 'month.main_income' : 'entry.income');
  }
}

/**
 * What a side of a transfer says in the list instead of its account: "Transfer ·
 * auto · Checking → Savings". Null when the other side isn't known.
 */
export function movement(
  tx: Transaction,
  accounts: readonly { id: string; name: string }[],
): string | null {
  if (!tx.transfer) return null;
  const nameIn = (wanted: string) => accounts.find(({ id }) => id === wanted)?.name ?? '';
  const [here, there] = [nameIn(tx.account_id), nameIn(tx.transfer.account_id)];
  const [from, to] = tx.amount_minor < 0 ? [here, there] : [there, here];
  return [
    t(tx.flow === 'saving' ? 'month.line_saving' : 'transactions.transfer'),
    tx.transfer.auto && t('transactions.auto'),
    `${from} → ${to}`,
  ]
    .filter(Boolean)
    .join(' · ');
}

/** The other side of a transfer: its account, and when the money was there. */
export function otherSide(
  tx: Transaction,
  accounts: readonly { id: string; name: string }[],
): [label: string, value: string] | null {
  const { transfer } = tx;
  if (!transfer) return null;
  const parts = [accounts.find(({ id }) => id === transfer.account_id)?.name ?? ''];
  if (transfer.booked_on && transfer.booked_on !== tx.booked_on)
    parts.push(weekDay(transfer.booked_on));
  if (transfer.in_transit) parts.push(t('entry.in_transit'));
  return [t(tx.amount_minor < 0 ? 'entry.moved_to' : 'entry.moved_from'), parts.join(' · ')];
}

/** "Today · 18 Dec", "Wednesday, 16 Dec" */
export function dayHeading(day: string, today: string, yesterday: string): string {
  if (day === today) return `${t('entry.today')} · ${shortDay(day)}`;
  if (day === yesterday) return `${t('entry.yesterday')} · ${shortDay(day)}`;
  return weekDay(day);
}

export interface HistoryLine {
  at: string;
  what: string[];
  kind: TransactionEvent['kind'];
}

/** What happened to a transaction, newest first. */
export function historyLines(
  events: readonly TransactionEvent[],
  context: {
    items: readonly PlanItem[];
    accounts: readonly { id: string; name: string }[];
    start: string;
    today: string;
  },
): HistoryLine[] {
  return events
    .map((event, i): HistoryLine => {
      const at = moment(event.at, context.today);
      const { transaction: now, kind } = event;
      const before = events[i - 1]?.transaction;
      switch (kind) {
        case 'written':
          return {
            kind,
            at,
            what: [t('entry.written', { amount: amount(now.amount_minor, now.currency) })],
          };
        case 'deleted':
          return { kind, at, what: [t('entry.deleted_by_you')] };
        case 'restored':
          return { kind, at, what: [t('entry.restored_by_you')] };
        case 'edited':
          return { kind, at, what: before ? edits(before, now, context) : [t('entry.edited')] };
      }
    })
    .reverse();
}

function edits(
  old: Transaction,
  now: Transaction,
  { items, accounts, start }: Parameters<typeof historyLines>[1],
): string[] {
  const what: string[] = [];
  if (old.amount_minor !== now.amount_minor || old.currency !== now.currency) {
    const from = amount(old.amount_minor, old.currency);
    what.push(t('entry.amount_changed', { from, to: amount(now.amount_minor, now.currency) }));
  }
  if (nameOf(old) !== nameOf(now)) what.push(t('entry.name_changed'));
  if (old.booked_on !== now.booked_on) {
    const days = { from: shortDay(old.booked_on), to: shortDay(now.booked_on) };
    what.push(t('entry.date_changed', days));
  }
  if (old.account_id !== now.account_id) {
    const name = accounts.find(({ id }) => id === now.account_id)?.name ?? '';
    what.push(t('entry.account_changed', { name }));
  }
  const before = whatFor(old, items, start);
  const after = whatFor(now, items, start);
  if (before !== after) what.push(`${before} → ${after}`);
  return what.length > 0 ? what : [t('entry.edited')];
}

/** "Today, 20:15" or "16 Dec, 19:42", where the person is. */
function moment(at: string, today: string): string {
  const date = new Date(at);
  const day = isoDay(date);
  const time = new Intl.DateTimeFormat(locale(), { hour: '2-digit', minute: '2-digit' });
  return `${day === today ? t('entry.today') : shortDay(day)}, ${time.format(date)}`;
}

export interface Effect {
  label: string;
  before: string;
  after: string;
}

const NOTHING: Cascade = {
  income_minor: 0,
  carried_minor: null,
  fixed_minor: 0,
  instalments_minor: 0,
  saving_minor: 0,
  taken_from_savings_minor: 0,
  variable_minor: 0,
  free_to_spend_minor: 0,
  unplanned_minor: 0,
  overrun_minor: 0,
  pending_minor: 0,
  pending_count: 0,
  free_now_minor: 0,
  per_day_minor: null,
};

const cascadeOf = (view: MonthView) => view.month?.cascade ?? NOTHING;

/** The month's figures before and after a change: the ones it touches. */
export function effects(
  before: MonthView,
  after: MonthView,
  { envelopes = [], plan = false }: { envelopes?: readonly (string | null)[]; plan?: boolean },
): Effect[] {
  const { currency } = after;
  const [a, b] = [cascadeOf(before), cascadeOf(after)];
  const row = (label: string, from: number, to: number): Effect => ({
    label,
    before: amount(from, currency),
    after: amount(to, currency),
  });
  const rows: Effect[] = [];
  const itemIn = (view: MonthView, id: string): MonthItem | undefined =>
    view.month?.items.find((item) => item.id === id && item.type === 'variable');
  for (const id of new Set(envelopes)) {
    const now = id ? itemIn(after, id) : undefined;
    if (!id || !now) continue;
    const label = t('entry.fx_envelope', {
      name: now.name,
      planned: amount(now.planned_minor, currency),
    });
    rows.push(row(label, itemIn(before, id)?.actual_minor ?? 0, now.actual_minor));
  }
  if (a.income_minor !== b.income_minor)
    rows.push(row(t('month.line_income'), a.income_minor, b.income_minor));
  if (plan)
    rows.push(row(t('month.line_free_to_spend'), a.free_to_spend_minor, b.free_to_spend_minor));
  // The plan's own changes show on what it leaves.
  if (a.instalments_minor !== b.instalments_minor)
    rows.push(row(t('month.line_fixed'), a.fixed_minor, b.fixed_minor));
  if (a.saving_minor !== b.saving_minor)
    rows.push(row(t('month.line_saving'), a.saving_minor, b.saving_minor));
  if (a.unplanned_minor !== b.unplanned_minor)
    rows.push(row(t('month.line_unplanned'), a.unplanned_minor, b.unplanned_minor));
  if (a.overrun_minor !== b.overrun_minor)
    rows.push(row(t('month.line_overrun'), a.overrun_minor, b.overrun_minor));
  rows.push(row(t('month.free_now'), a.free_now_minor, b.free_now_minor));
  const [now, then] = [before, after].map((view) => view.month?.committed_next?.amount_minor ?? 0);
  if (now !== then) rows.push(row(t('entry.fx_committed'), now ?? 0, then ?? 0));
  return rows;
}

/** Where a plan item stands this month, in a line. */
export function planMeta(
  item: PlanItem,
  now: MonthItem | undefined,
  context: {
    start: string;
    currency: string;
    month: string;
    next: string;
    /** Of a saving: the name of the account it goes into. */
    into?: string | undefined;
    /** When it comes next, for one that doesn't come every month. */
    ahead?: PlanItemOutlook | undefined;
    today: string;
  },
): string {
  const state = itemState(item, context.start);
  if (!state) return '';
  if (!state.now) return t('plan.from', { month: context.next });
  const figure = (minor: number) => amount(minor, context.currency);
  const parts: string[] = [];
  if (item.type === 'saving' && context.into) parts.push(t('plan.into', { account: context.into }));
  const planned = state.now.amount_minor;
  if (state.now.repeat) {
    parts.push(...planRhythm(state.now.repeat, context.ahead, now, context));
  } else if (item.type === 'variable') {
    const actual = now?.actual_minor ?? 0;
    const over = now?.over_minor ?? 0;
    parts.push(
      over > 0
        ? t('plan.spent_over', { spent: figure(actual), over: figure(over) })
        : t('plan.spent_left', { spent: figure(actual), left: figure(planned - actual) }),
    );
  } else if (now && now.payments.length > 0) {
    const done = item.type === 'saving' ? 'plan.saved_on' : 'plan.paid';
    parts.push(t(done, { day: shortDay(now.last_payment_on ?? context.start) }));
    if (now.actual_minor !== planned) parts.push(figure(now.actual_minor));
  } else if (now?.status === 'skipped') {
    parts.push(t('plan.skipped'));
  } else if (state.now.due_day) {
    const key = now?.status === 'missing' ? 'plan.missing' : 'plan.due';
    parts.push(t(key, { day: state.now.due_day }));
  } else {
    parts.push(t('plan.no_day'));
  }
  if (state.next?.active && state.next.amount_minor !== planned)
    parts.push(
      t('plan.next_amount', { amount: figure(state.next.amount_minor), month: context.next }),
    );
  if (state.next && !state.next.active) parts.push(t('plan.ends', { month: context.month }));
  return parts.join(' · ');
}

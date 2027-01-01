/*
 * The words of the month screen: what each line is called and what it is made
 * of. Amounts come out as •••• while "Hide amounts" is on.
 */
import type { Carry, ClosedPeriod, Month, MonthItem, MonthTransaction } from '../api/client';
import type { MainIncome } from '../api/generated/MainIncome';
import { capital, dayRange, listOf, monthName, ordinal, shortDay } from '../dates';
import { t, tn } from '../i18n/index.svelte';
import { money, type MoneyOptions } from '../money';
import { prefs } from '../prefs.svelte';
import { monthRhythm } from '../rhythm';
import type { LineKey } from './cascade';

export const HIDDEN = '••••';

/** An amount inside a sentence or a button, where it can't be tapped to show. */
export function amount(minor: number, currency: string, options?: MoneyOptions): string {
  return prefs.hideAmounts ? HIDDEN : money(minor, currency, options);
}

type InPeriod = Pick<Month, 'period'>;

export function isClosed(month: InPeriod): boolean {
  return month.period.ending === 'closed';
}

/** "December", for a title or the start of a sentence. */
export function title(month: Month): string {
  return capital(monthName(month.period.month));
}

/**
 * What the main income is known by: its payer, or, when the bank names none,
 * the description of its credits, in quotes.
 */
export function incomeName(income: Pick<MainIncome, 'payer' | 'account'>): string {
  return income.account ? `“${income.payer}”` : income.payer;
}

/** "Main income: Northwind Ltd · €1,837.50 – €3,062.50 · around the 27th." */
export function mainIncomeLine(income: MainIncome, currency: string): string {
  const values = {
    from: amount(income.from_minor, currency),
    to: amount(income.to_minor, currency),
    day: ordinal(income.day),
  };
  return income.account
    ? t('month.main_income_is_described', {
        ...values,
        description: income.payer,
        account: income.account,
      })
    : t('month.main_income_is', { ...values, payer: income.payer });
}

/** What Rahvo takes for the next arrival of the main income. */
export function recognises(income: MainIncome, currency: string): string {
  const values = {
    from: amount(income.from_minor, currency),
    to: amount(income.to_minor, currency),
    day: ordinal(income.day),
  };
  return income.account
    ? t('month.recognises_described', {
        ...values,
        description: income.payer,
        account: income.account,
      })
    : t('month.recognises', { ...values, payer: income.payer });
}

/** "26–28 Dec", when the salary is expected. */
export function expectedRange(month: Month): string {
  const expected = month.period.expected;
  return expected ? dayRange(expected.from, expected.to) : '';
}

/**
 * Where the month stands with its end: closed, the calendar, a salary to wait
 * for, one that is due about now, or one that is late.
 */
export function ending(month: InPeriod): 'closed' | 'calendar' | 'salary' | 'due' | 'late' {
  const { period } = month;
  if (period.ending === 'closed') return 'closed';
  if (period.ending === 'calendar_month') return 'calendar';
  if (period.expected?.late) return 'late';
  return period.days_left === null ? 'due' : 'salary';
}

/** The line under the title: "27 Nov – 26 Dec · day 22 of 30". */
export function subtitle(month: InPeriod): string {
  const { start, end, day, days } = month.period;
  const range = dayRange(start, end);
  switch (ending(month)) {
    case 'closed':
      return t('month.sub_closed', { range });
    case 'calendar':
      return t('month.sub_calendar', { range });
    case 'late':
      return t('month.sub_late', { start: shortDay(start), day: day ?? 0 });
    case 'due':
      return t('month.sub_due', { start: shortDay(start), day: day ?? 0 });
    case 'salary':
      return t('month.sub_day', { range, day: day ?? 0, days });
  }
}

export function lineLabel(key: LineKey, month: Month): string {
  if (key === 'free_now') return t(isClosed(month) ? 'month.line_result' : 'month.free_now');
  if (key === 'unplanned' && isClosed(month)) return t('month.line_unplanned_closed');
  return t(`month.line_${key}`);
}

/** The same in full, as the detail is titled: "Carried from November". */
export function lineTitle(key: LineKey, month: Month): string {
  return key === 'carried' && month.previous
    ? t('month.line_carried_from', { month: monthName(month.previous.month) })
    : lineLabel(key, month);
}

export function itemsOf(month: Month, type: MonthItem['type']): MonthItem[] {
  return month.items.filter((item) => item.type === type);
}

/** The items that went over their plan, on any line. */
export function overItems(month: Month): MonthItem[] {
  return month.items.filter((item) => item.type !== 'expected_income' && item.over_minor > 0);
}

/** "9 days to salary · €12.52 a day" */
export function daysLine(month: Month, currency: string): string {
  const { days_left } = month.period;
  const perDay = month.cascade.per_day_minor;
  const parts: string[] = [];
  if (days_left !== null) {
    const until = t(ending(month) === 'calendar' ? 'month.to_month_end' : 'month.to_salary');
    parts.push(`${tn('month.days', days_left)} ${until}`);
  } else if (ending(month) === 'calendar') {
    parts.push(t('month.last_day'));
  }
  if (perDay !== null) parts.push(t('month.a_day', { amount: amount(perDay, currency) }));
  return parts.join(' · ');
}

/** What a line is made of, in a few words. */
export function lineMeta(key: LineKey, month: Month, currency: string): string {
  const closed = isClosed(month);
  const nothing = t(closed ? 'month.meta_nothing_closed' : 'month.meta_nothing');
  switch (key) {
    case 'income': {
      const count = month.income.length;
      if (count === 0) return nothing;
      if (!month.income.some((credit) => credit.main_income)) {
        return tn('month.meta_credits', count);
      }
      return count === 1
        ? t('month.meta_salary')
        : t('month.meta_salary_other', { count: count - 1 });
    }
    case 'carried': {
      const { previous } = month;
      if (!previous) return t('month.meta_first');
      if (previous.result_minor === 0) {
        return t('month.meta_from', { month: monthName(previous.month) });
      }
      const share = capital(carryShare(month, previous, currency));
      return closed ? share : t('month.meta_changeable', { share });
    }
    case 'fixed':
    case 'saving':
      return reservedMeta(key, month, currency);
    case 'variable': {
      const items = itemsOf(month, 'variable');
      if (items.length === 0) return t('month.meta_not_planned');
      const spent = amount(sum(items, 'actual_minor'), currency);
      return closed
        ? t('month.meta_spent_closed', { spent })
        : t('month.meta_spent', { spent, planned: amount(sum(items, 'planned_minor'), currency) });
    }
    case 'free_to_spend':
      return t('month.meta_leaves');
    case 'unplanned': {
      const count = month.unplanned.length;
      return count === 0 ? nothing : tn('month.meta_expenses', count);
    }
    case 'overrun': {
      const names = overItems(month).map((item) => item.name);
      return names.length === 0
        ? t('month.meta_not_over')
        : t('month.meta_over', { names: names.join(', ') });
    }
    case 'free_now':
      switch (ending(month)) {
        case 'closed':
          return t('month.meta_result', { month: monthName(month.period.month) });
        case 'late':
          return t('month.late_expected', { range: expectedRange(month) });
        case 'due':
          return t('month.due_expected', { range: expectedRange(month) });
        default:
          return daysLine(month, currency);
      }
  }
}

/** How much of the result before was carried: "all of its result". */
export function carryShare(month: Month, previous: ClosedPeriod, currency: string): string {
  switch (previous.carry.kind) {
    case 'all':
      return t('month.share_all');
    case 'nothing':
      return t('month.share_nothing');
    case 'part':
      return t('month.share_part', {
        part: amount(Math.abs(month.cascade.carried_minor ?? 0), currency),
        result: amount(Math.abs(previous.result_minor), currency),
      });
  }
}

/**
 * What carrying this much (without its sign) does to both months: "December
 * starts clean. November keeps its −€80.00."
 */
export function carryOutcome(
  month: Month,
  previous: ClosedPeriod,
  kind: Carry['kind'],
  carried: number,
  currency: string,
): string {
  const next = title(month);
  const from = capital(monthName(previous.month));
  const result = previous.result_minor;
  if (carried === 0) {
    return t('month.carry_clean', { next, month: from, result: amount(result, currency) });
  }
  const starts = t(result < 0 ? 'month.carry_tighter' : 'month.carry_looser', {
    next,
    amount: amount(carried, currency),
  });
  if (kind === 'all') return starts;
  const rest = amount((Math.abs(result) - carried) * Math.sign(result), currency);
  return `${starts} ${t('month.carry_keeps', { month: from, rest })}`;
}

/** "6 of 7 paid · €120.00 to come" */
function reservedMeta(key: 'fixed' | 'saving', month: Month, currency: string): string {
  const moved = key === 'saving' ? month.other_saving.length : 0;
  const all = itemsOf(month, key);
  // What only puts a part aside, or gives one back, has nothing to pay here.
  const apart = ['skipped', 'put_aside', 'ended'];
  const items = all.filter((item) => !apart.includes(item.status));
  const parts: string[] = [];
  if (items.length > 0) {
    const unpaid = items.filter((item) => item.status !== 'paid');
    const missing = items.filter((item) => item.status === 'missing').length;
    parts.push(
      t(key === 'fixed' ? 'month.meta_paid' : 'month.meta_done', {
        done: items.length - unpaid.length,
        total: items.length,
      }),
    );
    if (isClosed(month)) {
      const waiting = unpaid.filter((item) => item.status === 'moved').length;
      const never = unpaid.length - waiting;
      if (never > 0) parts.push(t('month.meta_never_paid', { count: never }));
      if (waiting > 0) parts.push(t('repeat.meta_moved', { count: waiting }));
    } else if (missing > 0) {
      parts.push(t('month.meta_missing', { count: missing }));
    } else if (unpaid.length > 0) {
      const left = amount(sum(unpaid, 'counted_minor'), currency);
      parts.push(t('month.meta_to_come', { amount: left }));
    }
  }
  const aside = all.filter((item) => item.status === 'put_aside').length;
  if (aside > 0) parts.push(tn('repeat.meta_parts', aside));
  if (key === 'fixed' && month.instalments.length > 0)
    parts.push(tn('month.meta_instalments', month.instalments.length));
  if (moved > 0) parts.push(t('month.meta_moved', { count: moved }));
  if (key === 'saving' && month.taken_from_savings.length > 0) {
    const taken = amount(0 - month.cascade.taken_from_savings_minor, currency);
    parts.push(t('month.meta_taken', { amount: taken }));
  }
  return parts.length > 0 ? parts.join(' · ') : t('month.meta_not_planned');
}

function sum(
  items: MonthItem[],
  field: 'actual_minor' | 'planned_minor' | 'counted_minor',
): number {
  return items.reduce((total, item) => total + item[field], 0);
}

/** What one plan item did this month. */
export function itemMeta(item: MonthItem, month: Month, currency: string): string {
  const figures = (minor: number) => amount(minor, currency);
  if (item.rhythm) return monthRhythm(item, month, currency);
  if (item.status === 'skipped') return t('month.item_skipped');
  if (item.type === 'variable') {
    const parts = [
      t('month.item_spent', {
        actual: figures(item.actual_minor),
        planned: figures(item.planned_minor),
      }),
      tn('month.item_payments', item.payments.length),
    ];
    const left = item.planned_minor - item.actual_minor;
    if (!isClosed(month) && left > 0) parts.push(t('month.item_left', { amount: figures(left) }));
    return parts.join(' · ');
  }
  if (item.status === 'paid') {
    const day = item.last_payment_on ? shortDay(item.last_payment_on) : '';
    const paid = t(item.type === 'saving' ? 'month.item_done' : 'month.item_paid', { day }).trim();
    const parts = [paid];
    const to = item.type === 'saving' ? item.payments.at(-1)?.other_side : null;
    if (to) parts.push(t('month.item_to', { account: to.account }));
    if (item.actual_minor !== item.planned_minor) {
      parts.push(t('month.item_planned', { amount: figures(item.planned_minor) }));
    }
    return parts.join(' · ');
  }
  if (isClosed(month)) return t('month.item_never_paid', { month: monthName(month.period.month) });
  if (!item.due_on) return t('month.item_to_come');
  const day = shortDay(item.due_on);
  return t(item.status === 'missing' ? 'month.item_missing' : 'month.item_due', { day });
}

/** The two sides of a transfer the month shows, the one that sent first. */
export interface Sides {
  from: Side;
  to: Side;
}
export interface Side {
  account: string;
  booked_on: string | null;
  amount_minor: number | null;
  currency: string;
}

/** Null when it is no transfer, or its other side isn't known. */
export function sidesOf(tx: MonthTransaction, currency: string): Sides | null {
  if (!tx.other_side) return null;
  const { account, booked_on, amount_minor } = tx;
  const here: Side = { account, booked_on, amount_minor, currency };
  return amount_minor < 0 ? { from: here, to: tx.other_side } : { from: tx.other_side, to: here };
}

/** "2 Dec, 2 Nov and 1 Oct" */
export function dayList(days: string[]): string {
  return listOf(days.map(shortDay));
}

/** Two letters for a transaction, as it has no logo. */
export function initials(transaction: MonthTransaction): string {
  const [first = '?', second] = transaction.name.split(/[^\p{L}\p{N}]+/u).filter(Boolean);
  const letters = second ? first.charAt(0) + second.charAt(0) : first.slice(0, 2);
  return letters.toLocaleUpperCase();
}

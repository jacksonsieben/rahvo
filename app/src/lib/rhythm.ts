/*
 * The words of the plan items that don't come every month (spec 04): how often
 * one comes, when the next is, and what was put aside for it. When each one
 * falls comes from the API; nothing here works it out.
 */
import type {
  ComingUp,
  Month,
  MonthItem,
  PlanItemOutlook,
  PlanOutlook,
  Repeat,
  Window,
} from './api/client';
import {
  addDays,
  capital,
  dayRange,
  daysBetween,
  listOf,
  monthName,
  nextMonth,
  shortDay,
} from './dates';
import { t, tn } from './i18n/index.svelte';
import { amount } from './month/text';

const YEAR = 12;
/** A date this far away says its year too. */
const FAR_DAYS = 330;

/** "Every year", "About every 6–8 weeks". */
export function rhythmName(repeat: Repeat): string {
  switch (repeat.kind) {
    case 'every_months':
      return repeat.every % YEAR === 0
        ? tn('repeat.years', repeat.every / YEAR)
        : tn('repeat.months', repeat.every);
    case 'every_weeks':
      return tn('repeat.weeks', repeat.every);
    case 'about_weeks':
      return t('repeat.about', { from: repeat.every, to: repeat.to });
    case 'once':
      return t('repeat.once');
  }
}

/** The same inside a sentence: "every year". */
export function rhythmInside(repeat: Repeat): string {
  const name = rhythmName(repeat);
  return name.charAt(0).toLocaleLowerCase() + name.slice(1);
}

/** "12 Jan", "27 Jan – 10 Feb", or "14 Mar 2028" when it is far from `today`. */
export function whenText({ on, until }: Window, today = ''): string {
  const far = today !== '' && daysBetween(today, until) > FAR_DAYS;
  return far ? `${dayRange(on, until)} ${until.slice(0, 4)}` : dayRange(on, until);
}

/** The day it is, as the open month was worked out. */
export function todayIn({ period }: Pick<Month, 'period'>): string {
  return period.day === null ? period.end : addDays(period.start, period.day - 1);
}

/** What the plan says under an item, in parts. */
export function planRhythm(
  repeat: Repeat,
  ahead: PlanItemOutlook | undefined,
  now: MonthItem | undefined,
  { currency, today }: { currency: string; today: string },
): string[] {
  const parts = [rhythmName(repeat)];
  const next = ahead?.next;
  const inWeeks = repeat.kind === 'every_weeks' || repeat.kind === 'about_weeks';
  const paid =
    now && now.payments.length > 0
      ? now.last_payment_on
      : inWeeks
        ? (ahead?.last_paid_on ?? null)
        : null;
  if (paid) parts.push(t('repeat.paid', { day: whenText({ on: paid, until: paid }) }));
  if (now?.status === 'skipped') parts.push(t('repeat.skipped'));
  if (!next) return parts;
  const when = whenText(next.due, today);
  if (now?.status === 'missing') parts.push(t('repeat.late', { when }));
  else if (repeat.kind === 'once') parts.push(t('repeat.to_come', { when }));
  else parts.push(t('repeat.next', { when }));
  if (ahead.spread) {
    parts.push(
      t('repeat.put_aside', {
        put: amount(next.put_aside_minor, currency),
        amount: amount(next.amount_minor, currency),
      }),
    );
  }
  return parts;
}

/** What a month says under an item that doesn't come every month. */
export function monthRhythm(item: MonthItem, month: Month, currency: string): string {
  const { rhythm } = item;
  if (!rhythm) return '';
  const figure = (minor: number) => amount(minor, currency);
  const name = monthName(month.period.month);
  if (item.status === 'ended') return t('repeat.ended');
  const parts: string[] = [];
  const due = item.due_on
    ? whenText({ on: item.due_on, until: rhythm.until ?? item.due_on }, todayIn(month))
    : '';
  const { part, repeat } = rhythm;
  if (item.status === 'put_aside') {
    parts.push(t('repeat.part'));
    if (part) {
      parts.push(
        t('repeat.part_of', {
          put: figure(part.put_aside_minor),
          amount: figure(rhythm.amount_minor),
        }),
        t('repeat.part_due', { when: whenText(part.due, todayIn(month)) }),
      );
    }
    return parts.join(' · ');
  }
  if (repeat) parts.push(rhythmName(repeat));
  switch (item.status) {
    case 'moved':
      parts.push(t('repeat.moved', { month: name }));
      break;
    case 'missing':
      parts.push(t('repeat.late', { when: due }));
      break;
    case 'due':
      if (due) parts.push(t('repeat.to_come', { when: due }));
      break;
    case 'skipped':
      parts.push(t('repeat.skipped'));
      break;
    case 'envelope':
      parts.push(
        t('month.item_spent', {
          actual: figure(item.actual_minor),
          planned: figure(rhythm.amount_minor),
        }),
      );
      break;
    case 'paid':
      if (item.last_payment_on)
        parts.push(t('repeat.paid', { day: shortDay(item.last_payment_on) }));
  }
  if (rhythm.before_minor > 0)
    parts.push(
      t(repeat ? 'repeat.before' : 'repeat.back', { amount: figure(rhythm.before_minor) }),
    );
  const settled = item.status === 'paid' || item.status === 'skipped';
  if (settled && repeat && rhythm.next)
    parts.push(t('repeat.next', { when: whenText(rhythm.next, todayIn(month)) }));
  return parts.join(' · ');
}

/** What is said of one whose date passed: how it is, and what is still reserved. */
export function lateText(
  item: MonthItem,
  month: Month,
  currency: string,
): { title: string; text: string } | null {
  const repeat = item.rhythm?.repeat;
  if (!item.rhythm || !repeat) return null;
  const { last_paid_on, until, amount_minor } = item.rhythm;
  const reserved = t('repeat.still_reserved', { amount: amount(amount_minor, currency) });
  const last = last_paid_on ?? (repeat.kind === 'about_weeks' ? repeat.on : null);
  if ((repeat.kind === 'about_weeks' || repeat.kind === 'every_weeks') && last) {
    const count = Math.floor(daysBetween(last, todayIn(month)) / 7);
    return {
      title: tn('repeat.weeks_since', count, { name: item.name }),
      text: t('repeat.usually', {
        rhythm: rhythmInside(repeat),
        month: monthName(month.period.month),
      }),
    };
  }
  const on = item.due_on ?? repeat.on;
  return {
    title: t('repeat.not_paid', { name: item.name, when: whenText({ on, until: until ?? on }) }),
    text: reserved,
  };
}

/** What is said, in the last days of a month, of what falls in the next. */
export function comingText(
  one: ComingUp,
  month: Month,
  currency: string,
): { title: string; text: string } {
  const next = monthName(nextMonth(month.period.month));
  const title = t(one.due.on === one.due.until ? 'repeat.coming_on' : 'repeat.coming_around', {
    month: next,
    name: one.name,
    amount: amount(one.amount_minor, currency),
    when: whenText(one.due),
  });
  const rest = one.amount_minor - one.put_aside_minor;
  const values = { put: amount(one.put_aside_minor, currency), rest: amount(rest, currency) };
  if (one.put_aside_minor <= 0)
    return { title, text: t('repeat.coming_nothing', { month: capital(next) }) };
  if (rest <= 0) return { title, text: t('repeat.coming_all') };
  return { title, text: t('repeat.coming_rest', { ...values, month: next }) };
}

/** "Coming up next month: Car insurance €420.00 and Barber €22.00." */
export function comingLine(coming: ComingUp[], currency: string): string {
  const items = coming.map((one) => `${one.name} ${amount(one.amount_minor, currency)}`);
  return t('repeat.coming_line', { items: listOf(items) });
}

/** The words for leaving an item out this time: a one-off item never comes back. */
export function skipWords(item: MonthItem | undefined, name: string, month: string) {
  const repeat = item?.rhythm?.repeat;
  if (repeat?.kind === 'once')
    return {
      label: t('repeat.wont'),
      title: t('repeat.wont_ask', { name }),
      text: t('repeat.wont_text', { month }),
      done: t('repeat.wont_done'),
    };
  if (repeat)
    return {
      label: t('repeat.not_now'),
      title: t('repeat.not_now_ask', { name }),
      text: t('repeat.not_now_text', { month }),
      done: t('repeat.not_now_done'),
    };
  return {
    label: t('plan.skip'),
    title: t('plan.skip_ask', { name, month }),
    text: t('plan.skip_text', { month }),
    done: t('plan.skipped_now'),
  };
}

/** Whether leaving it out this time means something: one is expected, or was left out. */
export function maySkip(item: MonthItem | undefined): boolean {
  if (!item || item.payments.length > 0) return false;
  const expected = ['due', 'missing', 'skipped'].includes(item.status);
  // An envelope or a saving of every month has nothing to skip.
  return expected && (item.type === 'fixed' || !!item.rhythm);
}

/* ------------------------------------------------------ the months ahead */

/** What falls in one of the months ahead. */
export interface Falling {
  item: PlanItemOutlook;
  /** When exactly is not known. */
  around: boolean;
  due: Window;
  amount_minor: number;
  put_aside_minor: number;
}

/** What is spent or saved, without the money expected. */
export function ahead({ items }: PlanOutlook): PlanItemOutlook[] {
  return items.filter(({ type }) => type !== 'expected_income');
}

export function fallingIn(outlook: PlanOutlook, month: number): Falling[] {
  return ahead(outlook).flatMap((item) =>
    item.occurrences
      .filter((one) => one.month === month)
      .map((one) => ({
        item,
        around: !one.paid && one.due.on !== one.due.until,
        due: one.due,
        amount_minor: one.amount_minor,
        put_aside_minor: one.put_aside_minor,
      })),
  );
}

/** The next months with something in them, after the open one. */
export function nextMonthsWith(
  outlook: PlanOutlook,
  count: number,
): { month: string; falling: Falling[] }[] {
  return outlook.months
    .map(({ month }, at) => ({ month, falling: at > 0 ? fallingIn(outlook, at) : [] }))
    .filter(({ falling }) => falling.length > 0)
    .slice(0, count);
}

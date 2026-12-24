/*
 * Analytics (docs/spec/06-analytics.md): the period on screen, and how its
 * figures are written and drawn. Every figure comes from the API.
 */
import {
  ApiError,
  type Api,
  type CategorySpending,
  type PeriodRef,
  type Projection,
  type Spending,
  type SpendingView,
  type TrendsView,
} from './api/client';
import { capital, monthName, shortMonth } from './dates';
import { cell, TINT } from './dm';
import { locale, t, tn } from './i18n/index.svelte';
import { minorPerUnit, money, wholeMoney } from './money';
import { amount, ending, HIDDEN, subtitle } from './month/text';
import { prefs } from './prefs.svelte';

export type LineName = 'came_in' | 'spent' | 'kept' | 'left';

/**
 * What a panel is about: a category, one of the four lines, how the projection
 * is worked out, or the picker.
 */
export type Opened =
  | { what: 'category'; category: string | null }
  | { what: LineName | 'left_out' | 'method' | 'picker' };

/** Several periods added up, up to the open one. */
export type Range = 'last_3' | 'last_6' | 'year';

/** What to look at: a range, or the period holding a day (null: the open one). */
export type Choice = { range: Range } | { from: string | null };

/** The periods of a range, newest first as they are offered. */
export function inRange(range: Range, periods: PeriodRef[]): PeriodRef[] {
  if (range !== 'year') return periods.slice(0, range === 'last_3' ? 3 : 6);
  const year = periods[0]?.month.slice(0, 4);
  return periods.filter(({ month }) => month.startsWith(`${year}-`));
}

/** The analytics on screen, and what was chosen to look at. */
export class AnalyticsData {
  view = $state.raw<SpendingView | null>(null);
  trends = $state.raw<TrendsView | null>(null);
  /** Null too while only some accounts are looked at: the plan is of none. */
  projection = $state.raw<Projection | null>(null);
  loading = $state(false);
  error = $state.raw<unknown>(null);
  /** A day of the period to show; null for the open one. */
  from = $state<string | null>(null);
  /** Several periods instead of that one. */
  range = $state<Range | null>(null);
  /** The accounts to look at; none for all of them. */
  accounts = $state.raw<string[]>([]);
  /** Only the newest answer counts. */
  #asked = 0;

  async load(api: Api, today: string): Promise<void> {
    const asked = ++this.#asked;
    this.loading = true;
    try {
      const { accounts } = this;
      const offered = this.view?.spending?.periods ?? [];
      const first = this.range && inRange(this.range, offered).at(-1)?.start;
      if (!first) this.range = null;
      const [view, trends, projected] = await Promise.all([
        api.spending(today, locale(), first || this.from, accounts, first ? today : null),
        api.trends(today, locale(), accounts),
        accounts.length > 0 ? null : api.projection(today),
      ]);
      if (asked !== this.#asked) return;
      this.view = view;
      this.trends = trends;
      this.projection = projected?.projection ?? null;
      this.error = null;
    } catch (error) {
      if (asked !== this.#asked) return;
      const chosen = this.from !== null || this.range !== null || this.accounts.length > 0;
      if (chosen && error instanceof ApiError && error.status === 404) {
        // A chosen account or period is gone by now: show the open one, whole.
        this.from = null;
        this.range = null;
        this.accounts = [];
        return this.load(api, today);
      }
      this.error = error;
    } finally {
      if (asked === this.#asked) this.loading = false;
    }
  }

  /** Forgets everything: someone else may sign in. */
  clear(): void {
    this.#asked++;
    this.view = null;
    this.trends = null;
    this.projection = null;
    this.loading = false;
    this.error = null;
    this.from = null;
    this.range = null;
    this.accounts = [];
  }
}

/* ------------------------------------------------------------- the words */

export function isOpen({ period }: Pick<Spending, 'period'>): boolean {
  return period.ending !== 'closed';
}

/** Whether several periods are added up: a sum has no usual and no day. */
export function isRange({ added }: Pick<Spending, 'added'>): boolean {
  return added.length > 0;
}

/** "Jul – Dec" */
export function span(periods: PeriodRef[]): string {
  const names = [periods[0], periods.at(-1)].map((one) => (one ? shortMonthName(one) : ''));
  return names[0] === names[1] ? (names[0] ?? '') : names.join(' – ');
}

function shortMonthName({ month }: { month: string }): string {
  return capital(shortMonth(month));
}

/** "December", or "Jul – Dec" for several. */
export function periodName(spending: Spending): string {
  return isRange(spending) ? span(spending.added) : capital(monthName(spending.period.month));
}

/** The same, and that it isn't over: "December · so far". */
export function periodSoFar(spending: Spending): string {
  const month = periodName(spending);
  return isOpen(spending) ? t('analytics.month_so_far', { month }) : month;
}

/** "December · 27 Nov – 26 Dec · day 22 of 30" */
export function periodLine(spending: Spending): string {
  if (isRange(spending)) {
    const month = monthName(spending.period.month);
    return tn('analytics.added_up', spending.added.length, { month });
  }
  const line = `${capital(monthName(spending.period.month))} · ${subtitle(spending)}`;
  return spending.partial ? `${line} · ${t('analytics.partial')}` : line;
}

export function categoryName({ name }: Pick<CategorySpending, 'name'>): string {
  return name ?? t('category.none');
}

/** A share of a total, "12%"; a dash when there is no total to share. */
export function percent(part: number, whole: number): string {
  if (whole <= 0) return '—';
  return new Intl.NumberFormat(locale(), { style: 'percent' }).format(part / whole);
}

/** What was spent, written as money that left. */
export function spentText(minor: number, currency: string): string {
  return amount(0 - minor, currency);
}

/** Under a category's name: its share, and its usual when it is well above it. */
export function categoryMeta(
  category: CategorySpending,
  spending: Spending,
  currency: string,
): string {
  const parts = [percent(category.spent_minor, spending.spent_minor)];
  if (category.category === null) {
    parts.push(tn('analytics.to_categorise', category.transactions.length));
  } else if (category.above_usual && category.usual_minor !== null) {
    const usual = { amount: amount(category.usual_minor, currency) };
    parts.push(t(isOpen(spending) ? 'analytics.usually_by_now' : 'analytics.usually', usual));
  }
  return parts.join(' · ');
}

/** The day of an open period: "Day 22 of ~30", or that its end isn't known. */
export function dayFact(spending: Spending): { lead: string; rest: string } {
  const { day, days } = spending.period;
  const lead = t('analytics.day', { day: day ?? 0 });
  switch (ending(spending)) {
    case 'late':
      return { lead, rest: `· ${t('analytics.salary_late')}` };
    case 'due':
      return { lead, rest: `· ${t('analytics.salary_due')}` };
    case 'calendar':
      return { lead, rest: t('analytics.of_days', { days }) };
    default:
      return { lead, rest: t('analytics.of_about', { days }) };
  }
}

/* ----------------------------------------------------------- the drawing */

/** A part of a whole as a row of `total` cells; a small one still shows. */
export function shareCells(part: number, whole: number, total: number): string {
  const share = part > 0 && whole > 0 ? Math.round((part / whole) * total) : -1;
  const lit = share < 0 ? 0 : Math.min(total, Math.max(1, share));
  let body = '';
  for (let x = 0; x < total; x++) {
    body +=
      x < lit
        ? cell('triangle', x, 0, TINT.triangle)
        : cell('circle', x, 0, 'var(--dot)').replace('r=".42"', 'r=".14"');
  }
  return `<svg class="an-cells" viewBox="0 0 ${total} 1" aria-hidden="true">${body}</svg>`;
}

/** Height of the tallest bar, in bars' widths. */
export const BAR_ROWS = 8;

export interface Bar {
  /** The month's first letters. */
  label: string;
  /** All of it in words, for who listens. */
  name: string;
  value: string;
  height: number;
  partial: boolean;
}

/** A category in the last periods, one bar each. */
export function recentBars(
  category: CategorySpending,
  recent: Spending['recent'],
  currency: string,
): Bar[] {
  const top = Math.max(1, ...category.recent_minor);
  const short = new Intl.NumberFormat(locale(), { maximumFractionDigits: 0 });
  return recent.map(({ month, partial }, i) => {
    const minor = category.recent_minor[i] ?? 0;
    const name = capital(monthName(month));
    return {
      label: name.slice(0, 3).toLocaleUpperCase(locale()),
      name: `${name}: ${amount(minor, currency)}`,
      value: prefs.hideAmounts ? '' : short.format(minor / minorPerUnit(currency)),
      height: (Math.max(0, minor) / top) * BAR_ROWS,
      partial,
    };
  });
}

/** An amount in the space over a bar: "€1.9k", or "€840" under a thousand. */
export function shortMoney(minor: number, currency: string): string {
  if (prefs.hideAmounts) return '';
  if (Math.abs(minor) < 1000 * minorPerUnit(currency)) return wholeMoney(minor, currency);
  return `${money(minor / 1000, currency, { decimals: 1 })}k`;
}

/** An amount without its cents, for a table. */
export function roundMoney(minor: number, currency: string): string {
  return prefs.hideAmounts ? HIDDEN : wholeMoney(minor, currency);
}

export interface TrendBar extends Bar {
  start: string;
  /** How much taller it gets by its close, as projected. */
  still: number;
}

/**
 * What was spent in each of the last `count` periods, and where the usual goes.
 * Heights are parts of the tallest: the open one's as projected, when it is.
 */
export function trendBars(
  trends: TrendsView,
  projection: Projection | null,
  count: number,
): { bars: TrendBar[]; usual: number | null } {
  const { currency, usual_minor } = trends;
  const atClose = projection?.close?.spent_minor ?? null;
  const periods = trends.periods.slice(-count).map((period) => {
    const spent = period.lines.spent_minor;
    return { period, spent, close: period.open ? atClose : null };
  });
  const top = Math.max(1, usual_minor ?? 0, ...periods.map((one) => one.close ?? one.spent));
  const part = (minor: number) => Math.max(0, minor) / top;
  const bars = periods.map(({ period, spent, close }) => {
    const words = [`${capital(monthName(period.month))}: ${amount(spent, currency)}`];
    if (period.open) words[0] += ` ${t('analytics.so_far')}`;
    if (close !== null) {
      words.push(t('analytics.about_at_close', { amount: amount(close, currency) }));
    }
    if (period.partial) words.push(t('analytics.partial'));
    const value = shortMoney(close ?? spent, currency);
    return {
      start: period.start,
      label: shortMonthName(period).slice(0, 3).toLocaleUpperCase(locale()),
      name: words.join(' · '),
      value: close !== null && value ? `${value}?` : value,
      height: part(spent),
      still: close === null ? 0 : Math.max(0, part(close) - part(spent)),
      partial: period.partial,
    };
  });
  return { bars, usual: usual_minor === null ? null : part(usual_minor) };
}

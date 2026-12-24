/*
 * Analytics (docs/spec/06-analytics.md): the period on screen, and how its
 * figures are written and drawn. Every figure comes from the API.
 */
import {
  ApiError,
  type Api,
  type CategorySpending,
  type Spending,
  type SpendingView,
} from './api/client';
import { capital, monthName } from './dates';
import { cell, TINT } from './dm';
import { locale, t, tn } from './i18n/index.svelte';
import { minorPerUnit } from './money';
import { amount, ending, subtitle } from './month/text';
import { prefs } from './prefs.svelte';

export type LineName = 'came_in' | 'spent' | 'kept' | 'left';

/** What a panel is about: a category, one of the four lines, or the picker. */
export type Opened =
  { what: 'category'; category: string | null } | { what: LineName | 'left_out' | 'picker' };

/** The analytics on screen, and what was chosen to look at. */
export class AnalyticsData {
  view = $state.raw<SpendingView | null>(null);
  loading = $state(false);
  error = $state.raw<unknown>(null);
  /** A day of the period to show; null for the open one. */
  from = $state<string | null>(null);
  /** The accounts to look at; none for all of them. */
  accounts = $state.raw<string[]>([]);
  /** Only the newest answer counts. */
  #asked = 0;

  async load(api: Api, today: string): Promise<void> {
    const asked = ++this.#asked;
    this.loading = true;
    try {
      const view = await api.spending(today, locale(), this.from, this.accounts);
      if (asked !== this.#asked) return;
      this.view = view;
      this.error = null;
    } catch (error) {
      if (asked !== this.#asked) return;
      const chosen = this.from !== null || this.accounts.length > 0;
      if (chosen && error instanceof ApiError && error.status === 404) {
        // A chosen account or period is gone by now: show the open one, whole.
        this.from = null;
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
    this.loading = false;
    this.error = null;
    this.from = null;
    this.accounts = [];
  }
}

/* ------------------------------------------------------------- the words */

export function isOpen({ period }: Pick<Spending, 'period'>): boolean {
  return period.ending !== 'closed';
}

/** "December · 27 Nov – 26 Dec · day 22 of 30" */
export function periodLine(spending: Spending): string {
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

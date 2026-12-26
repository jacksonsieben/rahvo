/* Card purchases in instalments, in words and cells (docs/spec/07-credit-cards.md). */
import type {
  DeclinedInstalment,
  Instalment,
  InstalmentInterest,
  InstalmentPlan,
  InstalmentState,
  MonthInstalment,
} from './api/client';
import { cell, TINT } from './dm';
import { locale, t, tn } from './i18n/index.svelte';
import { amount } from './month/text';

const CELL_PX = 14;
/** A plan of many instalments gets smaller cells, not a wider row. */
const WIDTH_PX = 240;

/** One cell for each: ■ billed, ◗ on the open statement, ○ to come. */
export function planCells(states: readonly InstalmentState[]): string {
  const body = states.map((state, x) => {
    switch (state) {
      case 'billed':
        return cell('square', x, 0, TINT.square);
      case 'unseen':
        return cell('square', x, 0, 'var(--ink-3)');
      case 'open':
        return cell('half', x, 0, TINT.half);
      case 'to_come':
        return cell('ring', x, 0, 'var(--ink-3)');
      case 'dropped':
        return cell('circle', x, 0, 'var(--dot)').replace('r=".42"', 'r=".18"');
    }
  });
  const width = Math.min(states.length * CELL_PX, WIDTH_PX);
  return `<svg class="cd-inst" viewBox="0 0 ${states.length} 1" style="width:${width}px" aria-hidden="true">${body.join('')}</svg>`;
}

export const statesOf = ({ instalments }: InstalmentPlan) => instalments.map(({ state }) => state);

/** The ones no statement asks for yet. */
export const toCome = ({ instalments }: InstalmentPlan) =>
  instalments.filter(({ state }) => state === 'to_come');

/** Whether something of it is still to be billed. */
export const isRunning = ({ instalments }: InstalmentPlan) =>
  instalments.some(({ state }) => state === 'open' || state === 'to_come');

export const sumOf = (instalments: readonly Instalment[]) =>
  instalments.reduce((sum, { amount_minor }) => sum + amount_minor, 0);

/** The bank booked it whole, and the person split it. */
export const isSplit = ({ purchase_minor }: InstalmentPlan) => purchase_minor !== null;

/** The interest and the tax inside one: zero when it has none. */
export const chargesIn = ({ charges }: Instalment) =>
  charges ? charges.interest.amount_minor + charges.tax.amount_minor : 0;

/** The one a plan ends at pays all that was left, whatever is said of it. */
export const hasTheRest = ({ ended, instalments }: InstalmentPlan, { number }: Instalment) =>
  ended !== null && number === instalments.filter(({ state }) => state !== 'dropped').length;

/** 9900 is "9.9%". */
const percent = (millipct: number) =>
  `${new Intl.NumberFormat(locale(), { maximumFractionDigits: 3 }).format(millipct / 1000)}%`;

/** "9.9% a year + 4% tax on it" */
export function interestText({ rate_millipct, tax_millipct }: InstalmentInterest): string {
  const rate = percent(rate_millipct);
  return tax_millipct === 0
    ? t('cards.rate_only', { rate })
    : t('cards.rate_and_tax', { rate, tax: percent(tax_millipct) });
}

/** "€600.00 in 6 · 2 billed · split by you" */
export function planMeta(plan: InstalmentPlan, currency: string): string {
  const count = plan.instalments.length;
  const billed = plan.instalments.filter(({ state }) => state === 'billed' || state === 'unseen');
  return [
    t('cards.inst_in', { amount: amount(plan.total_minor, currency), count }),
    tn('cards.inst_done', billed.length),
    t(isSplit(plan) ? 'cards.inst_by_you' : 'cards.inst_found'),
  ].join(' · ');
}

/** The plan a transaction is in: its purchase, or a line of the bank that is part of it. */
export function planWith(plans: readonly InstalmentPlan[], id: string): InstalmentPlan | undefined {
  return plans.find(
    (plan) =>
      plan.transaction_id === id ||
      plan.instalments.some(
        ({ transaction_id, charges }) =>
          transaction_id === id ||
          charges?.interest.transaction_id === id ||
          charges?.tax.transaction_id === id,
      ),
  );
}

export function declinedOf(
  declined: readonly DeclinedInstalment[],
  id: string,
): DeclinedInstalment | undefined {
  return declined.find(({ transaction_id }) => transaction_id === id);
}

/** What each one is: "€100.00", or "€33.34, then €33.33" when it isn't even. */
export function eachText(instalments: readonly Instalment[], currency: string): string {
  const [first, second] = instalments;
  if (!first) return '';
  const lead = amount(first.amount_minor, currency);
  return !second || second.amount_minor === first.amount_minor
    ? lead
    : t('cards.split_amounts', { first: lead, rest: amount(second.amount_minor, currency) });
}

/** A line of the month that several instalments of one purchase may be on. */
export const keyOf = ({ plan_id, number }: Pick<MonthInstalment, 'plan_id' | 'number'>) =>
  `${plan_id} ${number}`;

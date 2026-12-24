/*
 * The words and the drawing of an investment account's screens (spec 08). Every
 * figure comes from the API.
 */
import type { CashChange, Fill, InvestmentMovement, MovementKind, WorthPoint } from './api/client';
import { shortDay } from './dates';
import { cell, TINT, type Shape } from './dm';
import { locale, t, tn, type MessageKey } from './i18n/index.svelte';
import { money } from './money';
import { mark } from './month/cascade';
import { amount, HIDDEN } from './month/text';
import { prefs } from './prefs.svelte';

/** A decimal string as the language writes it: "37.32". */
export function quantity(value: string): string {
  return new Intl.NumberFormat(locale(), { maximumFractionDigits: 8 }).format(Number(value));
}

/** The price of one, in its own currency: it may have more than two decimals. */
export function price(value: string, currency: string): string {
  return new Intl.NumberFormat(locale(), {
    style: 'currency',
    currency,
    minimumFractionDigits: 2,
    maximumFractionDigits: 4,
  }).format(Number(value));
}

/** "37.32 × €135.504", without how many while amounts are hidden. */
export function times(count: string, each: string, currency: string): string {
  return `${prefs.hideAmounts ? HIDDEN : quantity(count)} × ${price(each, currency)}`;
}

/** The name of a currency inside a sentence: "US dollars". */
export function currencyName(currency: string): string {
  return new Intl.NumberFormat(locale(), { style: 'currency', currency, currencyDisplay: 'name' })
    .formatToParts(2)
    .filter(({ type }) => type === 'currency')
    .map(({ value }) => value)
    .join('');
}

const KINDS: Record<Exclude<MovementKind, 'other'>, MessageKey> = {
  deposit: 'invest.deposit',
  withdrawal: 'invest.withdrawal',
  transfer: 'invest.transfer',
  fee: 'invest.fee',
  interest: 'invest.interest',
  lending_interest: 'invest.lending_interest',
  dividend: 'invest.dividend',
  buy: 'invest.buy',
  sell: 'invest.sell',
};

/** "Deposit", "Apple · dividend", "Apple · buy". */
export function movementName({ kind, name }: Pick<CashChange, 'kind' | 'name'>): string {
  if (kind === 'other') return name || '—';
  const what = t(KINDS[kind]);
  return name ? `${name} · ${what.toLocaleLowerCase(locale())}` : what;
}

/** What a movement is for the month, and where the money went or came from. */
export function movementMeta(movement: InvestmentMovement): string {
  const { counts, amount_minor, other_account: account, quantity: shares } = movement;
  const side = account ? t(amount_minor < 0 ? 'invest.to' : 'invest.from', { account }) : '';
  const join = (...parts: string[]) => parts.filter(Boolean).join(' · ');
  switch (counts) {
    case 'saving':
      return join(t('month.line_saving'), side);
    case 'taken_from_savings':
      return join(t('month.taken_from_savings'), side);
    case 'transfer':
      return join(side, t('invest.between'));
    case 'unmatched':
      return t('invest.unmatched');
    case 'inside': {
      const paidOn =
        shares && !prefs.hideAmounts
          ? tn('invest.shares', Number(shares), { count: quantity(shares) })
          : '';
      return join(paidOn, t('invest.inside'));
    }
  }
}

/** Moved in or out, a cost, or what it paid. */
export function movementMark({ kind }: InvestmentMovement): string {
  let shape: Shape = 'circle';
  if (kind === 'deposit' || kind === 'withdrawal' || kind === 'transfer') shape = 'vbar';
  else if (kind === 'fee') shape = 'quarter';
  return mark(shape, TINT[shape]);
}

/** "12 Jan · 3.5 × $228.80 · FX fee €1.13 inside" */
export function fillMeta(fill: Fill, day: string, currency: string): string {
  const count = prefs.hideAmounts ? HIDDEN : quantity(fill.quantity);
  const parts = [
    shortDay(day),
    fill.price_currency ? times(fill.quantity, fill.price, fill.price_currency) : count,
  ];
  if (fill.fx_fee_minor > 0)
    parts.push(t('invest.fx_fee', { amount: amount(fill.fx_fee_minor, currency) }));
  if (fill.other_fees_minor > 0)
    parts.push(t('invest.other_fees', { amount: amount(fill.other_fees_minor, currency) }));
  return parts.join(' · ');
}

/* ------------------------------------------------------- worth over time */

const ROWS = 12;
/** A year, a cell a week. */
const COLUMNS = 52;
const FEWEST = 40;
const AREA = 'color-mix(in srgb, var(--c-green) 22%, transparent)';

export interface WorthChart {
  svg: string;
  /** What the top, the middle and the bottom row stand for, in minor units. */
  axis: [number, number, number];
  /** Weeks drawn before the history starts. */
  before: number;
}

/** The first round amount that holds `highest`. */
function roundUp(highest: number, perUnit: number): number {
  for (let ten = perUnit; ; ten *= 10) {
    for (const step of [1, 2, 4, 6, 8]) {
      if (ten * step >= highest) return ten * step;
    }
  }
}

/** A smaller cell, in the middle of its place. */
function small(shape: Shape, x: number, y: number, fill: string, scale: number): string {
  const [cx, cy] = [x + 0.5, y + 0.5];
  return `<g transform="translate(${cx} ${cy}) scale(${scale}) translate(${-cx} ${-cy})">${cell(shape, x, y, fill)}</g>`;
}

/**
 * ● what it was worth, a cell a week, over a faint area; ▬ what was put in, net.
 * A week in which nothing was read has no ●, and the ones before the history
 * starts are dots. `tip` says a week in words; it must hold no typed text.
 */
export function worthChart(
  points: readonly WorthPoint[],
  perUnit: number,
  tip: ((point: WorthPoint) => string) | null,
): WorthChart {
  const shown = points.slice(-COLUMNS);
  const before = Math.min(COLUMNS - shown.length, Math.max(4, FEWEST - shown.length));
  const highest = Math.max(
    perUnit,
    ...shown.flatMap(({ worth_minor, put_in_minor }) => [worth_minor ?? 0, put_in_minor]),
  );
  const top = roundUp(highest, perUnit);
  const row = (minor: number) =>
    Math.min(ROWS - 1, Math.max(0, ROWS - 1 - Math.round((minor / top) * (ROWS - 1))));

  let body = '';
  for (let x = 0; x < before; x++) {
    for (let y = 0; y < ROWS; y++) body += small('circle', x, y, 'var(--dot)', 0.25);
  }
  shown.forEach((point, i) => {
    const x = before + i;
    const put = row(point.put_in_minor);
    const worth = point.worth_minor === null ? null : row(point.worth_minor);
    let column = '';
    if (worth !== null) {
      for (let y = worth + 1; y < ROWS; y++) {
        if (y !== put) column += small('circle', x, y, AREA, 0.6);
      }
      column += cell('circle', x, worth, i === shown.length - 1 ? 'var(--ink)' : TINT.circle);
    }
    if (put !== worth) column += cell('bar', x, put, 'var(--ink-2)');
    if (tip) {
      const area = `<rect x="${x}" y="0" width="1" height="${ROWS}" fill="transparent"/>`;
      column = `<g><title>${tip(point)}</title>${area}${column}</g>`;
    }
    body += column;
  });
  const width = before + shown.length;
  return {
    svg: `<svg class="ch__svg" viewBox="-0.15 -0.15 ${width + 0.3} ${ROWS + 0.3}" aria-hidden="true">${body}</svg>`,
    axis: [top, top / 2, 0],
    before,
  };
}

/** "€8K": an amount on the axis. */
export function axisLabel(minor: number, currency: string, perUnit: number): string {
  if (prefs.hideAmounts) return HIDDEN;
  return new Intl.NumberFormat(locale(), {
    style: 'currency',
    currency,
    notation: 'compact',
    maximumFractionDigits: 1,
    minimumFractionDigits: 0,
  }).format(minor / perUnit);
}

/** A week of the chart in words: "9 Dec · worth €8,340.63 · €7,000.00 put in". */
export function worthTip(point: WorthPoint, currency: string): string {
  const put_in = money(point.put_in_minor, currency);
  const day = shortDay(point.on);
  return point.worth_minor === null
    ? t('invest.week_unread', { day, put_in })
    : t('invest.week', { day, put_in, worth: money(point.worth_minor, currency) });
}

import { locale } from './i18n/index.svelte';

/** `sign: true` writes "+" before money that came in. */
export interface MoneyOptions {
  sign?: boolean;
  /** How many decimals, when not the currency's own. */
  decimals?: number;
}

/** A real minus, as wide as the digits. */
const MINUS = '−';

function formatter(currency: string, decimals?: number): Intl.NumberFormat {
  return new Intl.NumberFormat(locale(), {
    style: 'currency',
    currency,
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  });
}

/** How many minor units make one: 100 for EUR, 1 for JPY. */
export function minorPerUnit(currency: string): number {
  return 10 ** (formatter(currency).resolvedOptions().maximumFractionDigits ?? 2);
}

/** Minor units as the language writes them: "−€1,232.40", "+€45.00". */
export function money(
  minor: number,
  currency: string,
  { sign = false, decimals }: MoneyOptions = {},
) {
  const text = formatter(currency, decimals).format(Math.abs(minor) / minorPerUnit(currency));
  return (minor < 0 ? MINUS : sign && minor > 0 ? '+' : '') + text;
}

/** Without its cents: "€1,232". */
export function wholeMoney(minor: number, currency: string): string {
  return money(minor, currency, { decimals: 0 });
}

/** The pieces of a figure, for drawing each at its own size. */
export function moneyParts(minor: number, currency: string) {
  const parts = formatter(currency).formatToParts(Math.abs(minor) / minorPerUnit(currency));
  const pick = (...types: string[]) =>
    parts
      .filter((part) => types.includes(part.type))
      .map((part) => part.value)
      .join('');
  return {
    sign: minor < 0 ? MINUS : '',
    currency: pick('currency'),
    units: pick('integer', 'group'),
    decimals: pick('decimal', 'fraction'),
  };
}

/** An amount as it goes in a field: no currency, no grouping. */
export function typedMoney(minor: number, currency: string): string {
  const digits = formatter(currency).resolvedOptions().maximumFractionDigits ?? 2;
  return new Intl.NumberFormat(locale(), {
    useGrouping: false,
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  }).format(minor / 10 ** digits);
}

/**
 * What someone typed as an amount, in minor units, or null when it isn't one.
 * "1.234,56", "1,234.56", "40" and "40,5" all work: the last mark followed by
 * one or two digits starts the decimals.
 */
export function parseMoney(text: string, currency: string): number | null {
  const clean = text.replace(/\s/g, '');
  if (!/^\d[\d.,]*$/.test(clean)) return null;
  const decimals = /[.,](\d{1,2})$/.exec(clean);
  const units = (decimals ? clean.slice(0, decimals.index) : clean).replace(/[.,]/g, '');
  return Math.round(Number(`${units}.${decimals?.[1] ?? '0'}`) * minorPerUnit(currency));
}

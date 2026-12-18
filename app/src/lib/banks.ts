/**
 * Connecting a bank (spec 02): what the screens need besides the API.
 */
import type { ConnectionStatus } from './api/client';

/** The countries whose banks Enable Banking reaches, by their two letters. */
export const COUNTRIES = [
  'AT',
  'BE',
  'BG',
  'CY',
  'CZ',
  'DE',
  'DK',
  'EE',
  'ES',
  'FI',
  'FR',
  'GB',
  'GR',
  'HR',
  'HU',
  'IE',
  'IS',
  'IT',
  'LI',
  'LT',
  'LU',
  'LV',
  'MT',
  'NL',
  'NO',
  'PL',
  'PT',
  'RO',
  'SE',
  'SI',
  'SK',
] as const;

/** A country's name in `locale`, or its two letters when the browser has no name. */
export function countryName(code: string, locale: string): string {
  try {
    return new Intl.DisplayNames([locale], { type: 'region' }).of(code) ?? code;
  } catch {
    return code;
  }
}

/** Two letters that stand for a bank in a list: "Banco BPI" → "BB", "Wise" → "WI". */
export function initials(name: string): string {
  const [first = '', second = ''] = name.match(/[\p{L}\p{N}]+/gu) ?? [];
  const letters = (second ? first.slice(0, 1) + second.slice(0, 1) : first.slice(0, 2)) || '?';
  return letters.toLocaleUpperCase();
}

/** Bank names match a search without minding case nor accents. */
export function matches(name: string, search: string): boolean {
  const fold = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLocaleLowerCase();
  return fold(name).includes(fold(search.trim()));
}

/** The chip a connection's status wears. */
export function chip(status: ConnectionStatus): 'ok' | 'warn' | 'bad' {
  if (status === 'active') return 'ok';
  if (status === 'expiring') return 'warn';
  return 'bad';
}

/** What the bank's return carries in the address of the accounts screen. */
export type BankReturn = { connected: string } | { failed: string; reason: string | null } | null;

const FAILURES = [
  'expired',
  'cancelled',
  'other_user',
  'refused',
  'unavailable',
  'no_accounts',
  'open_banking_off',
  'server',
];

/** Reads `?connected=<id>` or `?bank_error=<code>&reason=<code>`. */
export function bankReturn(search: string): BankReturn {
  const query = new URLSearchParams(search);
  const connected = query.get('connected');
  if (connected) return { connected };
  const failed = query.get('bank_error');
  if (failed === null) return null;
  return {
    failed: FAILURES.includes(failed) ? failed : 'server',
    reason: query.get('reason'),
  };
}

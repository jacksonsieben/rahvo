/**
 * Connecting a bank (spec 02): what the screens need besides the API.
 */
import type { Connection, ConnectionStatus, SyncRun } from './api/client';
import { t, type MessageKey } from './i18n/index.svelte';
import { locale } from './i18n/index.svelte';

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

/** "5 minutes ago", "2 hours ago", "3 days ago": how long before `now` `at` was. */
export function ago(at: string, now: Date): string {
  const seconds = Math.max(0, (now.getTime() - new Date(at).getTime()) / 1000);
  const words = new Intl.RelativeTimeFormat(locale(), { numeric: 'auto' });
  if (seconds < 60) return words.format(0, 'second');
  if (seconds < 3600) return words.format(-Math.floor(seconds / 60), 'minute');
  if (seconds < 86_400) return words.format(-Math.floor(seconds / 3600), 'hour');
  return words.format(-Math.floor(seconds / 86_400), 'day');
}

/** Why syncs fail, as the API names them (`Connection.last_error`, `SyncRun.error`). */
const SYNC_ERRORS = [
  'network',
  'bank_unavailable',
  'rate_limited',
  'session_ended',
  'bank_refused',
  'paused',
];

/** A sync failure in words; one the app doesn't know reads as the bank refusing. */
export function syncError(code: string): string {
  return t(`sync.error_${SYNC_ERRORS.includes(code) ? code : 'bank_refused'}` as MessageKey);
}

/** "synced 5 minutes ago", "not synced yet", or why it fails. */
export function syncState(connection: Connection, now: Date): string {
  if (connection.last_error) return syncError(connection.last_error);
  if (!connection.synced_at) return t('sync.not_yet');
  return t('sync.synced', { ago: ago(connection.synced_at, now) });
}

/** Whether "Sync now" may be pressed at `now`; an ended connection never. */
export function canSync(connection: Connection, now: Date): boolean {
  if (connection.status === 'expired' || connection.status === 'revoked') return false;
  return !connection.sync_again_at || new Date(connection.sync_again_at) <= now;
}

/** One sync of one account, in a line: "3 new · 12 known · 1 pending". */
export function runText(run: SyncRun): string {
  if (run.error) return syncError(run.error);
  const parts = [
    t('sync.run_new', { count: run.inserted }),
    t('sync.run_known', { count: run.known }),
  ];
  if (run.pending > 0) parts.push(t('sync.run_pending', { count: run.pending }));
  if (run.unread > 0) parts.push(t('sync.run_unread', { count: run.unread }));
  return parts.join(' · ');
}

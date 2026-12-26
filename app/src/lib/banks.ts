/**
 * Connecting a bank (spec 02): what the screens need besides the API.
 */
import type { Account, Connection, ConnectionStatus, SyncRun } from './api/client';
import { daysBetween, isoDay, shortDay } from './dates';
import { locale, t, tn, type MessageKey } from './i18n/index.svelte';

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
export type BankReturn =
  | { connected: string }
  /** `added`: the accounts Rahvo hadn't seen before. */
  | { renewed: string; added: string[] }
  /** `renewing`: the connection that was being renewed, which stays as it was. */
  | { failed: string; reason: string | null; renewing: string | null }
  | null;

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

/**
 * Reads `?connected=<id>`, `?renewed=<id>&new=<ids>` or
 * `?bank_error=<code>&reason=<code>&renewing=<id>`.
 */
export function bankReturn(search: string): BankReturn {
  const query = new URLSearchParams(search);
  const connected = query.get('connected');
  if (connected) return { connected };
  const renewed = query.get('renewed');
  if (renewed) {
    return { renewed, added: (query.get('new') ?? '').split(',').filter(Boolean) };
  }
  const failed = query.get('bank_error');
  if (failed === null) return null;
  return {
    failed: FAILURES.includes(failed) ? failed : 'server',
    reason: query.get('reason'),
    renewing: query.get('renewing'),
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
  'wrong_period',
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

/** Whether the access is over: nothing syncs until it is renewed. */
export function isOver({ status }: Connection): boolean {
  return status === 'expired' || status === 'revoked';
}

/** The day nothing syncs since, where the person is; null while the access lasts. */
export function stoppedOn({ stopped_at }: Connection): string | null {
  return stopped_at && isoDay(new Date(stopped_at));
}

/** Why an account doesn't sync: its access ended, or left it out. */
export function stoppedText(account: Account, connections: Connection[]): string {
  if (!account.shared) return t('consent.not_shared');
  const connection = connections.find((c) => c.id === account.connection_id);
  const day = connection && stoppedOn(connection);
  return day ? t('consent.not_syncing', { day: shortDay(day) }) : '';
}

/** The last day of a bank's access, which always has one, where the person is. */
export function endsOn({ consent_expires_at, created_at }: Connection): string {
  return isoDay(new Date(consent_expires_at ?? created_at));
}

/** Days until the access ends, by the person's calendar: 0 is today. */
export function daysLeft(connection: Connection, now: Date): number {
  return daysBetween(isoDay(now), endsOn(connection));
}

/** "BPI access ends in 9 days." or "BPI is not syncing since 2 Dec." */
export function warningText(connection: Connection, now: Date): string {
  const bank = connection.institution;
  const stopped = stoppedOn(connection);
  if (stopped) return t('consent.stopped', { bank, day: shortDay(stopped) });
  const days = daysLeft(connection, now);
  return days <= 0 ? t('consent.ends_today', { bank }) : tn('consent.ends', days, { bank });
}

/**
 * Opens the bank's page in a new tab, opened at once so that the browser
 * doesn't take it for a pop-up; without a tab, this one goes to the bank.
 * `start` asks the API for the page's address.
 */
export async function openBank(start: () => Promise<{ url: string }>): Promise<void> {
  const tab = window.open?.('about:blank', '_blank') ?? null;
  if (tab) tab.opener = null;
  try {
    const { url } = await start();
    if (tab) tab.location.href = url;
    else location.assign(url);
  } catch (error) {
    tab?.close();
    throw error;
  }
}

/** Whether "Sync now" may be pressed at `now`; an ended connection never. */
export function canSync(connection: Connection, now: Date): boolean {
  if (isOver(connection)) return false;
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

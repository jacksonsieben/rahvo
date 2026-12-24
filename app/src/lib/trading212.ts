/**
 * Investments with Trading 212 (spec 08): what the screens need besides the API.
 */
import type { Connection, FirstSyncStep, SyncRun } from './api/client';
import { capital, daysBetween, isoDay, monthName, shortDay } from './dates';
import { hasMessage, locale, t, tn, type MessageKey } from './i18n/index.svelte';

/** The permissions a key needs, as the API names them after `scope_`. */
export const SCOPES = [
  'account',
  'portfolio',
  'history_orders',
  'history_dividends',
  'history_transactions',
  'metadata',
] as const;

export type Scope = (typeof SCOPES)[number];

/** The permission an error code says the key lacks, if that is what it says. */
export function missingScope(code: string | null | undefined): Scope | null {
  const name = /^(?:trading212_)?scope_(.+)$/.exec(code ?? '')?.[1];
  return SCOPES.find((scope) => scope === name) ?? null;
}

export const scopeName = (scope: Scope): string => t(`t212.scope_${scope}`);

/** Why Rahvo can't read the account, from `last_error` or a run's `error`. */
export function failureText(code: string): string {
  const scope = missingScope(code);
  if (scope) return t('t212.missing', { permission: scopeName(scope) });
  const key = `t212.failed_${code}`;
  return hasMessage(key) ? t(key) : t('t212.failed_unexpected_answer');
}

const time = (at: Date) =>
  new Intl.DateTimeFormat(locale(), { hour: '2-digit', minute: '2-digit' }).format(at);

/** "14:00" today, "16 Dec, 14:00" on another day. */
export function moment(at: string, now: Date): string {
  const when = new Date(at);
  const day = isoDay(when);
  return day === isoDay(now) ? time(when) : `${shortDay(day)}, ${time(when)}`;
}

/** "1 Jan 2027": a key may last for years. */
export const fullDay = (day: string): string => `${shortDay(day)} ${day.slice(0, 4)}`;

/** Nothing is read any more until there is a new key. */
export const keyEnded = ({ status }: Connection): boolean =>
  status === 'expired' || status === 'revoked';

/** The last day the key works, as it was given. */
export const lastDay = ({ consent_expires_at }: Connection): string | null =>
  consent_expires_at?.slice(0, 10) ?? null;

/** What to warn about a connection, with what to do; nothing while it is fine. */
export function warning(
  connection: Connection,
  today: string,
): { tone: 'warn' | 'bad'; title: string; text: string; action: MessageKey } | null {
  const day = lastDay(connection);
  if (connection.status === 'expiring' && day) {
    const left = Math.max(0, daysBetween(today, day));
    return {
      tone: 'warn',
      title: left === 0 ? t('t212.ends_today') : tn('t212.ends', left, { day: fullDay(day) }),
      text: t('t212.ends_text'),
      action: 't212.replace',
    };
  }
  if (connection.status === 'expired') {
    return {
      tone: 'bad',
      title: day ? t('t212.ended', { day: fullDay(day) }) : t('t212.ended_undated'),
      text: t('t212.ended_text'),
      action: 't212.new_key',
    };
  }
  if (connection.status === 'revoked') {
    const lost = connection.last_error === 'key_lost';
    return {
      tone: 'bad',
      title: t(lost ? 't212.lost' : 't212.refused'),
      text: t(lost ? 't212.ended_text' : 't212.refused_text'),
      action: 't212.new_key',
    };
  }
  if (connection.status === 'error' && missingScope(connection.last_error)) {
    return {
      tone: 'bad',
      title: failureText(connection.last_error ?? ''),
      text: t('t212.missing_text'),
      action: 't212.replace',
    };
  }
  return null;
}

/** How far one step of the first sync is. */
export function stepText(step: FirstSyncStep): string {
  switch (step.state) {
    case 'waiting':
      return t('t212.step_waiting');
    case 'failed':
      return t('t212.step_failed');
    case 'done':
      return t('t212.step_done');
    case 'running': {
      if (step.pages === 0) return t('t212.step_running');
      const page = t('t212.step_page', { page: step.pages });
      if (!step.back_to) return page;
      const month = `${capital(monthName(step.back_to))} ${step.back_to.slice(0, 4)}`;
      return `${page} · ${t('t212.step_back_to', { month })}`;
    }
  }
}

/** One sync, in a line: "3 new · 12 known", or why it failed. */
export function runText(run: SyncRun): string {
  if (run.error) return failureText(run.error);
  if (run.job === 'value') return t('t212.run_value');
  const parts = [
    t('sync.run_new', { count: run.inserted }),
    t('sync.run_known', { count: run.known }),
  ];
  if (run.unread > 0) parts.push(t('sync.run_unread', { count: run.unread }));
  return parts.join(' · ');
}

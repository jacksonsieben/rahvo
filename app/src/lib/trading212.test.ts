import { beforeEach, describe, expect, it } from 'vitest';
import type { Connection, FirstSyncStep, SyncRun } from './api/client';
import { setLocale } from './i18n/index.svelte';
import { failureText, missingScope, moment, runText, stepText, warning } from './trading212';

const CONNECTION: Connection = {
  id: 't1',
  provider: 'trading212',
  institution: 'Trading 212',
  country: null,
  status: 'active',
  consent_expires_at: null,
  created_at: '2026-12-01T10:00:00Z',
  synced_at: null,
  last_error: null,
  sync_again_at: null,
  warning: false,
  stopped_at: null,
  removed: false,
  trading212: null,
  edenred: null,
};

beforeEach(() => setLocale('en'));

describe('a Trading 212 key', () => {
  it('lacks the permission its error names', () => {
    expect(missingScope('trading212_scope_history_orders')).toBe('history_orders');
    expect(missingScope('scope_metadata')).toBe('metadata');
    expect(missingScope('scope_something')).toBeNull();
    expect(missingScope('key_refused')).toBeNull();
    expect(missingScope(null)).toBeNull();
  });

  it('is warned about from 14 days before it ends', () => {
    const ending = (day: string): Connection => ({
      ...CONNECTION,
      status: 'expiring',
      consent_expires_at: `${day}T23:59:59Z`,
    });
    const title = (day: string) => warning(ending(day), '2026-12-18')?.title;
    expect(title('2027-01-01')).toBe('Your Trading 212 key ends on 1 Jan 2027, in 14 days.');
    expect(title('2026-12-19')).toBe('Your Trading 212 key ends on 19 Dec 2026, in 1 day.');
    expect(title('2026-12-18')).toBe('Your Trading 212 key ends today.');
    expect(warning(CONNECTION, '2026-12-18')).toBeNull();
  });

  it('needs another once it ended, was refused or lacks a permission', () => {
    const says = (change: Partial<Connection>) =>
      warning({ ...CONNECTION, ...change }, '2026-12-18')?.title;
    expect(says({ status: 'expired', consent_expires_at: '2026-12-17T23:59:59Z' })).toBe(
      'Your Trading 212 key ended on 17 Dec 2026.',
    );
    expect(says({ status: 'revoked', last_error: 'key_refused' })).toBe(
      'Trading 212 refused the key.',
    );
    expect(says({ status: 'revoked', last_error: 'key_lost' })).toMatch(/can’t open this key/);
    expect(says({ status: 'error', last_error: 'scope_portfolio' })).toMatch(/: Portfolio\./);
    // It comes back on its own.
    expect(says({ status: 'error', last_error: 'network' })).toBeUndefined();
  });
});

describe('a sync', () => {
  const step = (change: Partial<FirstSyncStep>): FirstSyncStep => ({
    part: 'orders',
    state: 'running',
    pages: 0,
    back_to: null,
    ...change,
  });

  it('says how far the first one is', () => {
    expect(stepText(step({}))).toBe('Reading…');
    expect(stepText(step({ pages: 2 }))).toBe('Page 2');
    expect(stepText(step({ pages: 3, back_to: '2026-04-30' }))).toBe('Page 3 · back to April 2026');
    expect(stepText(step({ state: 'waiting' }))).toBe('Next');
    expect(stepText(step({ state: 'failed' }))).toMatch(/Not read/);
  });

  it('is one line in the list', () => {
    const run: SyncRun = {
      id: 'r',
      account_id: 'a',
      job: 'history',
      trigger: 'scheduled',
      date_from: null,
      date_to: null,
      started_at: '2026-12-18T09:00:00Z',
      finished_at: '2026-12-18T09:00:02Z',
      received: 6,
      inserted: 1,
      known: 4,
      pending: 0,
      unread: 1,
      balance_off_minor: null,
      error: null,
    };
    expect(runText(run)).toBe('1 new · 4 known · 1 unreadable');
    expect(runText({ ...run, job: 'value' })).toBe('Value read');
    expect(runText({ ...run, error: 'network' })).toBe(failureText('network'));
    expect(failureText('something_new')).toBe(failureText('unexpected_answer'));
  });

  it('was at a time today, or on a day', () => {
    const at = new Date(2026, 11, 18, 14, 0).toISOString();
    expect(moment(at, new Date(2026, 11, 18, 20))).toMatch(/^(14:00|02:00 PM)$/);
    expect(moment(at, new Date(2026, 11, 19, 8))).toMatch(/^18 Dec, /);
  });
});

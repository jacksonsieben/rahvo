import { beforeEach, describe, expect, it } from 'vitest';
import type { Connection, SyncRun, Transaction } from './api/client';
import {
  catchingUp,
  isNight,
  isReading,
  isTopUp,
  movementsOf,
  noticeOf,
  sinceTopUp,
  stateOf,
} from './edenred';
import { setLocale } from './i18n/index.svelte';

const NOON = new Date('2026-12-18T12:00:00Z');

type Details = NonNullable<Connection['edenred']>;

const connection = (
  change: Partial<Connection> = {},
  details: Partial<Details> = {},
): Connection => ({
  id: 'e1',
  provider: 'edenred',
  institution: 'Edenred',
  country: null,
  status: 'active',
  consent_expires_at: null,
  created_at: '2026-11-27T10:00:00Z',
  synced_at: '2026-12-18T10:30:00Z',
  last_error: null,
  sync_again_at: null,
  warning: false,
  stopped_at: null,
  removed: false,
  trading212: null,
  edenred: {
    email: 'alex@example.com',
    next_sync_at: '2026-12-18T18:00:00Z',
    maintenance_since: null,
    failing_since: null,
    ...details,
  },
  ...change,
});

const tx = (id: string, at: string, amount_minor: number, mcc: string | null) =>
  ({
    id,
    account_id: 'm1',
    deleted: false,
    booked_on: at.slice(0, 10),
    amount_minor,
    meal_card: { at, balance_minor: 0, mcc },
  }) as Transaction;

beforeEach(() => setLocale('en'));

describe('the night at Edenred', () => {
  it('is from 01:00 to 07:00 in Lisbon, in winter and in summer', () => {
    expect(isNight(new Date('2026-12-18T00:59:00Z'))).toBe(false);
    expect(isNight(new Date('2026-12-18T01:00:00Z'))).toBe(true);
    expect(isNight(new Date('2026-12-18T06:59:00Z'))).toBe(true);
    expect(isNight(new Date('2026-12-18T07:00:00Z'))).toBe(false);
    // An hour earlier in UTC.
    expect(isNight(new Date('2026-07-18T00:00:00Z'))).toBe(true);
    expect(isNight(new Date('2026-07-18T06:00:00Z'))).toBe(false);
  });
});

describe('how a connection does', () => {
  const NIGHT = new Date('2026-12-18T03:00:00Z');

  it.each<[string, Connection, Date]>([
    ['synced', connection(), NOON],
    ['nightly', connection(), NIGHT],
    ['retrying', connection({ last_error: 'network' }), NOON],
    ['maintenance', connection({}, { maintenance_since: '2026-12-17T22:00:00Z' }), NIGHT],
    ['failing', connection({ status: 'error', last_error: 'network' }), NIGHT],
    ['reauth', connection({ status: 'reauth_required' }), NIGHT],
    ['first', connection({ synced_at: null, created_at: '2026-12-18T11:59:00Z' }), NOON],
    ['waiting', connection({ synced_at: null }), NOON],
  ])('is %s', (state, one, now) => {
    expect(stateOf(one, now)).toBe(state);
  });

  it('says nothing while it is fine, or fails for less than a day', () => {
    expect(noticeOf(connection(), NOON)).toBeNull();
    expect(noticeOf(connection({ last_error: 'network' }), NOON)).toBeNull();
  });

  it('warns that movements may drop out only after 30 days', () => {
    const failing = (synced_at: string) =>
      noticeOf(connection({ status: 'error', last_error: 'network', synced_at }), NOON)?.text;
    expect(failing('2026-11-20T12:00:00Z')).not.toContain('drop out');
    expect(failing('2026-11-17T12:00:00Z')).toContain('drop out');
  });

  it('tells a new sign-in from one that did not help, and from a lost key', () => {
    const run = (trigger: string) => ({ trigger, error: 'reauth_required' }) as SyncRun;
    const stopped = connection({ status: 'reauth_required', last_error: 'reauth_required' });
    const title = (one: Connection, runs: SyncRun[] = []) => noticeOf(one, NOON, runs)?.title;
    expect(title(stopped, [run('scheduled')])).toBe('Edenred asks you to sign in again.');
    expect(title(stopped, [run('renewal')])).toMatch(/right after you signed in/);
    expect(title({ ...stopped, last_error: 'key_lost' })).toMatch(/can’t open the PIN/);
  });
});

describe('waiting for a sync at the server', () => {
  it('ends with the sync, with an error, or after two minutes', () => {
    const before = connection();
    const after = catchingUp(before, NOON);
    expect(isReading([before], null, NOON)).toBe(false);
    expect(isReading([before], after, NOON)).toBe(true);
    expect(isReading([connection({ synced_at: '2026-12-18T12:00:09Z' })], after, NOON)).toBe(false);
    expect(isReading([connection({ last_error: 'network' })], after, NOON)).toBe(false);
    expect(isReading([before], after, new Date('2026-12-18T12:02:00Z'))).toBe(false);
  });
});

describe('the movements of a card', () => {
  const refund = tx('refund', '2026-12-04T10:00:00Z', 200, '5411');
  const lunch = tx('lunch', '2026-12-03T12:48:00Z', -650, '5812');
  const topUp = tx('top-up', '2026-12-03T08:00:00Z', 17_600, null);
  const older = tx('older', '2026-12-01T12:00:00Z', -500, '5812');

  it('are in the order they happened, of that card only', () => {
    const other = { ...older, id: 'other', account_id: 'm2' };
    const gone = { ...older, id: 'gone', deleted: true };
    const ids = movementsOf('m1', [older, topUp, other, gone, lunch]).map(({ id }) => id);
    expect(ids).toEqual(['lunch', 'top-up', 'older']);
  });

  it('count from the last top-up, which a refund is not', () => {
    expect(isTopUp(topUp)).toBe(true);
    expect(isTopUp(refund)).toBe(false);
    const since = sinceTopUp([refund, lunch, topUp, older]);
    expect(since.topUp).toBe(topUp);
    expect(since.shown).toEqual([refund, lunch, topUp]);
    expect(since.spent).toBe(450);
    expect(sinceTopUp([older])).toEqual({ topUp: null, shown: [older], spent: 0 });
  });
});

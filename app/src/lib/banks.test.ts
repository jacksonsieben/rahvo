import { beforeEach, describe, expect, it } from 'vitest';
import type { Connection, SyncRun } from './api/client';
import {
  ago,
  bankReturn,
  canSync,
  chip,
  countryName,
  initials,
  matches,
  runText,
  syncState,
} from './banks';
import { setLocale } from './i18n/index.svelte';

describe('banks', () => {
  it('stand for two letters', () => {
    expect(initials('Banco BPI')).toBe('BB');
    expect(initials('Wise')).toBe('WI');
    expect(initials('ActivoBank')).toBe('AC');
    expect(initials('N26')).toBe('N2');
    expect(initials('')).toBe('?');
  });

  it('match a search without case nor accents', () => {
    expect(matches('Crédito Agrícola', 'agricola')).toBe(true);
    expect(matches('Banco BPI', ' bpi ')).toBe(true);
    expect(matches('Banco BPI', 'wise')).toBe(false);
  });

  it('name their country in the language on screen', () => {
    expect(countryName('PT', 'en')).toBe('Portugal');
    expect(countryName('DE', 'pt-BR')).toBe('Alemanha');
  });

  it('wear a chip for their status', () => {
    expect(chip('active')).toBe('ok');
    expect(chip('expiring')).toBe('warn');
    expect(chip('expired')).toBe('bad');
    expect(chip('revoked')).toBe('bad');
    expect(chip('error')).toBe('bad');
  });
});

describe('the return from the bank', () => {
  it('names the connection made', () => {
    expect(bankReturn('?connected=abc')).toEqual({ connected: 'abc' });
  });

  it('names the connection renewed, and the accounts it brought', () => {
    expect(bankReturn('?renewed=abc')).toEqual({ renewed: 'abc', added: [] });
    expect(bankReturn('?renewed=abc&new=x,y')).toEqual({ renewed: 'abc', added: ['x', 'y'] });
  });

  it('says why it failed, as one of the known codes', () => {
    expect(bankReturn('?bank_error=cancelled')).toEqual({
      failed: 'cancelled',
      reason: null,
      renewing: null,
    });
    expect(bankReturn('?bank_error=refused&reason=WRONG_AUTH_CODE')).toEqual({
      failed: 'refused',
      reason: 'WRONG_AUTH_CODE',
      renewing: null,
    });
    expect(bankReturn('?bank_error=<script>')).toEqual({
      failed: 'server',
      reason: null,
      renewing: null,
    });
    expect(bankReturn('?bank_error=cancelled&renewing=abc')).toMatchObject({ renewing: 'abc' });
  });

  it('is nothing on an ordinary visit', () => {
    expect(bankReturn('')).toBeNull();
    expect(bankReturn('?d=a')).toBeNull();
  });
});

describe('syncs', () => {
  beforeEach(() => setLocale('en'));

  const NOW = new Date('2026-12-14T12:00:00Z');
  const CONNECTION: Connection = {
    id: 'c1',
    provider: 'bank',
    institution: 'Banco Exemplo',
    country: 'PT',
    status: 'active',
    consent_expires_at: '2027-06-12T10:00:00Z',
    created_at: '2026-12-14T10:00:00Z',
    synced_at: null,
    last_error: null,
    sync_again_at: null,
    warning: false,
    stopped_at: null,
    removed: false,
    trading212: null,
    edenred: null,
  };

  it('say how long ago', () => {
    expect(ago('2026-12-14T11:59:30Z', NOW)).toBe('now');
    expect(ago('2026-12-14T11:55:00Z', NOW)).toBe('5 minutes ago');
    expect(ago('2026-12-14T09:00:00Z', NOW)).toBe('3 hours ago');
    expect(ago('2026-12-13T09:00:00Z', NOW)).toBe('yesterday');
  });

  it('say when the bank was read, or why it was not', () => {
    expect(syncState(CONNECTION, NOW)).toBe('not synced yet');
    const synced = { ...CONNECTION, synced_at: '2026-12-14T11:55:00Z' };
    expect(syncState(synced, NOW)).toBe('synced 5 minutes ago');
    expect(syncState({ ...synced, last_error: 'network' }, NOW)).toMatch(/didn’t answer/);
    expect(syncState({ ...synced, last_error: 'new_code' }, NOW)).toMatch(/refused/);
    // The days asked for are Rahvo's doing, not the bank's.
    expect(syncState({ ...synced, last_error: 'wrong_period' }, NOW)).toMatch(/^Rahvo asked/);
  });

  it('run at most every 15 minutes, and never once the access ended', () => {
    expect(canSync(CONNECTION, NOW)).toBe(true);
    expect(canSync({ ...CONNECTION, sync_again_at: '2026-12-14T12:10:00Z' }, NOW)).toBe(false);
    expect(canSync({ ...CONNECTION, sync_again_at: '2026-12-14T11:59:00Z' }, NOW)).toBe(true);
    expect(canSync({ ...CONNECTION, status: 'revoked' }, NOW)).toBe(false);
  });

  it('read as what they brought', () => {
    const run: SyncRun = {
      id: 'r1',
      account_id: 'a1',
      job: 'history',
      trigger: 'scheduled',
      date_from: null,
      date_to: null,
      started_at: '2026-12-14T11:58:58Z',
      finished_at: '2026-12-14T11:59:00Z',
      received: 4,
      inserted: 3,
      known: 1,
      pending: 0,
      unread: 2,
      balance_off_minor: null,
      error: null,
    };
    expect(runText(run)).toBe('3 new · 1 known · 2 unreadable');
    expect(runText({ ...run, error: 'paused' })).toMatch(/^Waiting/);
  });
});

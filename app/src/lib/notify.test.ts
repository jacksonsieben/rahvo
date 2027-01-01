import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Connection } from './api/client';
import { setLocale } from './i18n/index.svelte';
import { due, notifyEnding } from './notify';

const CONNECTION: Connection = {
  id: 'c1',
  provider: 'bank',
  institution: 'Banco Exemplo',
  country: 'PT',
  status: 'expiring',
  consent_expires_at: '2026-12-20T12:00:00Z',
  created_at: '2026-06-20T12:00:00Z',
  synced_at: null,
  last_error: null,
  sync_again_at: null,
  warning: true,
  stopped_at: null,
  removed: false,
  trading212: null,
  edenred: null,
};
const on = (day: string) => new Date(`${day}T12:00:00Z`);

describe('notifications of an access about to end', () => {
  beforeEach(() => {
    localStorage.clear();
    setLocale('en');
  });

  it('are due 14, 3 and 1 days before, and on the day', () => {
    const stage = (day: string) => due(CONNECTION, on(day))?.split('/').pop();
    expect(stage('2026-12-05')).toBeUndefined();
    expect(stage('2026-12-06')).toBe('14');
    expect(stage('2026-12-16')).toBe('14');
    expect(stage('2026-12-17')).toBe('3');
    expect(stage('2026-12-19')).toBe('1');
    expect(stage('2026-12-20')).toBe('0');
    expect(stage('2026-12-28')).toBe('0');
    expect(due({ ...CONNECTION, status: 'revoked' }, on('2026-12-19'))).toBeNull();
    // A Trading 212 key, with an end or without one.
    for (const consent_expires_at of [null, CONNECTION.consent_expires_at]) {
      const key: Connection = { ...CONNECTION, provider: 'trading212', consent_expires_at };
      expect(due(key, on('2026-12-19'))).toBeNull();
    }
  });

  it('are sent once each, and anew for a renewed access', async () => {
    const send = vi.fn(async () => true);
    await notifyEnding([CONNECTION], on('2026-12-11'), send);
    await notifyEnding([CONNECTION], on('2026-12-12'), send);
    expect(send).toHaveBeenCalledTimes(1);
    expect(send).toHaveBeenCalledWith(
      'Banco Exemplo access ends in 9 days.',
      'Open Rahvo to renew it at your bank.',
    );
    await notifyEnding([CONNECTION], on('2026-12-17'), send);
    expect(send).toHaveBeenCalledTimes(2);

    const renewed = { ...CONNECTION, consent_expires_at: '2027-06-20T12:00:00Z' };
    await notifyEnding([renewed], on('2026-12-18'), send);
    expect(send).toHaveBeenCalledTimes(2);
    await notifyEnding([renewed], on('2027-06-17'), send);
    expect(send).toHaveBeenCalledTimes(3);
  });

  it('are tried again when they were not allowed or failed', async () => {
    const send = vi
      .fn<() => Promise<boolean>>()
      .mockResolvedValueOnce(false)
      .mockRejectedValueOnce(new Error('no notifications'))
      .mockResolvedValue(true);
    for (let n = 0; n < 4; n++) await notifyEnding([CONNECTION], on('2026-12-17'), send);
    expect(send).toHaveBeenCalledTimes(3);
  });

  it('say once that Edenred stopped, and again when it stops another time', async () => {
    const send = vi.fn(async () => true);
    const edenred: Connection = {
      ...CONNECTION,
      id: 'e1',
      provider: 'edenred',
      institution: 'Edenred',
      status: 'reauth_required',
      consent_expires_at: null,
      last_error: 'reauth_required',
    };
    await notifyEnding([edenred], on('2026-12-11'), send);
    await notifyEnding([edenred], on('2026-12-12'), send);
    expect(send).toHaveBeenCalledTimes(1);
    expect(send).toHaveBeenCalledWith(
      'Edenred asks you to sign in again.',
      'Open Rahvo, in Accounts, to see what to do.',
    );
    await notifyEnding([{ ...edenred, status: 'active' }], on('2026-12-13'), send);
    expect(send).toHaveBeenCalledTimes(1);
    await notifyEnding([edenred], on('2026-12-20'), send);
    expect(send).toHaveBeenCalledTimes(2);
  });
});

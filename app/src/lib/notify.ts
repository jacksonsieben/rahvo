/**
 * The Android and desktop apps' notifications of an access about to end (spec
 * 02, "Warning"): 14, 3 and 1 days before, and on the day it ends. The app
 * itself sends them, while it is open or the next time it opens; each once on
 * this device. And of an Edenred login that must sign in again, or that has failed
 * for a day (spec 10), once each time it happens.
 */
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from '@tauri-apps/plugin-notification';
import type { Connection } from './api/client';
import { daysLeft, warningText } from './banks';
import { noticeOf } from './edenred';
import { t } from './i18n/index.svelte';

/** How many days before the end, the closest first. */
const STAGES = [0, 1, 3, 14] as const;
const KEY = 'rahvo-notified';

/** What sends a notification; false when the person doesn't allow them. */
export type Send = (title: string, body: string) => Promise<boolean>;

const native: Send = async (title, body) => {
  const allowed = (await isPermissionGranted()) || (await requestPermission()) === 'granted';
  if (allowed) sendNotification({ title, body });
  return allowed;
};

/** The notification due for a connection at `now`, as a key that is sent once. */
export function due(connection: Connection, now: Date): string | null {
  if (connection.provider === 'edenred') {
    const { id, status } = connection;
    return status === 'reauth_required' || status === 'error' ? `${id}/${status}` : null;
  }
  // A Trading 212 key may have no end, and the accounts screen says when it does.
  if (connection.provider !== 'bank') return null;
  // One the bank ended or the user removed has no day to count to.
  if (connection.status === 'revoked') return null;
  const days = daysLeft(connection, now);
  const stage = STAGES.find((stage) => days <= stage);
  if (stage === undefined) return null;
  return `${connection.id}/${connection.consent_expires_at}/${stage}`;
}

function sent(): string[] {
  try {
    const keys: unknown = JSON.parse(localStorage.getItem(KEY) ?? '[]');
    return Array.isArray(keys) ? keys.filter((key) => typeof key === 'string') : [];
  } catch {
    return [];
  }
}

/** Sends what is due and wasn't sent yet. */
export async function notifyEnding(
  connections: readonly Connection[],
  now: Date,
  send: Send = native,
): Promise<void> {
  const before = sent();
  const due_now = connections.flatMap((connection) => {
    const key = due(connection, now);
    return key ? [{ connection, key }] : [];
  });
  // No connection loaded: what was sent stays remembered.
  if (connections.length === 0) return;
  // Only what is still due is remembered, so the list never grows.
  const keep: string[] = [];
  for (const { connection, key } of due_now) {
    try {
      const done =
        before.includes(key) ||
        (connection.provider === 'edenred'
          ? await send(noticeOf(connection, now)?.title ?? '', t('ed.notify_text'))
          : await send(warningText(connection, now), t('consent.notify_text')));
      if (done) keep.push(key);
    } catch {
      // Tried again the next time.
    }
  }
  try {
    localStorage.setItem(KEY, JSON.stringify(keep));
  } catch {
    // Private mode: it may be sent again.
  }
}

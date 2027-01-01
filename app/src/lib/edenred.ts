/**
 * Edenred meal cards (spec 10): what the screens need besides the API.
 */
import type { Account, AccountGap, Connection, SyncRun, Transaction } from './api/client';
import type { Shape } from './dm';
import { hasMessage, locale, t } from './i18n/index.svelte';
import { moment } from './trading212';

const LISBON = 'Europe/Lisbon';

/** Edenred is in maintenance every night between these hours in Lisbon. */
const NIGHT_FROM = 1;
const NIGHT_TO = 7;

/** After this long without a sync, movements may be more than the 60 Edenred gives. */
const LATE_MS = 30 * 86_400_000;
/** A first sync takes seconds, or about a minute when Edenred must be asked again. */
const FIRST_MS = 5 * 60_000;

/** Whether Edenred is expected to be in its nightly maintenance. */
export function isNight(now: Date): boolean {
  const hour = Number(
    new Intl.DateTimeFormat('en-GB', {
      timeZone: LISBON,
      hour: '2-digit',
      hourCycle: 'h23',
    }).format(now),
  );
  return hour >= NIGHT_FROM && hour < NIGHT_TO;
}

/** "12:48", as on the receipt: a movement is booked on its day in Lisbon. */
export const receiptTime = (at: string): string =>
  new Intl.DateTimeFormat(locale(), {
    timeZone: LISBON,
    hour: '2-digit',
    minute: '2-digit',
  }).format(new Date(at));

/**
 * How a connection does: fine; in its first sync; not read yet; failing for less
 * than a day, which needs no alert; in maintenance, tonight's or a longer one;
 * failing for good; or waiting for the person to sign in.
 */
export type SyncState =
  'synced' | 'first' | 'waiting' | 'retrying' | 'nightly' | 'maintenance' | 'failing' | 'reauth';

export function stateOf(connection: Connection, now: Date): SyncState {
  const { status, synced_at, last_error, edenred, created_at } = connection;
  if (status === 'error') return 'failing';
  if (status !== 'active') return 'reauth';
  if (edenred?.maintenance_since) return 'maintenance';
  if (!synced_at && !last_error && now.getTime() - Date.parse(created_at) < FIRST_MS)
    return 'first';
  if (isNight(now)) return 'nightly';
  if (last_error) return 'retrying';
  return synced_at ? 'synced' : 'waiting';
}

/** Whether what Rahvo has may be old: nothing new comes until something changes. */
export const isStale = (state: SyncState): boolean => state === 'failing' || state === 'reauth';

const at = (moment_: string | null | undefined, now: Date): string =>
  moment_ ? moment(moment_, now) : t('sync.not_yet');

const nextSync = ({ edenred }: Connection, now: Date) => at(edenred?.next_sync_at, now);

/** Since when nothing syncs: the first failure, or the last time it worked. */
const failingSince = ({ edenred, synced_at, created_at }: Connection, now: Date) =>
  at(edenred?.failing_since ?? synced_at ?? created_at, now);

/** The status of a connection, as a chip. Maintenance has no colour: it is no fault. */
export function chipOf(
  connection: Connection,
  now: Date,
): { tone: 'ok' | 'warn' | 'bad' | 'plain'; text: string } {
  switch (stateOf(connection, now)) {
    case 'synced':
      return { tone: 'ok', text: t('ed.row_synced', { time: at(connection.synced_at, now) }) };
    case 'first':
      return { tone: 'warn', text: t('ed.syncing') };
    case 'waiting':
      return { tone: 'plain', text: t('sync.not_yet') };
    case 'retrying':
      return { tone: 'plain', text: t('ed.chip_retrying', { time: nextSync(connection, now) }) };
    case 'nightly':
      return { tone: 'plain', text: t('ed.chip_nightly', { time: nextSync(connection, now) }) };
    case 'maintenance':
      return { tone: 'plain', text: t('ed.chip_maintenance') };
    case 'failing':
      return { tone: 'bad', text: t('ed.chip_failing', { time: failingSince(connection, now) }) };
    case 'reauth':
      return { tone: 'warn', text: t('accounts.reauth_required') };
  }
}

/** The line under a card's name in the accounts. */
export function rowText(account: Account, connection: Connection | undefined, now: Date): string {
  if (!connection) return t('ed.row_disconnected');
  if (!account.shared) return t('ed.row_gone');
  const synced = connection.synced_at
    ? t('ed.row_synced', { time: at(connection.synced_at, now) })
    : t('sync.not_yet');
  switch (stateOf(connection, now)) {
    case 'first':
      return t('ed.row_first');
    case 'failing':
      return t('ed.row_failing', { time: failingSince(connection, now) });
    case 'reauth':
      return t('ed.row_reauth');
    case 'nightly':
    case 'maintenance':
      return `${t('ed.row_maintenance')} · ${synced}`;
    default:
      return synced;
  }
}

export interface Notice {
  tone: '' | 'warn' | 'bad';
  shape: Shape;
  title: string;
  text: string;
  /** What the person can do about it. */
  action: 'reauth' | 'retry' | null;
}

/**
 * What to say on top about a connection; nothing while it is fine, or fails for
 * less than a day. `runs`, its last syncs, tell whether signing in again helped.
 */
export function noticeOf(
  connection: Connection,
  now: Date,
  runs: readonly SyncRun[] = [],
): Notice | null {
  const { last_error, synced_at, edenred } = connection;
  const state = stateOf(connection, now);
  const late = synced_at !== null && now.getTime() - Date.parse(synced_at) > LATE_MS;
  const say = (...parts: (string | false | null | undefined)[]) => parts.filter(Boolean).join(' ');
  switch (state) {
    case 'nightly': {
      const next = edenred?.next_sync_at;
      return {
        tone: '',
        shape: 'ring',
        title: t('ed.nightly'),
        text: say(t('ed.nightly_text'), next && t('ed.nightly_next', { time: at(next, now) })),
        action: null,
      };
    }
    case 'maintenance':
      return {
        tone: '',
        shape: 'ring',
        title: t('ed.maintenance', { time: at(edenred?.maintenance_since, now) }),
        text: say(t('ed.maintenance_text'), late && t('ed.may_drop')),
        action: null,
      };
    case 'failing': {
      const why = `ed.fails_${last_error ?? ''}`;
      return {
        tone: 'bad',
        shape: 'diamond',
        title: t('ed.fails', { time: failingSince(connection, now) }),
        text: say(
          hasMessage(why) ? t(why) : t('ed.fails_network'),
          synced_at && t('ed.last_synced', { time: at(synced_at, now) }),
          late && t('ed.may_drop'),
        ),
        action: 'retry',
      };
    }
    case 'reauth': {
      const [last] = runs;
      const why =
        last_error === 'key_lost'
          ? 'key_lost'
          : last?.error === 'reauth_required' && last.trigger === 'renewal'
            ? 'refuses'
            : 'needs_you';
      return {
        tone: 'warn',
        shape: 'half',
        title: t(`ed.${why}`),
        text: say(t(`ed.${why}_text`), late && t('ed.may_drop')),
        action: 'reauth',
      };
    }
    default:
      return null;
  }
}

/** One sync of a card, in a line: "3 new · 57 known", or why it failed. */
export function runText(run: SyncRun): string {
  if (run.error) {
    const key = `ed.run_${run.error}`;
    return hasMessage(key) ? t(key) : t('ed.run_edenred_changed');
  }
  const parts = [
    t('sync.run_new', { count: run.inserted }),
    t('sync.run_known', { count: run.known }),
  ];
  if (run.unread > 0) parts.push(t('sync.run_unread', { count: run.unread }));
  return parts.join(' · ');
}

/** Why days are missing from a meal card. */
export const gapText = ({ reason }: AccountGap): string => t(`ed.gap_${reason}`);

export const isMealCard = ({ kind }: Account): boolean => kind === 'meal_card';

/** Money the employer put on the card: only a purchase has a shop's code. */
export const isTopUp = (tx: Transaction): boolean => tx.amount_minor > 0 && !tx.meal_card?.mcc;

/** A card's movements, the newest first: by the moment Edenred gives them. */
export function movementsOf(account: string, transactions: readonly Transaction[]): Transaction[] {
  const when = (tx: Transaction) => Date.parse(tx.meal_card?.at ?? `${tx.booked_on}T00:00:00Z`);
  return transactions
    .filter((tx) => tx.account_id === account && !tx.deleted)
    .sort((a, b) => when(b) - when(a));
}

/** The movements since the last top-up, with it, and what was spent since. */
export function sinceTopUp(movements: readonly Transaction[]): {
  topUp: Transaction | null;
  shown: readonly Transaction[];
  spent: number;
} {
  const last = movements.findIndex(isTopUp);
  if (last < 0) return { topUp: null, shown: movements, spent: 0 };
  const since = movements.slice(0, last);
  return {
    topUp: movements[last] ?? null,
    shown: movements.slice(0, last + 1),
    spent: since.reduce((sum, { amount_minor }) => sum - amount_minor, 0),
  };
}

/** A connection that signed in again, until its sync shows. */
export interface CatchingUp {
  id: string;
  synced_at: string | null;
  until: number;
}

export const catchingUp = ({ id, synced_at }: Connection, now: Date): CatchingUp => ({
  id,
  synced_at,
  until: now.getTime() + 2 * 60_000,
});

/** Whether a sync that the server runs on its own may still end soon. */
export function isReading(
  connections: readonly Connection[],
  after: CatchingUp | null,
  now: Date,
): boolean {
  return connections.some(
    (one) =>
      one.provider === 'edenred' &&
      (stateOf(one, now) === 'first' ||
        (one.id === after?.id &&
          one.status === 'active' &&
          !one.last_error &&
          one.synced_at === after.synced_at &&
          now.getTime() < after.until)),
  );
}

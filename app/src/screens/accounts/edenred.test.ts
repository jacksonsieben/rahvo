import { NOTHING_AHEAD } from '../plan/fixture';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../../App.svelte';
import {
  Api,
  type Account,
  type Connection,
  type Me,
  type SyncRun,
  type Transaction,
} from '../../lib/api/client';
import { setLocale } from '../../lib/i18n/index.svelte';
import { setHideAmounts } from '../../lib/prefs.svelte';
import { go } from '../../lib/router.svelte';

/** Noon, far from Edenred's nightly maintenance. */
const NOW = new Date('2026-12-18T12:00:00Z');
const EMAIL = 'alex@example.com';
const PASSWORD = 'an-invented-password';

const ALEX: Me = {
  id: '00000000-0000-4000-8000-000000000001',
  name: 'Alex Doe',
  email: 'alex@example.com',
  initials: 'AD',
  is_admin: false,
  signed_in_with: null,
  email_confirmation: null,
};

type Details = NonNullable<Connection['edenred']>;

function connection(change: Partial<Connection> = {}, details: Partial<Details> = {}): Connection {
  return {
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
      email: EMAIL,
      next_sync_at: '2026-12-18T18:00:00Z',
      maintenance_since: null,
      failing_since: null,
      ...details,
    },
    ...change,
  };
}

const reauth = (change: Partial<Connection> = {}) =>
  connection(
    { status: 'reauth_required', last_error: 'reauth_required', ...change },
    { next_sync_at: null },
  );

function account(change: Partial<Account> = {}): Account {
  return {
    id: 'm1',
    name: 'Refeição •••• 4821',
    kind: 'meal_card',
    currency: 'EUR',
    by_hand: false,
    connection_id: 'e1',
    tracked: true,
    iban: null,
    balance_minor: 18_105,
    transactions: 4,
    last_booked_on: '2026-12-03',
    pending: 0,
    history_start: '2026-11-30',
    balance_off_minor: null,
    shared: true,
    gaps: [],
    investment: null,
    card: null,
    ...change,
  };
}

function movement(
  id: string,
  at: string,
  amount_minor: number,
  balance_minor: number,
  name: string | null,
): Transaction {
  return {
    id,
    account_id: 'm1',
    manual: false,
    deleted: false,
    main_income: false,
    booked_on: at.slice(0, 10),
    amount_minor,
    currency: 'EUR',
    description: name ? `Compra: ${name}` : 'Carregamento',
    counterparty_name: name,
    flow: name ? 'expense' : 'income',
    plan_item_id: null,
    outside_plan: false,
    category_item_id: null,
    category: null,
    idle_category: null,
    category_rule_id: null,
    suggestion: null,
    transfer: null,
    meal_card: { at, balance_minor, mcc: name ? '5812' : null },
  };
}

/** As the server lists them: two of a day in any order. */
const MOVEMENTS: Transaction[] = [
  movement('c', '2026-12-03T12:48:31.207Z', -650, 18_105, 'CANTINA DO BAIRRO'),
  movement('a', '2026-12-01T08:00:00Z', 17_600, 19_735, null),
  movement('b', '2026-12-01T12:30:00Z', -980, 18_755, 'TASCA DO LARGO'),
  movement('z', '2026-11-30T12:30:00Z', -500, 2_135, 'PADARIA AURORA'),
];

function run(change: Partial<SyncRun> = {}): SyncRun {
  return {
    id: 'r1',
    account_id: 'm1',
    job: 'history',
    trigger: 'scheduled',
    date_from: null,
    date_to: null,
    started_at: '2026-12-18T10:30:00Z',
    finished_at: '2026-12-18T10:30:00Z',
    received: 4,
    inserted: 1,
    known: 3,
    pending: 0,
    unread: 0,
    balance_off_minor: 0,
    error: null,
    ...change,
  };
}

interface State {
  edenred: boolean;
  connections: Connection[];
  accounts: Account[];
  transactions: Transaction[];
  runs: SyncRun[];
  /** What each call answers instead, by "METHOD /path": a status and a code. */
  refuse: Record<string, [status: number, code: string]>;
}

const SETUP = { setup_id: 's1', sent_to: 'a•••@e•••.com', expires_at: '2026-12-18T12:10:00Z' };
const START = 'POST /api/edenred/setup';
const CODE = 'POST /api/edenred/setup/s1/code';
const PIN = 'POST /api/edenred/setup/s1/pin';
const RESEND = 'POST /api/edenred/setup/s1/resend';
const CANCEL = 'DELETE /api/edenred/setup/s1';

/** The app over a server in memory with a pretend Edenred. */
function open(change: Partial<State> = {}, path: '/accounts' | '/meal-card' = '/accounts') {
  const state: State = {
    edenred: true,
    connections: [],
    accounts: [],
    transactions: [],
    runs: [],
    refuse: {},
    ...change,
  };
  const calls: { call: string; body?: unknown }[] = [];
  const fetchFn = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const { pathname, search } = new URL(String(input), 'https://rahvo.example.com');
    const call = `${init?.method ?? 'GET'} ${pathname}`;
    const body: unknown = init?.body ? JSON.parse(String(init.body)) : undefined;
    calls.push(body === undefined ? { call } : { call, body });
    const refused = state.refuse[call];
    if (refused) {
      const [status, code] = refused;
      return Response.json({ error: { code, message: code } }, { status });
    }
    switch (call) {
      case 'GET /api/me':
        return Response.json(ALEX);
      case 'GET /api/month':
        return Response.json({ today: '2026-12-18', currency: 'EUR', month: null });
      case 'GET /api/open-banking':
        return Response.json({
          configured: false,
          country: 'PT',
          trading212: false,
          edenred: state.edenred,
        });
      case 'GET /api/connections':
        return Response.json(state.connections);
      case 'GET /api/accounts':
        return Response.json(state.accounts);
      case 'GET /api/transactions':
        // The deleted ones, and those without a category, are asked for apart.
        return Response.json(search ? [] : state.transactions);
      case 'GET /api/connections/e1/runs':
      case 'POST /api/connections/e1/sync':
        return Response.json(state.runs);
      case START:
      case RESEND:
      case CODE:
        return Response.json(SETUP);
      case PIN: {
        const existing = state.connections.length > 0;
        state.connections = [
          existing
            ? connection({ synced_at: state.connections[0]?.synced_at ?? null })
            : connection({ synced_at: null, created_at: NOW.toISOString() }),
        ];
        if (!existing) state.accounts = [account({ balance_minor: null, transactions: 0 })];
        return Response.json(
          {
            connection_id: 'e1',
            accounts: [{ id: 'm1', name: 'Refeição •••• 4821', existing }],
            unsupported: [{ product: 'Edenred Educação', number_end: '7310' }],
          },
          { status: 201 },
        );
      }
      case 'DELETE /api/edenred/connections/e1':
        state.connections = [];
        return new Response(null, { status: 204 });
      case CANCEL:
        return new Response(null, { status: 204 });
      case 'PATCH /api/accounts/m1':
        state.accounts = state.accounts.map((one) => ({ ...one, ...(body as object) }));
        return Response.json(state.accounts[0]);
      case 'POST /api/trading212/values':
        return Response.json({ refreshed: 0 });
      case 'GET /api/plan-items/outlook':
        return Response.json(NOTHING_AHEAD);
      case 'GET /api/instalments':
        return Response.json({ plans: [], declined: [] });
      default:
        return Response.json([]);
    }
  });
  history.replaceState(null, '', path === '/meal-card' ? '/meal-card?id=m1' : path);
  go(path, { replace: true, query: path === '/meal-card' ? '?id=m1' : '' });
  render(App, { api: new Api('', fetchFn), today: new Date(2026, 11, 18) });
  return { state, calls };
}

/** The same, once the screen is there. */
async function show(...args: Parameters<typeof open>) {
  const shown = open(...args);
  await screen.findByRole('heading', {
    name: args[1] === '/meal-card' ? /^(Movements|Movimentos)/ : /Kept by hand|Mantidas à mão/,
  });
  return shown;
}

const type = (label: RegExp, value: string) =>
  fireEvent.input(screen.getByLabelText(label), { target: { value } });
const press = async (name: string | RegExp) =>
  fireEvent.click(await screen.findByRole('button', { name }));
const said = (calls: { call: string }[], call: string) => calls.filter((one) => one.call === call);

async function openForm() {
  await fireEvent.click(screen.getAllByRole('button', { name: 'Add an account' })[0] as Element);
  const option = screen.getByRole('button', { name: /Edenred meal card/ });
  await waitFor(() => expect(option).toBeEnabled());
  await fireEvent.click(option);
  return screen.getByRole('dialog', { name: 'Connect your meal card' });
}

async function login() {
  await type(/^Edenred e-mail/, EMAIL);
  await type(/^Edenred password/, PASSWORD);
  await press('Send me the code');
}

async function giveCode() {
  await screen.findByLabelText(/^Code from the e-mail/);
  await type(/^Code from the e-mail/, '123456');
  await press('Check the code');
}

async function toCode() {
  const form = await openForm();
  await login();
  await screen.findByLabelText(/^Code from the e-mail/);
  return form;
}

async function toPin() {
  const form = await toCode();
  await giveCode();
  await screen.findByLabelText(/^Edenred app PIN/);
  return form;
}

beforeEach(() => {
  vi.useFakeTimers({ now: NOW, toFake: ['Date'] });
  setLocale('en');
  setHideAmounts(false);
});
afterEach(() => vi.useRealTimers());

describe('connecting an Edenred meal card', () => {
  it('is something to add, unless the server has it off', async () => {
    await show({ edenred: false });
    await fireEvent.click(screen.getAllByRole('button', { name: 'Add an account' })[0] as Element);
    const option = screen.getByRole('button', { name: /Edenred meal card/ });
    await waitFor(() => expect(option).toHaveTextContent('Turned off on this server'));
    expect(option).toBeDisabled();
  });

  it('takes three steps, and shows how far the first sync is', async () => {
    const { state, calls } = await show();
    const form = await openForm();
    expect(form).toHaveTextContent('Edenred has no official way in.');
    expect(form).toHaveTextContent('What Rahvo keeps:');
    expect(within(form).getByText('1 · E-mail and password').closest('li')).toHaveAttribute(
      'aria-current',
      'step',
    );
    // Nothing is sent with something missing.
    await press('Send me the code');
    expect(form).toHaveTextContent('Type your Edenred password.');
    expect(said(calls, START)).toHaveLength(0);

    await login();
    const code = await screen.findByLabelText(/^Code from the e-mail/);
    expect(calls).toContainEqual({ call: START, body: { email: EMAIL, password: PASSWORD } });
    expect(form).toHaveTextContent('a•••@e•••.com');
    await waitFor(() => expect(code).toHaveFocus());

    await type(/^Code from the e-mail/, ' 123456 ');
    await press('Check the code');
    await screen.findByLabelText(/^Edenred app PIN/);
    expect(calls).toContainEqual({ call: CODE, body: { code: '123456' } });

    await type(/^Edenred app PIN/, '1234');
    await press('Connect');
    const done = await screen.findByRole('dialog', { name: 'Connected' });
    expect(calls).toContainEqual({ call: PIN, body: { pin: '1234' } });
    expect(done).toHaveTextContent('1 meal card found');
    expect(done).toHaveTextContent('Refeição •••• 4821');
    expect(done).toHaveTextContent('Edenred Educação · •••• 7310');
    expect(done).toHaveTextContent('Not a meal card: not supported yet');
    expect(done).toHaveTextContent('Reading what Edenred gives…');

    state.connections = [connection()];
    state.accounts = [account()];
    await waitFor(() => expect(done).toHaveTextContent('€181.05'), { timeout: 4000 });
    expect(done).toHaveTextContent('4 new');
    expect(within(done).getByRole('link', { name: 'Open the account' })).toHaveAttribute(
      'href',
      '/meal-card?id=m1',
    );
    // It is connected: closing cancels nothing.
    await fireEvent.click(within(done).getAllByRole('button', { name: 'Close' })[0] as Element);
    expect(said(calls, CANCEL)).toHaveLength(0);
  });

  it('marks both fields when Edenred refuses the login, and keeps what was typed', async () => {
    await show({ refuse: { [START]: [422, 'edenred_credentials'] } });
    const form = await openForm();
    await login();
    expect(await within(form).findByRole('alert')).toHaveTextContent(
      'Edenred didn’t accept this e-mail and password.',
    );
    expect(screen.getByLabelText(/^Edenred e-mail/)).toHaveAttribute('aria-invalid', 'true');
    expect(screen.getByLabelText(/^Edenred password/)).toHaveAttribute('aria-invalid', 'true');
    expect(screen.getByLabelText(/^Edenred password/)).toHaveValue(PASSWORD);
  });

  it.each([
    ['edenred_unavailable', 503, 'in maintenance'],
    ['edenred_locked', 422, 'has blocked sign-in for now'],
    ['edenred_changed', 502, 'something Rahvo doesn’t know'],
  ])('says why it can’t start: %s', async (code, status, text) => {
    await show({ refuse: { [START]: [status, code] } });
    const form = await openForm();
    await login();
    expect(await within(form).findByRole('alert')).toHaveTextContent(text);
    expect(screen.getByLabelText(/^Edenred e-mail/)).not.toHaveAttribute('aria-invalid', 'true');
  });

  it('lets a wrong code be typed again, or another be sent', async () => {
    const { state, calls } = await show({ refuse: { [CODE]: [422, 'edenred_code'] } });
    const form = await toCode();
    await giveCode();
    expect(await within(form).findByText(/Wrong code/)).toBeVisible();
    expect(screen.getByLabelText(/^Code from the e-mail/)).toHaveAttribute('aria-invalid', 'true');

    await press('Send a new code');
    expect(await within(form).findByText('Edenred sent a new code.')).toBeVisible();
    expect(said(calls, RESEND)).toHaveLength(1);
    expect(screen.getByLabelText(/^Code from the e-mail/)).toHaveValue('');
    state.refuse = {};
    await giveCode();
    expect(await screen.findByLabelText(/^Edenred app PIN/)).toBeVisible();
  });

  it.each([
    ['edenred_setup_lost', 409],
    ['setup_not_found', 404],
  ])('starts again when the sign-in is lost: %s', async (code, status) => {
    await show({ refuse: { [CODE]: [status, code] } });
    const form = await toCode();
    await giveCode();
    expect(await within(form).findByRole('alert')).toHaveTextContent('The sign-in expired.');
    expect(within(form).queryByRole('button', { name: 'Send a new code' })).toBeNull();
    await press('Start again');
    expect(await screen.findByLabelText(/^Edenred e-mail/)).toHaveValue(EMAIL);
  });

  it('asks for the PIN again when Edenred refuses it', async () => {
    const { calls } = await show({ refuse: { [PIN]: [422, 'edenred_pin'] } });
    const form = await toPin();
    await type(/^Edenred app PIN/, '0000');
    await press('Connect');
    expect(await within(form).findByText(/Edenred didn’t accept this PIN/)).toBeVisible();
    expect(within(form).getByRole('button', { name: 'Connect' })).toBeEnabled();
    expect(said(calls, PIN)).toHaveLength(1);
  });

  it.each([
    ['edenred_no_card', 'has no meal card'],
    ['edenred_pin_challenge', 'asked for another code'],
  ])('ends when the PIN leads nowhere: %s', async (code, text) => {
    await show({ refuse: { [PIN]: [422, code] } });
    const form = await toPin();
    await type(/^Edenred app PIN/, '1234');
    await press('Connect');
    expect(await within(form).findByRole('alert')).toHaveTextContent(text);
    expect(within(form).getByRole('button', { name: 'Start again' })).toBeEnabled();
  });

  it('forgets everything when it is closed halfway, here and at the server', async () => {
    const { calls } = await show();
    const form = await toCode();
    await fireEvent.click(within(form).getAllByRole('button', { name: 'Close' })[0] as Element);
    await waitFor(() => expect(said(calls, CANCEL)).toHaveLength(1));
    await openForm();
    expect(screen.getByLabelText(/^Edenred e-mail/)).toHaveValue('');
    expect(screen.getByLabelText(/^Edenred password/)).toHaveValue('');
  });
});

describe('the meal cards among the accounts', () => {
  const row = () => screen.getByRole('link', { name: 'Refeição •••• 4821' }).closest('li');

  it('have a group of their own, and open their account', async () => {
    await show({ connections: [connection()], accounts: [account()], transactions: MOVEMENTS });
    expect(screen.getByRole('heading', { name: 'Meal card' })).toBeVisible();
    expect(row()).toHaveTextContent('€181.05');
    await waitFor(() => expect(row()).toHaveTextContent('Synced'));
    expect(row()?.querySelector('.chip')).toBeNull();
    await fireEvent.click(screen.getByRole('link', { name: 'Refeição •••• 4821' }));
    expect(await screen.findByRole('heading', { name: /^Movements/ })).toBeVisible();
    expect(location.pathname + location.search).toBe('/meal-card?id=m1');
  });

  it('say when they must sign in again, or fail', async () => {
    const { state } = await show({ connections: [reauth()], accounts: [account()] });
    await waitFor(() => expect(row()).toHaveTextContent('Edenred asks you to sign in again'));
    expect(screen.getByText('Edenred asks you to sign in again.')).toBeVisible();

    state.connections = [
      connection(
        { status: 'error', last_error: 'network', synced_at: '2026-12-16T12:00:00Z' },
        { failing_since: '2026-12-16T18:00:00Z' },
      ),
    ];
    await fireEvent(document, new Event('visibilitychange'));
    await waitFor(() => expect(row()).toHaveTextContent(/Not syncing since .*16/));
    expect(row()).toHaveTextContent('Failing');
    expect(screen.getByRole('button', { name: 'Try now' })).toBeEnabled();
  });

  it('say nothing on top while Edenred is in maintenance', async () => {
    const down = connection(
      { last_error: 'maintenance' },
      { maintenance_since: '2026-12-17T22:00:00Z' },
    );
    await show({ connections: [down], accounts: [account()] });
    await waitFor(() => expect(row()).toHaveTextContent('Edenred is in maintenance'));
    expect(screen.queryByText(/^Edenred in maintenance since/)).toBeNull();
  });

  it('can be connected again once removed', async () => {
    await show({ accounts: [account()] });
    expect(row()).toHaveTextContent('Not connected');
    await press('Connect again');
    expect(screen.getByRole('dialog', { name: 'Connect your meal card' })).toBeVisible();
  });
});

describe('a meal card', () => {
  const FINE = { connections: [connection()], accounts: [account()], transactions: MOVEMENTS };

  it('shows its balance and the movements since the top-up, with the balance after each', async () => {
    await show({ ...FINE, runs: [run()] }, '/meal-card');
    const main = screen.getByRole('main');
    await waitFor(() => expect(main).toHaveTextContent('Balance matches Edenred'));
    expect(within(main).getByRole('img', { name: '€181.05' })).toBeVisible();
    expect(main).toHaveTextContent(/€176\.00 topped up/);
    expect(main).toHaveTextContent('€16.30 spent since');
    const rows = [...main.querySelectorAll('[data-row]')];
    expect(rows.map((one) => one.getAttribute('data-row'))).toEqual(['c', 'b', 'a']);
    expect(rows[0]).toHaveTextContent('CANTINA DO BAIRRO');
    expect(rows[0]).toHaveTextContent('MCC 5812 · 12:48');
    expect(rows[0]).toHaveTextContent('6.50');
    expect(rows[1]).toHaveTextContent('€187.55');
    expect(rows[2]).toHaveTextContent('Top-up · employer');
    expect(main).toHaveTextContent('History from');
    expect(main).toHaveTextContent(EMAIL);
    await waitFor(() => expect(main).toHaveTextContent('1 new · 3 known'));
  });

  it('syncs now, and says when it can again', async () => {
    const { state, calls } = await show(FINE, '/meal-card');
    await screen.findByRole('button', { name: 'Sync now' });
    state.connections = [connection({ sync_again_at: '2026-12-18T12:15:00Z' })];
    await press('Sync now');
    await waitFor(() => expect(said(calls, 'POST /api/connections/e1/sync')).toHaveLength(1));
    expect(await screen.findByText(/^Sync again from/)).toBeVisible();
    expect(await screen.findByRole('button', { name: 'Sync now' })).toBeDisabled();
  });

  it('is calm about the nightly maintenance, and warns before a sync', async () => {
    vi.setSystemTime(new Date('2026-12-18T03:00:00Z'));
    await show(FINE, '/meal-card');
    const banner = (await screen.findByText('Edenred is in its nightly maintenance.')).closest(
      '.banner',
    );
    expect(banner?.className).not.toMatch(/banner--(warn|bad)/);
    expect(screen.getByText(/^Maintenance · next try/)).toBeVisible();
    expect(screen.getByText(/until 07:00 in Lisbon/)).toBeVisible();
    expect(screen.getByRole('button', { name: 'Sync now' })).toBeEnabled();
  });

  it('is calm about a long maintenance too', async () => {
    const down = connection(
      { last_error: 'maintenance' },
      { maintenance_since: '2026-12-17T22:00:00Z' },
    );
    await show({ ...FINE, connections: [down] }, '/meal-card');
    const banner = (await screen.findByText(/^Edenred in maintenance since/)).closest('.banner');
    expect(banner?.className).not.toMatch(/banner--(warn|bad)/);
    expect(screen.getByText('Maintenance · trying each sync')).toBeVisible();
  });

  it('says since when it fails and why, and tries again', async () => {
    const failing = connection(
      { status: 'error', last_error: 'edenred_changed', synced_at: '2026-11-10T12:00:00Z' },
      { failing_since: '2026-12-16T12:00:00Z' },
    );
    const { state, calls } = await show(
      { ...FINE, connections: [failing], runs: [run({ error: 'edenred_changed' })] },
      '/meal-card',
    );
    const title = await screen.findByText(/^Rahvo can’t sync Edenred since .*16/);
    const banner = title.closest('.banner');
    expect(banner).toHaveClass('banner--bad');
    expect(banner).toHaveTextContent('its app may have changed');
    expect(banner).toHaveTextContent('Older movements may start to drop out');
    expect(screen.getByRole('heading', { name: /last known/ })).toBeVisible();
    expect(await screen.findByText('Edenred answered something Rahvo doesn’t know.')).toBeVisible();
    state.connections = [connection()];
    await press('Try now');
    await waitFor(() => expect(title).not.toBeInTheDocument());
    expect(said(calls, 'POST /api/connections/e1/sync')).toHaveLength(1);
  });

  it('says which movements are missing', async () => {
    const gaps: Account['gaps'] = [
      { from: '2026-12-03', to: '2026-12-05', reason: 'missing_movement', unexplained_minor: -980 },
    ];
    await show({ ...FINE, accounts: [account({ gaps })] }, '/meal-card');
    const note = (await screen.findByText(/^Movements are missing/)).closest('.banner');
    expect(note).toHaveTextContent(/They add up to .*9\.80/);
    expect(screen.queryByText(/Balance matches/)).toBeNull();
  });

  it('is removed only after asking, and keeps what it has', async () => {
    const { calls } = await show(FINE, '/meal-card');
    const erase = 'DELETE /api/edenred/connections/e1';
    await press(/^Remove/);
    expect(screen.getByText(/^Rahvo erases your Edenred e-mail/)).toBeVisible();
    expect(said(calls, erase)).toHaveLength(0);
    await press(/^Remove/);
    expect(await screen.findByText(/^This card isn’t connected/)).toBeVisible();
    expect(said(calls, erase)).toHaveLength(1);
    expect(screen.getByText('CANTINA DO BAIRRO')).toBeVisible();
  });

  it('says so when it isn’t there', async () => {
    open({}, '/meal-card');
    expect(await screen.findByText('This meal card isn’t there.')).toBeVisible();
  });
});

describe('signing in again', () => {
  const STOPPED = { connections: [reauth()], accounts: [account()], transactions: MOVEMENTS };

  async function toLastStep() {
    await fireEvent.click(
      (await screen.findAllByRole('button', { name: 'Re-authenticate' }))[0] as Element,
    );
    const form = screen.getByRole('dialog', { name: 'Re-authenticate Edenred' });
    expect(form).toHaveTextContent('Edenred asked for the e-mail code again.');
    expect(screen.getByLabelText(/^Edenred e-mail/)).toHaveValue(EMAIL);
    await type(/^Edenred password/, PASSWORD);
    await press('Send me the code');
    await giveCode();
    await screen.findByLabelText(/^Edenred app PIN/);
    await type(/^Edenred app PIN/, '1234');
    await fireEvent.click(within(form).getByRole('button', { name: 'Sign in again' }));
    return form;
  }

  it('has the e-mail filled in, and keeps the account', async () => {
    const { state, calls } = await show(STOPPED, '/meal-card');
    await toLastStep();
    expect(calls).toContainEqual({
      call: START,
      body: { email: EMAIL, password: PASSWORD, connection_id: 'e1' },
    });
    expect(await screen.findByText(/^Signed in again/)).toBeVisible();
    expect(screen.queryByRole('dialog', { name: 'Re-authenticate Edenred' })).toBeNull();
    expect(screen.queryByText('Edenred asks you to sign in again.')).toBeNull();
    expect(said(calls, CANCEL)).toHaveLength(0);

    // The sync after it shows by itself.
    state.connections = [connection({ synced_at: '2026-12-18T12:00:10Z' })];
    state.accounts = [account({ balance_minor: 17_000 })];
    expect(await screen.findByRole('img', { name: '€170.00' }, { timeout: 4000 })).toBeVisible();
  });

  it('refuses another login', async () => {
    await show({ ...STOPPED, refuse: { [PIN]: [409, 'edenred_other_login'] } }, '/meal-card');
    const form = await toLastStep();
    expect(await within(form).findByRole('alert')).toHaveTextContent(
      'This is another Edenred login.',
    );
    expect(within(form).getByRole('button', { name: 'Start again' })).toBeEnabled();
  });

  it('says so when it didn’t help', async () => {
    const runs = [run({ account_id: null, trigger: 'renewal', error: 'reauth_required' })];
    await show({ ...STOPPED, runs }, '/meal-card');
    expect(
      await screen.findByText('Edenred asked for a code again right after you signed in.'),
    ).toBeVisible();
  });

  it('speaks Portuguese', async () => {
    setLocale('pt-BR');
    await show(STOPPED, '/meal-card');
    expect(await screen.findByText('A Edenred pede para você entrar de novo.')).toBeVisible();
    await fireEvent.click(screen.getAllByRole('button', { name: 'Reautenticar' })[0] as Element);
    const form = screen.getByRole('dialog', { name: 'Reautenticar Edenred' });
    expect(form).toHaveTextContent('Use o mesmo login da Edenred: outro é recusado.');
    expect(within(form).getByLabelText(/^E-mail da Edenred/)).toHaveValue(EMAIL);
  });
});

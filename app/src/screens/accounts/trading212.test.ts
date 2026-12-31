import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../../App.svelte';
import {
  Api,
  type Account,
  type Connection,
  type FirstSync,
  type InvestmentAccount,
  type Me,
  type SyncRun,
} from '../../lib/api/client';
import { setLocale } from '../../lib/i18n/index.svelte';
import { setHideAmounts } from '../../lib/prefs.svelte';
import { go } from '../../lib/router.svelte';
import { APPLE, investment, received } from '../invest/fixture';

const ALEX: Me = {
  id: '00000000-0000-4000-8000-000000000001',
  name: 'Alex Doe',
  email: 'alex@example.com',
  initials: 'AD',
  is_admin: true,
  signed_in_with: null,
  email_confirmation: null,
};

const KEY = '10000001INVENTEDKEY7Q2F';
const DAY = 86_400_000;
const isoIn = (days: number) => new Date(Date.now() + days * DAY).toISOString();

function connection(change: Partial<Connection> = {}): Connection {
  return {
    id: 't1',
    provider: 'trading212',
    institution: 'Trading 212',
    country: null,
    status: 'active',
    consent_expires_at: null,
    created_at: isoIn(-30),
    synced_at: isoIn(0),
    last_error: null,
    sync_again_at: null,
    warning: false,
    stopped_at: null,
    removed: false,
    trading212: {
      environment: 'live',
      key_end: '7Q2F',
      key_added_at: '2026-12-01T10:00:00Z',
      first_sync: null,
    },
    edenred: null,
    ...change,
  };
}

const ACCOUNT: Account = {
  id: 'i1',
  name: 'Trading 212 Invest',
  kind: 'investment',
  currency: 'EUR',
  by_hand: false,
  connection_id: 't1',
  tracked: true,
  iban: null,
  balance_minor: 834_063,
  transactions: 12,
  last_booked_on: '2026-12-16',
  pending: 0,
  history_start: '2026-02-03',
  balance_off_minor: null,
  shared: true,
  gaps: [],
  investment: {
    read_at: '2026-12-16T14:00:00Z',
    cash_minor: 14_235,
    invested_minor: 819_828,
    holdings: 4,
  },
  card: null,
};

const FIRST: FirstSync = {
  steps: [
    { part: 'value', state: 'done', pages: 0, back_to: null },
    { part: 'transactions', state: 'running', pages: 3, back_to: '2026-04-02' },
    { part: 'dividends', state: 'waiting', pages: 0, back_to: null },
    { part: 'orders', state: 'waiting', pages: 0, back_to: null },
  ],
};

const RUN: SyncRun = {
  id: 'r1',
  account_id: 'i1',
  job: 'history',
  trigger: 'on_demand',
  date_from: null,
  date_to: null,
  started_at: isoIn(0),
  finished_at: isoIn(0),
  received: 5,
  inserted: 2,
  known: 3,
  pending: 0,
  unread: 0,
  balance_off_minor: 0,
  error: null,
};

interface State {
  trading212: boolean;
  connections: Connection[];
  accounts: Account[];
  /** What the next key gets: an error code, or nothing to be taken. */
  refuse: { status: number; code: string } | null;
  /** What a new connection is. */
  made: Connection;
  refreshed: number;
  investment: InvestmentAccount;
}

/** The accounts screen over a server in memory that has Trading 212. */
async function show(change: Partial<State> = {}) {
  const state: State = {
    trading212: true,
    connections: [],
    accounts: [],
    refuse: null,
    made: connection(),
    refreshed: 0,
    investment: investment(),
    ...change,
  };
  const calls: { call: string; body?: unknown }[] = [];
  const fetchFn = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const { pathname, searchParams } = new URL(String(input), 'https://rahvo.example.com');
    const call = `${init?.method ?? 'GET'} ${pathname}`;
    const body: unknown = init?.body ? JSON.parse(String(init.body)) : undefined;
    calls.push(body === undefined ? { call } : { call, body });
    const key = () => {
      if (state.refuse) {
        const { status, code } = state.refuse;
        return Response.json({ error: { code, message: code } }, { status });
      }
      state.connections = [state.made];
      state.accounts = [ACCOUNT];
      return Response.json(state.made, { status: 201 });
    };
    switch (call) {
      case 'GET /api/me':
        return Response.json(ALEX);
      case 'GET /api/month':
        return Response.json({ today: '2026-12-16', currency: 'EUR', month: null });
      case 'GET /api/open-banking':
        return Response.json({
          configured: false,
          country: 'PT',
          trading212: state.trading212,
          edenred: false,
        });
      case 'GET /api/connections':
        return Response.json(state.connections);
      case 'GET /api/accounts':
        return Response.json(state.accounts);
      case 'POST /api/trading212/values':
        return Response.json({ refreshed: state.refreshed });
      case 'POST /api/trading212/connections':
      case 'PUT /api/trading212/connections/t1/key':
        return key();
      case 'DELETE /api/trading212/connections/t1':
        state.connections = [];
        return new Response(null, { status: 204 });
      case 'GET /api/investments/i1':
        return Response.json(state.investment);
      case 'GET /api/investments/i1/holdings/AAPL_US_EQ':
        return Response.json(APPLE);
      case 'GET /api/investments/i1/dividends':
        return Response.json(received(Number(searchParams.get('year'))));
      case 'PATCH /api/accounts/i1':
        state.accounts = state.accounts.map((account) => ({ ...account, ...(body as object) }));
        return Response.json(state.accounts[0]);
      case 'POST /api/connections/t1/sync':
        return Response.json([RUN]);
      default:
        return Response.json([]);
    }
  });
  history.replaceState(null, '', '/accounts');
  go('/accounts', { replace: true });
  render(App, { api: new Api('', fetchFn), today: new Date(2026, 11, 16) });
  await screen.findByRole('heading', { name: /Kept by hand|Mantidas à mão/ });
  return { state, calls };
}

const type = (label: RegExp, value: string) =>
  fireEvent.input(screen.getByLabelText(label), { target: { value } });

async function openForm() {
  await fireEvent.click(await screen.findByRole('button', { name: /^Connect Trading 212/ }));
  return screen.getByRole('dialog', { name: 'Connect Trading 212' });
}

/** From its row to its screen. */
async function openAccount() {
  await fireEvent.click(await screen.findByRole('link', { name: /Trading 212 Invest/ }));
  await screen.findByRole('heading', { name: 'Holdings' });
  expect(location.pathname).toBe('/accounts/i1');
  await screen.findByRole('heading', { name: 'Connection' });
  return screen.getByRole('main');
}

beforeEach(() => {
  setLocale('en');
  setHideAmounts(false);
});

describe('connecting Trading 212', () => {
  it('is one of the three things to add', async () => {
    await show();
    await fireEvent.click(screen.getAllByRole('button', { name: 'Add an account' })[0] as Element);
    const sheet = screen.getByRole('dialog', { name: 'Add an account' });
    const bank = within(sheet).getByRole('button', { name: /A bank/ });
    await waitFor(() => expect(bank).toHaveTextContent('no open banking credentials'));
    expect(bank).toBeDisabled();
    expect(within(sheet).getByRole('button', { name: /Kept by hand/ })).toBeEnabled();
    await fireEvent.click(within(sheet).getByRole('button', { name: /Trading 212/ }));
    expect(screen.getByRole('dialog', { name: 'Connect Trading 212' })).toBeVisible();
  });

  it('says so when the server has no master key', async () => {
    await show({ trading212: false });
    expect(screen.queryByRole('heading', { name: 'Investments' })).not.toBeInTheDocument();
    await fireEvent.click(screen.getAllByRole('button', { name: 'Add an account' })[0] as Element);
    const option = screen.getByRole('button', { name: /Trading 212/ });
    await waitFor(() => expect(option).toHaveTextContent('no master key'));
    expect(option).toBeDisabled();
  });

  it('sends the key, and shows how far the first sync is', async () => {
    const details = connection().trading212;
    if (!details) throw new Error('no details');
    const made = connection({ synced_at: null, trading212: { ...details, first_sync: FIRST } });
    const { calls } = await show({ made });
    const form = await openForm();
    for (const permission of ['Account data', 'History · Dividends', 'Metadata']) {
      expect(form).toHaveTextContent(permission);
    }
    // Nothing is sent without a key and a secret.
    const send = within(form).getByRole('button', { name: 'Check the key and connect' });
    await fireEvent.click(send);
    expect(form).toHaveTextContent('Paste the key.');
    expect(form).toHaveTextContent('Paste the secret.');
    expect(calls.some(({ call }) => call === 'POST /api/trading212/connections')).toBe(false);

    await type(/^API key/, ` ${KEY} `);
    await type(/^API secret/, 'an-invented-secret');
    await type(/^Key expires/, '2027-06-01');
    await fireEvent.click(within(form).getByLabelText('Demo (practice)'));
    await fireEvent.click(send);

    const sheet = await screen.findByRole('dialog', { name: 'Connected' });
    expect(calls).toContainEqual({
      call: 'POST /api/trading212/connections',
      body: {
        key: KEY,
        secret: 'an-invented-secret',
        expires_on: '2027-06-01',
        environment: 'demo',
        name: 'Trading 212 Invest',
      },
    });
    expect(sheet).toHaveTextContent('Key checked.');
    await waitFor(() => expect(sheet).toHaveTextContent('4 holdings'));
    expect(sheet).toHaveTextContent('Page 3 · back to April 2026');
    expect(within(sheet).getByRole('button', { name: 'Sync now' })).toBeDisabled();
    expect(document.body.innerHTML).not.toContain('an-invented-secret');
  });

  it('marks both fields when the key is refused, and keeps what was typed', async () => {
    await show({ refuse: { status: 422, code: 'trading212_key_refused' } });
    const form = await openForm();
    await type(/^API key/, KEY);
    await type(/^API secret/, 'wrong');
    await fireEvent.click(within(form).getByRole('button', { name: 'Check the key and connect' }));
    expect(await within(form).findByRole('alert')).toHaveTextContent(
      'Trading 212 didn’t accept this key and secret.',
    );
    expect(screen.getByLabelText(/^API key/)).toHaveAttribute('aria-invalid', 'true');
    expect(screen.getByLabelText(/^API secret/)).toHaveAttribute('aria-invalid', 'true');
    expect(screen.getByLabelText(/^API key/)).toHaveValue(KEY);
  });

  it('names the permission a key lacks, on top and in the list', async () => {
    await show({ refuse: { status: 422, code: 'trading212_scope_history_dividends' } });
    const form = await openForm();
    await type(/^API key/, KEY);
    await type(/^API secret/, 'secret');
    await fireEvent.click(within(form).getByRole('button', { name: 'Check the key and connect' }));
    expect(await within(form).findByRole('alert')).toHaveTextContent('“History · Dividends”');
    const lacking = within(form).getByText('not allowed').closest('li');
    expect(lacking).toHaveTextContent('History · Dividends');
    expect(screen.getByLabelText(/^API key/)).not.toHaveAttribute('aria-invalid');
  });

  it('forgets the key and the secret when the form closes', async () => {
    await show();
    let form = await openForm();
    await type(/^API key/, KEY);
    await type(/^API secret/, 'secret');
    await fireEvent.click(within(form).getByRole('button', { name: 'Close' }));
    form = await openForm();
    expect(within(form).getByLabelText(/^API key/)).toHaveValue('');
    expect(within(form).getByLabelText(/^API secret/)).toHaveValue('');
  });
});

describe('a Trading 212 account', () => {
  it('shows what it is worth, and as of when', async () => {
    const { calls } = await show({ connections: [connection()], accounts: [ACCOUNT] });
    const row = await screen.findByRole('link', { name: /Trading 212 Invest/ });
    await waitFor(() => expect(row).toHaveTextContent('€8,340.63'));
    expect(row).toHaveTextContent('Cash and 4 holdings · as of');
    expect(calls).toContainEqual({ call: 'POST /api/trading212/values' });

    const sheet = await openAccount();
    expect(sheet).toHaveTextContent('€142.35 cash');
    expect(sheet).toHaveTextContent('€8,198.28 invested');
    expect(sheet).toHaveTextContent('•••• 7Q2F · added 1 Dec 2026');
    expect(sheet).toHaveTextContent('No date given');
    expect(sheet).toHaveTextContent('Real money');

    await fireEvent.click(within(sheet).getByRole('button', { name: 'Sync now' }));
    expect(await within(sheet).findByText('2 new · 3 known')).toBeVisible();
  });

  it('loads what it is worth again when it was just read', async () => {
    const { calls } = await show({
      connections: [connection()],
      accounts: [ACCOUNT],
      refreshed: 1,
    });
    const loads = () => calls.filter(({ call }) => call === 'GET /api/accounts').length;
    await waitFor(() => expect(loads()).toBeGreaterThan(1));
  });

  it('warns before the key ends, and takes another', async () => {
    const expiring = connection({ status: 'expiring', consent_expires_at: isoIn(9) });
    const { state, calls } = await show({ connections: [expiring], accounts: [ACCOUNT] });
    const warning = await screen.findByText(/Your Trading 212 key ends on .*, in (8|9|10) days\./);
    expect(warning).toBeVisible();
    await fireEvent.click(screen.getByRole('button', { name: 'Replace the key' }));
    const form = screen.getByRole('dialog', { name: 'Replace the key' });
    expect(within(form).queryByLabelText('Name in Rahvo')).not.toBeInTheDocument();

    state.refuse = { status: 409, code: 'trading212_other_account' };
    await type(/^API key/, KEY);
    await type(/^API secret/, 'secret');
    const send = within(form).getByRole('button', { name: 'Check and replace' });
    await fireEvent.click(send);
    expect(await within(form).findByRole('alert')).toHaveTextContent(
      'This key belongs to another Trading 212 account.',
    );
    state.refuse = null;
    await fireEvent.click(send);
    await screen.findByRole('dialog', { name: 'Trading 212 Invest' });
    expect(calls).toContainEqual({
      call: 'PUT /api/trading212/connections/t1/key',
      body: { key: KEY, secret: 'secret', expires_on: null },
    });
    await waitFor(() => expect(screen.queryByText(/key ends on/)).not.toBeInTheDocument());
  });

  it('says which account a warning is about when there are two', async () => {
    const revoked = connection({ id: 't2', status: 'revoked', last_error: 'key_refused' });
    const isa = { ...ACCOUNT, id: 'i2', name: 'My ISA', connection_id: 't2' };
    await show({ connections: [connection(), revoked], accounts: [ACCOUNT, isa] });
    const banner = (await screen.findByText('Trading 212 refused the key.')).closest('.banner');
    await waitFor(() => expect(banner).toHaveTextContent('My ISA'));
  });

  it('says when Trading 212 refused the key', async () => {
    const revoked = connection({ status: 'revoked', last_error: 'key_refused' });
    await show({ connections: [revoked], accounts: [ACCOUNT] });
    expect(await screen.findByText('Trading 212 refused the key.')).toBeVisible();
    expect(screen.getByRole('button', { name: 'Give a new key' })).toBeVisible();
    const sheet = await openAccount();
    expect(sheet).toHaveTextContent('Key refused');
    expect(within(sheet).queryByRole('button', { name: 'Sync now' })).not.toBeInTheDocument();
  });

  it('erases the key after asking, and the account stays', async () => {
    const { calls } = await show({ connections: [connection()], accounts: [ACCOUNT] });
    const sheet = await openAccount();
    await fireEvent.click(within(sheet).getByRole('button', { name: 'Remove the connection' }));
    expect(sheet).toHaveTextContent('The account, its transactions, its holdings');
    expect(calls.some(({ call }) => call.startsWith('DELETE'))).toBe(false);
    await fireEvent.click(within(sheet).getByRole('button', { name: 'Remove' }));
    await waitFor(() =>
      expect(calls).toContainEqual({ call: 'DELETE /api/trading212/connections/t1' }),
    );
    expect(await screen.findByText(/^Not connected: nothing new is read/)).toBeVisible();
    expect(screen.getByRole('heading', { name: /last known/ })).toBeVisible();
    await fireEvent.click(screen.getByRole('link', { name: 'Go to the accounts' }));
    expect(await screen.findByText(/Not connected · as of/)).toBeVisible();
    expect(screen.getByRole('link', { name: 'Trading 212 Invest' })).toBeVisible();
    expect(await screen.findByRole('button', { name: 'Connect again' })).toBeVisible();
  });

  it('speaks Portuguese', async () => {
    setLocale('pt-BR');
    await show({ connections: [connection()], accounts: [ACCOUNT] });
    expect(await screen.findByRole('heading', { name: 'Investimentos' })).toBeVisible();
    const row = await screen.findByRole('link', { name: /Trading 212 Invest/ });
    await waitFor(() => expect(row).toHaveTextContent('Caixa e 4 ativos'));
  });
});

describe("an investment account's screen", () => {
  const there = { connections: [connection()], accounts: [ACCOUNT] };

  it('says what was put in, what it holds and what moved', async () => {
    await show(there);
    const main = await openAccount();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Trading 212 Invest');
    expect(screen.getByRole('link', { name: /^Accounts/ })).toHaveAttribute('aria-current', 'page');
    expect(main).toHaveTextContent(/Put in €8,000.00/);
    expect(main).toHaveTextContent(/Taken out −€250.00/);
    expect(main).toHaveTextContent(/Put in, net €7,750.00/);
    expect(main).toHaveTextContent('Cash matches Trading 212 · checked');
    expect(
      screen.getByRole('img', {
        name: 'Worth €8,340.63 now; €7,750.00 put in, net. History from 3 Feb 2026.',
      }),
    ).toBeInTheDocument();
    const apple = screen.getByRole('button', { name: /Apple/ });
    expect(apple).toHaveTextContent('3.5 × $228.80 · cost €712.40');
    expect(apple).toHaveTextContent('€756.39 9%');
    expect(main).toHaveTextContent('Cash movements · December');
    for (const said of [
      'Taken from savings · to Checking',
      'Saving · from Checking',
      '37.32 shares · stays in the account',
      'Other side not known yet',
      'between my accounts · not counted',
    ]) {
      expect(main).toHaveTextContent(said);
    }
  });

  it('opens the buys and sells of a holding', async () => {
    await show(there);
    await openAccount();
    await fireEvent.click(screen.getByRole('button', { name: /Apple/ }));
    const panel = await screen.findByRole('dialog', { name: 'Apple' });
    expect(panel).toHaveTextContent('US0378331005');
    expect(panel).toHaveTextContent('in US dollars');
    expect(panel).toHaveTextContent('12 Mar 2026');
    await waitFor(() => expect(panel).toHaveTextContent('FX fee €0.15 inside'));
    expect(within(panel).getAllByText('Buy')).toHaveLength(4);
    await fireEvent.click(within(panel).getByRole('button', { name: 'Show 2 more' }));
    expect(within(panel).getAllByText('Buy')).toHaveLength(6);
    expect(panel).toHaveTextContent('not transactions, and never in the month');
    await fireEvent.click(within(panel).getByRole('button', { name: 'Close' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('writes out the sum when the cash is off', async () => {
    const off = investment({
      cash_check: {
        checked_at: '2026-12-16T14:00:00Z',
        reported_minor: 14_235,
        off_minor: -310,
        matched: { at: '2026-12-10T12:00:00Z', cash_minor: 12_477 },
        since: [
          { at: '2026-12-11T10:00:00Z', kind: 'dividend', name: 'Vanguard', amount_minor: 2_068 },
          { at: '2026-12-16T10:00:00Z', kind: 'deposit', name: null, amount_minor: 10_000 },
          { at: '2026-12-16T11:00:00Z', kind: 'buy', name: 'Vanguard', amount_minor: -10_000 },
        ],
      },
    });
    const { calls } = await show({ ...there, investment: off });
    const main = await openAccount();
    expect(main).toHaveTextContent('Rahvo is €3.10 off from Trading 212’s cash.');
    expect(main).toHaveTextContent('says €142.35; the movements Rahvo has add up to €145.45');
    await fireEvent.click(screen.getByRole('button', { name: 'See what is around it' }));
    const panel = screen.getByRole('dialog', { name: '€3.10 off' });
    expect(panel).toHaveTextContent('Vanguard · buy −€100.00');
    expect(panel).toHaveTextContent('Rahvo expects €145.45');
    expect(panel).toHaveTextContent('Off by −€3.10');
    await fireEvent.click(within(panel).getByRole('button', { name: 'Sync now' }));
    await waitFor(() => expect(calls).toContainEqual({ call: 'POST /api/connections/t1/sync' }));
  });

  it('can be left out of the month', async () => {
    const { calls } = await show(there);
    const main = await openAccount();
    const counts = within(main).getByRole('checkbox', { name: /Counts in the month/ });
    expect(counts).toBeChecked();
    await fireEvent.click(counts);
    expect(calls).toContainEqual({ call: 'PATCH /api/accounts/i1', body: { tracked: false } });
    await waitFor(() => expect(counts).not.toBeChecked());
  });

  it('keeps every figure hidden while amounts are', async () => {
    setHideAmounts(true);
    await show(there);
    const main = await openAccount();
    await fireEvent.click(screen.getByRole('button', { name: /Apple/ }));
    await screen.findByText('Buys and sells');
    expect(main.innerHTML).not.toMatch(/8,340|8,198|142\.35|756\.39|712\.40|7,750|37\.32/);
    expect(screen.getByRole('dialog').innerHTML).not.toMatch(/756\.39|712\.40|0\.84|100\.0/);
  });

  it('lists the dividends and interest of a year', async () => {
    await show(there);
    await openAccount();
    await fireEvent.click(screen.getByRole('link', { name: 'Dividends and interest' }));
    expect(await screen.findByRole('heading', { name: 'Received in 2026' })).toBeVisible();
    expect(location.pathname).toBe('/accounts/i1/dividends');
    const main = screen.getByRole('main');
    expect(main).toHaveTextContent('+€21.09');
    expect(main).toHaveTextContent('Interest on cash +€2.62');
    await fireEvent.change(screen.getByLabelText('Year'), { target: { value: '2025' } });
    expect(await screen.findByText('Nothing was received in 2025.')).toBeVisible();
    await fireEvent.click(screen.getByRole('link', { name: 'Back to the account' }));
    expect(await screen.findByRole('heading', { name: 'Holdings' })).toBeVisible();
  });
});

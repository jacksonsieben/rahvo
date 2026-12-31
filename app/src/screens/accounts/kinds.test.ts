import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../../App.svelte';
import { Api, type Account, type Me } from '../../lib/api/client';
import { setLocale } from '../../lib/i18n/index.svelte';
import { setHideAmounts } from '../../lib/prefs.svelte';
import { go } from '../../lib/router.svelte';

const ALEX: Me = {
  id: '00000000-0000-4000-8000-000000000001',
  name: 'Alex Doe',
  email: 'alex@example.com',
  initials: 'AD',
  is_admin: false,
  signed_in_with: null,
  email_confirmation: null,
};

function account(change: Partial<Account>): Account {
  return {
    id: 'h1',
    name: 'PoupeUp',
    kind: 'checking',
    currency: 'EUR',
    by_hand: true,
    connection_id: null,
    tracked: true,
    iban: null,
    balance_minor: 100_000,
    transactions: 3,
    last_booked_on: '2026-12-08',
    pending: 0,
    history_start: null,
    balance_off_minor: null,
    shared: true,
    gaps: [],
    investment: null,
    card: null,
    ...change,
  };
}

/** The accounts screen over a server in memory, with two accounts kept by hand. */
async function show(refuse = false) {
  let accounts = [account({}), account({ id: 'h2', name: 'Wallet', balance_minor: 4_000 })];
  const calls: { call: string; body?: unknown }[] = [];
  const fetchFn = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const { pathname } = new URL(String(input), 'https://rahvo.example.com');
    const call = `${init?.method ?? 'GET'} ${pathname}`;
    const body: unknown = init?.body ? JSON.parse(String(init.body)) : undefined;
    calls.push(body === undefined ? { call } : { call, body });
    switch (call) {
      case 'GET /api/me':
        return Response.json(ALEX);
      case 'GET /api/month':
        return Response.json({ today: '2026-12-16', currency: 'EUR', month: null });
      case 'GET /api/open-banking':
        return Response.json({
          configured: false,
          country: 'PT',
          trading212: false,
          edenred: false,
        });
      case 'GET /api/accounts':
        return Response.json(accounts);
      case 'POST /api/trading212/values':
        return Response.json({ refreshed: 0 });
      case 'PATCH /api/accounts/h1': {
        if (refuse) {
          const error = { code: 'internal', message: 'Something went wrong.' };
          return Response.json({ error }, { status: 500 });
        }
        accounts = accounts.map((one) =>
          one.id === 'h1' ? { ...one, ...(body as Partial<Account>) } : one,
        );
        return Response.json(accounts[0]);
      }
      default:
        return Response.json([]);
    }
  });
  history.replaceState(null, '', '/accounts');
  go('/accounts', { replace: true });
  render(App, { api: new Api('', fetchFn), today: new Date(2026, 11, 16) });
  await screen.findByRole('heading', { name: /Kept by hand|Mantidas à mão/ });
  return { calls };
}

const patches = (calls: { call: string }[]) => calls.filter(({ call }) => call.startsWith('PATCH'));

beforeEach(() => {
  setLocale('en');
  setHideAmounts(false);
});

describe('the type of an account kept by hand', () => {
  it('is shown in its row, with the types a connected account has', async () => {
    await show();
    const type = await screen.findByRole('combobox', { name: 'Type of PoupeUp' });
    expect(type).toHaveValue('checking');
    expect(
      within(type)
        .getAllByRole('option')
        .map((one) => one.textContent?.trim()),
    ).toEqual(['Everyday', 'Savings', 'Invested', 'Credit card']);
    expect(screen.getByRole('combobox', { name: 'Type of Wallet' })).toHaveValue('checking');
    // What the type changes, said once under the list.
    expect(type).toHaveAccessibleDescription(
      'Savings: what you put in counts as saved, and what comes back out of it as taken from savings. Everyday: money to and from it only moves.',
    );
  });

  it('changes with the account, and back', async () => {
    const { calls } = await show();
    const type = await screen.findByRole('combobox', { name: 'Type of PoupeUp' });
    await fireEvent.change(type, { target: { value: 'savings' } });
    await waitFor(() => expect(patches(calls)).toHaveLength(1));
    expect(patches(calls)[0]).toEqual({
      call: 'PATCH /api/accounts/h1',
      body: { kind: 'savings' },
    });
    // The accounts are read again, and the row shows what the server keeps.
    await waitFor(() =>
      expect(screen.getByRole('combobox', { name: 'Type of PoupeUp' })).toHaveValue('savings'),
    );
    expect(screen.getByRole('combobox', { name: 'Type of Wallet' })).toHaveValue('checking');

    await fireEvent.change(screen.getByRole('combobox', { name: 'Type of PoupeUp' }), {
      target: { value: 'checking' },
    });
    await waitFor(() => expect(patches(calls)).toHaveLength(2));
    expect(patches(calls)[1]).toEqual({
      call: 'PATCH /api/accounts/h1',
      body: { kind: 'checking' },
    });
    await waitFor(() =>
      expect(screen.getByRole('combobox', { name: 'Type of PoupeUp' })).toHaveValue('checking'),
    );
  });

  it('says why it failed, and stays as it was', async () => {
    await show(true);
    const type = await screen.findByRole('combobox', { name: 'Type of PoupeUp' });
    await fireEvent.change(type, { target: { value: 'savings' } });
    expect(await screen.findByRole('alert')).toBeInTheDocument();
    expect(type).toHaveValue('checking');
    expect(type).toBeEnabled();
  });

  it('speaks Portuguese', async () => {
    setLocale('pt-BR');
    await show();
    const type = await screen.findByRole('combobox', { name: 'Tipo de PoupeUp' });
    expect(
      within(type)
        .getAllByRole('option')
        .map((one) => one.textContent?.trim()),
    ).toEqual(['Dia a dia', 'Poupança', 'Investida', 'Cartão de crédito']);
    expect(type).toHaveAccessibleDescription(
      'Poupança: o que você põe nela conta como guardado, e o que volta dela como tirado da poupança. Dia a dia: o dinheiro de e para ela só muda de lugar.',
    );
  });
});

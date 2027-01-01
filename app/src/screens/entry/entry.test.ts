import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../../App.svelte';
import {
  Api,
  type Account,
  type ClosedMonthPreview,
  type Me,
  type Month,
  type NewPlanItem,
  type NewTransaction,
  type PlanHistory,
  type PlanItem,
  type PlanOutlook,
  type Transaction,
} from '../../lib/api/client';
import { setLocale } from '../../lib/i18n/index.svelte';
import { setHideAmounts } from '../../lib/prefs.svelte';
import { go } from '../../lib/router.svelte';
import { december, TODAY } from '../month/fixture';
import { AHEAD, APART, IN_DECEMBER, NOTHING_AHEAD, REPEATS } from '../plan/fixture';

const ALEX: Me = {
  id: '00000000-0000-4000-8000-000000000001',
  name: 'Alex Doe',
  email: 'alex@example.com',
  initials: 'AD',
  is_admin: true,
  signed_in_with: null,
  email_confirmation: null,
};

const CASH: Account = {
  id: 'cash',
  name: 'Cash',
  kind: 'checking',
  currency: 'EUR',
  by_hand: true,
  connection_id: null,
  tracked: true,
  iban: null,
  balance_minor: 5000,
  transactions: 1,
  last_booked_on: '2026-12-16',
  pending: 0,
  history_start: null,
  balance_off_minor: null,
  shared: true,
  gaps: [],
  investment: null,
  card: null,
};
const BANK: Account = {
  ...CASH,
  id: 'bank',
  name: 'Everyday',
  by_hand: false,
  connection_id: 'connection',
};

/** A savings account the bank fills in: where a saving can go. */
const JAR: Account = { ...BANK, id: 'jar', name: 'Jar', kind: 'savings', balance_minor: 90000 };

const WHY = {
  confidence_pct: 100,
  reasons: [
    { why: 'same_amount', pct: 40 },
    { why: 'days_apart', pct: 15 },
    { why: 'debit_iban', pct: 45 },
  ],
  statement: null,
};

function tx(id: string, name: string, amount_minor: number, rest: Partial<Transaction> = {}) {
  const made: Transaction = {
    id,
    account_id: 'cash',
    manual: true,
    deleted: false,
    main_income: false,
    booked_on: '2026-12-16',
    amount_minor,
    currency: 'EUR',
    description: name,
    counterparty_name: null,
    flow: amount_minor > 0 ? 'income' : 'expense',
    plan_item_id: null,
    outside_plan: false,
    category_item_id: null,
    category: null,
    idle_category: null,
    category_rule_id: null,
    suggestion: null,
    transfer: null,
    ...rest,
  };
  return made;
}

function planned(id: string, type: PlanItem['type'], amount_minor: number): PlanItem {
  const due_day = type === 'fixed' ? 22 : null;
  return {
    id,
    type,
    versions: [
      {
        applies_from: '2026-08-27',
        name: id,
        amount_minor,
        due_day,
        active: true,
        categories: [],
        account_id: null,
      },
    ],
  };
}

interface State {
  accounts: Account[];
  transactions: Transaction[];
  items: PlanItem[];
  month: Month | null;
  /** When the items that don't come every month fall. */
  outlook: PlanOutlook;
  /** The closed months from before the plan. */
  history: PlanHistory['months'];
  /** The closed months any change changes. */
  closed: ClosedMonthPreview[];
  /** The next write answers with this instead. */
  refuse: { status: number; code: string } | null;
}

/** A server in memory that keeps what is written, as the API does. */
function server(change: Partial<State> = {}) {
  const state: State = {
    accounts: [CASH, BANK],
    transactions: [
      tx('parking', 'Parking', -650),
      tx('market', 'Supermarket', -4210, { account_id: 'bank', manual: false }),
      tx('flowers', 'Flowers', -2200, { deleted: true, booked_on: '2026-12-15' }),
    ],
    items: [
      planned('Phone', 'fixed', 20000),
      planned('Groceries', 'variable', 60000),
      planned('Emergency fund', 'saving', 30000),
    ],
    month: december(),
    outlook: NOTHING_AHEAD,
    history: [],
    closed: [],
    refuse: null,
    ...change,
  };
  const writes: { method: string; path: string; body?: unknown }[] = [];
  const error = (status: number, code: string) =>
    Response.json({ error: { code, message: code } }, { status });
  let made = 0;

  const fetchFn = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const { pathname, searchParams } = new URL(String(input), 'http://localhost');
    const method = init?.method ?? 'GET';
    const body: unknown = init?.body ? JSON.parse(String(init.body)) : undefined;
    const view = { today: TODAY, currency: 'EUR', month: state.month };
    const [, , place, id, action] = pathname.split('/');
    if (place === 'month' && id === 'preview')
      return Response.json({ before: view, after: view, closed: state.closed });
    // What every opening of the app asks: no write of the person.
    if (pathname === '/api/trading212/values') return Response.json({ refreshed: 0 });
    if (method === 'GET') {
      if (place === 'setup')
        return Response.json({ needed: false, sign_up_open: false, providers: [] });
      if (place === 'me') return Response.json(ALEX);
      if (place === 'month') return Response.json(view);
      if (place === 'accounts') return Response.json(state.accounts);
      if (place === 'plan-items' && id === 'outlook') return Response.json(state.outlook);
      if (place === 'plan-items' && id === 'history')
        return Response.json({ months: state.history });
      if (place === 'plan-items') return Response.json(state.items);
      if (place === 'categories' || place === 'category-rules') return Response.json([]);
      if (place === 'instalments') return Response.json({ plans: [], declined: [] });
      if (action === 'transfer') return Response.json(WHY);
      if (pathname === '/api/review/categories') return Response.json([]);
      if (place === 'transactions' && action === 'history') return Response.json([]);
      if (place === 'transactions') {
        // Either the ones that count or the deleted ones, never both.
        const deleted = searchParams.get('deleted') === 'true';
        return Response.json(state.transactions.filter((one) => one.deleted === deleted));
      }
      return error(404, 'not_found');
    }
    if (state.refuse) {
      const { status, code } = state.refuse;
      state.refuse = null;
      return error(status, code);
    }
    writes.push({ method, path: pathname, body });
    if (place === 'accounts') {
      const account = { ...CASH, ...(body as object), id: 'new', transactions: 0 };
      state.accounts = [...state.accounts, { ...account, last_booked_on: null }];
      return Response.json(account, { status: 201 });
    }
    if (place === 'main-income') {
      const chosen = (body as { transaction_id?: string } | undefined)?.transaction_id;
      state.transactions = state.transactions.map((one) => ({
        ...one,
        main_income: one.id === chosen,
      }));
      return new Response(null, { status: 204 });
    }
    if (place === 'transactions') {
      const old = state.transactions.find((one) => one.id === id);
      if (id && !old) return error(404, 'not_found');
      const sent = (method === 'DELETE' ? {} : (body ?? {})) as Partial<NewTransaction>;
      const now = {
        ...(old ?? tx(`new-${++made}`, '', 0)),
        ...sent,
        deleted: method === 'DELETE',
      } as Transaction;
      state.transactions = [...state.transactions.filter((one) => one !== old), now];
      return method === 'DELETE' ? new Response(null, { status: 204 }) : Response.json(now);
    }
    if (place === 'plan-items') {
      if (method === 'POST' && !id) {
        const { type, ...version } = body as NewPlanItem;
        const now = { id: `new-${++made}`, type, versions: [{ ...version, active: true }] };
        state.items = [...state.items, now];
        return Response.json(now, { status: 201 });
      }
      if (method === 'DELETE' && !action) {
        state.items = state.items.filter((one) => one.id !== id);
      } else if (action === 'versions') {
        const { versions } = body as Pick<PlanItem, 'versions'>;
        state.items = state.items.map((one) => (one.id === id ? { ...one, versions } : one));
        return Response.json(state.items.find((one) => one.id === id));
      }
      return new Response(null, { status: 204 });
    }
    return error(404, 'not_found');
  });
  return { api: new Api('', fetchFn), state, writes };
}

async function show(
  path: '/transactions' | '/plan' | '/accounts',
  change: Partial<State> = {},
  heading: string | RegExp = /^(Transactions|Plan|Accounts)$/,
) {
  const made = server(change);
  go(path, { replace: true });
  render(App, { api: made.api, today: new Date(2026, 11, 18) });
  await screen.findByRole('heading', { name: heading, level: 1 });
  return made;
}

const button = (name: string | RegExp) => screen.findByRole('button', { name });
const press = async (name: string | RegExp) => fireEvent.click(await button(name));
const dialog = () => within(screen.getByRole('dialog'));
/** A button in the open form, which may share its name with the top bar's. */
const submit = (name: string) => fireEvent.click(dialog().getByRole('button', { name }));
const type = (label: string | RegExp, value: string) =>
  fireEvent.input(dialog().getByLabelText(label), { target: { value } });
const choose = (label: string | RegExp, value: string) =>
  fireEvent.change(dialog().getByLabelText(label), { target: { value } });
const closed = () => waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
/** "New transaction" is there twice: "+" on a phone, words from 720 px. */
const openNew = async (name: string) => {
  const [first] = await screen.findAllByRole('button', { name });
  await fireEvent.click(first as HTMLElement);
  // It opens once everything has loaded.
  await screen.findByRole('dialog');
};

beforeEach(() => {
  localStorage.clear();
  setHideAmounts(false);
  setLocale('en');
});

describe('transactions by hand', () => {
  it('adds one, says what is free now, and undoes it', async () => {
    const { writes } = await show('/transactions');
    await openNew('New transaction');
    expect(dialog().getByLabelText('Amount')).toHaveFocus();

    await type('Amount', '12.50');
    await type('Description', 'Lunch');
    await submit('Change');
    await choose('Counts against', 'Groceries');
    await submit('Add transaction');

    await closed();
    expect(writes).toEqual([
      {
        method: 'POST',
        path: '/api/transactions',
        body: {
          account_id: 'cash',
          booked_on: TODAY,
          amount_minor: -1250,
          description: 'Lunch',
          counterparty_name: null,
          plan_item_id: 'Groceries',
          flow: 'expense',
        },
      },
    ]);
    expect(screen.getByText('Added. Free now: €549.70.')).toBeInTheDocument();
    expect(await button(/Lunch/)).toBeInTheDocument();

    await press('Undo');
    await waitFor(() => expect(writes.at(-1)?.method).toBe('DELETE'));
    await waitFor(() => expect(screen.queryByRole('button', { name: /Lunch/ })).toBeNull());
  });

  it('says what is missing and sends nothing', async () => {
    const { writes } = await show('/transactions');
    await openNew('New transaction');
    await submit('Add transaction');
    expect(dialog().getByText('Type an amount.')).toBeInTheDocument();
    expect(dialog().getByText('Say in a word or two what it was.')).toBeInTheDocument();
    expect(dialog().getByLabelText('Amount')).toHaveFocus();
    expect(writes).toEqual([]);
  });

  it('keeps what was typed when the server fails, and saves on the next try', async () => {
    const { state, writes } = await show('/transactions');
    await openNew('New transaction');
    await type('Amount', '3');
    await type('Description', 'Coffee');
    state.refuse = { status: 500, code: 'internal' };
    await submit('Add transaction');

    expect(await screen.findByText(/The server didn’t answer/)).toBeInTheDocument();
    expect(dialog().getByLabelText('Description')).toHaveValue('Coffee');
    await submit('Try again');
    await closed();
    expect(writes).toHaveLength(1);
  });

  it('edits one, and undo writes back what it was', async () => {
    const { writes } = await show('/transactions');
    await press(/Parking/);
    await submit('Edit');
    expect(dialog().getByLabelText('Amount')).toHaveValue('6.50');
    await type('Amount', '8.50');
    await submit('Save changes');

    expect(await screen.findByText(/^Saved\./)).toBeInTheDocument();
    expect(writes[0]).toMatchObject({
      method: 'PUT',
      path: '/api/transactions/parking',
      body: { amount_minor: -850, description: 'Parking' },
    });
    await press('Undo');
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes[1]).toMatchObject({ method: 'PUT', body: { amount_minor: -650 } });
  });

  it('deletes one after asking, and brings it back', async () => {
    const { writes } = await show('/transactions');
    await press(/Parking/);
    await submit('Delete');
    expect(dialog().getByText('Delete “Parking”?')).toBeInTheDocument();
    expect(writes).toEqual([]);
    await submit('Delete');
    await closed();
    expect(screen.queryByRole('button', { name: /Parking/ })).not.toBeInTheDocument();

    await press('Undo');
    expect(await button(/Parking/)).toBeInTheDocument();
    expect(writes.map(({ method, path }) => `${method} ${path}`)).toEqual([
      'DELETE /api/transactions/parking',
      'POST /api/transactions/parking/restore',
    ]);
  });

  it('one the bank reported can only be ignored', async () => {
    await show('/transactions');
    await press(/Supermarket/);
    expect(dialog().getByText(/The bank reported this one/)).toBeInTheDocument();
    expect(dialog().queryByRole('button', { name: 'Edit' })).not.toBeInTheDocument();
    expect(dialog().queryByRole('button', { name: 'Delete' })).not.toBeInTheDocument();
    expect(dialog().getByRole('button', { name: 'Ignore it' })).toBeInTheDocument();
  });

  it('a credit from the bank can be the salary, and undo goes back to calendar months', async () => {
    const pay = tx('pay', 'Studio North', 90000, { account_id: 'bank', manual: false });
    const month = { ...december(), main_income: null };
    const { state, writes } = await show('/transactions', {
      month,
      transactions: [...server().state.transactions, pay],
    });
    await press(/Studio North/);
    await submit('This is my salary');
    await waitFor(() => expect(state.transactions.find((one) => one.id === 'pay')?.main_income));
    expect(await screen.findByText(/Your months now start/)).toBeInTheDocument();
    await waitFor(() =>
      expect(dialog().queryByRole('button', { name: 'This is my salary' })).not.toBeInTheDocument(),
    );
    await press('Undo');
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes).toEqual([
      { method: 'PUT', path: '/api/main-income', body: { transaction_id: 'pay' } },
      { method: 'DELETE', path: '/api/main-income', body: undefined },
    ]);
  });

  it('a credit can be money back on a plan item, and then income again', async () => {
    const back = tx('back', 'Grocer', 1250, { account_id: 'bank', manual: false });
    const { writes } = await show('/transactions', {
      transactions: [...server().state.transactions, back],
    });
    await press(/Grocer/);
    expect(dialog().getByText('Income')).toBeInTheDocument();
    await submit('It’s money back');
    expect(dialog().getByText(/lowers that line/)).toBeInTheDocument();
    // Savings are not on offer: they are set aside, not spent.
    expect(dialog().queryByRole('button', { name: /Emergency fund/ })).not.toBeInTheDocument();
    await submit('Groceries Variable');
    expect(await screen.findByText(/Counted as money back/)).toBeInTheDocument();
    expect(dialog().getByText('Money back · Groceries')).toBeInTheDocument();
    expect(writes.slice(0, 2)).toEqual([
      {
        method: 'PUT',
        path: '/api/transactions/back/plan-item',
        body: { plan_item_id: 'Groceries' },
      },
      { method: 'PUT', path: '/api/transactions/back/flow', body: { flow: 'expense' } },
    ]);

    await submit('It’s income');
    await waitFor(() => expect(dialog().getByText('Income')).toBeInTheDocument());
    expect(writes.slice(2)).toEqual([
      { method: 'PUT', path: '/api/transactions/back/plan-item', body: { plan_item_id: null } },
      { method: 'PUT', path: '/api/transactions/back/flow', body: { flow: 'income' } },
    ]);
    // Undo waits for the request before it to finish.
    await waitFor(() =>
      expect(document.querySelector('.en-acts')).toHaveAttribute('aria-busy', 'false'),
    );
    await press('Undo');
    await waitFor(() => expect(writes).toHaveLength(6));
    expect(writes.slice(4)).toEqual([
      {
        method: 'PUT',
        path: '/api/transactions/back/plan-item',
        body: { plan_item_id: 'Groceries' },
      },
      { method: 'PUT', path: '/api/transactions/back/flow', body: { flow: 'expense' } },
    ]);
  });

  it('money back on something never planned lowers Unplanned', async () => {
    const back = tx('back', 'Shoe Shop', 3000, { account_id: 'bank', manual: false });
    const { writes } = await show('/transactions', {
      transactions: [...server().state.transactions, back],
    });
    await press(/Shoe Shop/);
    await submit('It’s money back');
    await fireEvent.click(dialog().getByRole('button', { name: /Something outside the plan/ }));
    expect(await screen.findByText(/Counted as money back/)).toBeInTheDocument();
    expect(dialog().getByText('Money back · not in the plan')).toBeInTheDocument();
    expect(writes).toEqual([
      { method: 'PUT', path: '/api/transactions/back/plan-item', body: { plan_item_id: null } },
      { method: 'PUT', path: '/api/transactions/back/flow', body: { flow: 'expense' } },
    ]);
  });

  it('shows what ignoring one changes before it is ignored', async () => {
    const { writes } = await show('/transactions');
    await press(/Supermarket/);
    await submit('Ignore it');
    expect(await dialog().findByText('What this changes')).toBeInTheDocument();
    expect(writes).toEqual([]);
    await submit('Ignore it');
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]).toMatchObject({ method: 'PUT', body: { flow: 'ignored' } });
    expect(await dialog().findByRole('button', { name: 'Count it again' })).toBeInTheDocument();
  });

  it('a transfer says where the money went, and that Rahvo matched it', async () => {
    const matched = { auto: true, in_transit: false, confidence_pct: 100, rule_id: null };
    const bank = { account_id: 'bank', manual: false, booked_on: '2026-12-15' };
    const [out, back, saved] = [
      { ...matched, account_id: 'cash', transaction_id: 'in', booked_on: '2026-12-16' },
      { ...matched, account_id: 'bank', transaction_id: 'out', booked_on: '2026-12-15' },
      { ...matched, account_id: 'cash', transaction_id: null, booked_on: null, in_transit: true },
    ];
    await show('/transactions', {
      transactions: [
        tx('out', 'Withdrawal', -6000, { ...bank, flow: 'transfer', transfer: out }),
        tx('in', 'Into the drawer', 6000, { flow: 'transfer', transfer: back }),
        tx('jar', 'Put aside', -3000, { ...bank, flow: 'saving', transfer: saved }),
      ],
    });
    // Neither spent nor received: no sign, and the same way on both sides.
    const row = await button(/Withdrawal/);
    expect(row).toHaveTextContent('Transfer · auto · Everyday → Cash');
    expect(within(row).getByText('€60.00')).toHaveClass('amount--transfer');
    expect(await button(/Into the drawer/)).toHaveTextContent('Transfer · auto · Everyday → Cash');
    expect(await button(/Put aside/)).toHaveTextContent('Saving · auto · Everyday → Cash');

    await fireEvent.click(row);
    expect(dialog().getByText('To').nextElementSibling).toHaveTextContent(/^Cash · .*16 Dec/);
    expect(dialog().getByText('By Rahvo, on its own')).toBeInTheDocument();
    expect(await dialog().findByText('1 day apart')).toBeInTheDocument();
    expect(dialog().getByText('Score').nextElementSibling).toHaveTextContent('100%');
    await fireEvent.keyDown(window, { key: 'Escape' });
    await closed();
    await press(/Put aside/);
    expect(dialog().getByText('To').nextElementSibling).toHaveTextContent('Cash · not there yet');
  });

  it('finds by name, and shows the deleted ones when asked', async () => {
    await show('/transactions');
    expect(await button(/Parking/)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Flowers/ })).not.toBeInTheDocument();
    await press('Show deleted (1)');
    expect(await button(/Flowers/)).toBeInTheDocument();

    const search = screen.getByRole('searchbox');
    await fireEvent.input(search, { target: { value: 'park' } });
    expect(screen.queryByRole('button', { name: /Supermarket/ })).not.toBeInTheDocument();
    await fireEvent.input(search, { target: { value: 'zzz' } });
    expect(screen.getByText(/^Nothing matches/)).toBeInTheDocument();
  });

  it('asks before losing what was typed, also when going to another place', async () => {
    await show('/transactions');
    await openNew('New transaction');
    await type('Description', 'Lunch');
    await fireEvent.keyDown(window, { key: 'Escape' });
    expect(dialog().getByText('Leave without saving what you typed?')).toBeInTheDocument();
    await submit('Keep writing');
    expect(dialog().getByLabelText('Description')).toHaveValue('Lunch');

    go('/accounts');
    expect(location.pathname).toBe('/transactions');
    await waitFor(() =>
      expect(dialog().getByText('Leave without saving what you typed?')).toBeInTheDocument(),
    );
    await submit('Discard');
    await closed();
    go('/accounts');
    expect(location.pathname).toBe('/accounts');
  });

  it('with only synced accounts there is nothing to write in', async () => {
    await show('/transactions', { accounts: [BANK] });
    expect(await screen.findByRole('link', { name: 'Keep an account by hand' })).toHaveAttribute(
      'href',
      '/accounts',
    );
    expect(screen.queryByRole('button', { name: 'New transaction' })).not.toBeInTheDocument();
  });

  it('speaks Portuguese, with its decimal comma', async () => {
    setLocale('pt-BR');
    const { writes } = await show('/transactions', {}, 'Transações');
    await openNew('Nova transação');
    await type('Valor', '1.234,56');
    await type('Descrição', 'Almoço');
    await submit('Adicionar transação');
    await closed();
    expect(writes[0]).toMatchObject({ body: { amount_minor: -123456, description: 'Almoço' } });
  });
});

describe('the plan', () => {
  it('shows fixed items, savings and envelopes', async () => {
    await show('/plan');
    expect(await button(/^Phone/)).toHaveTextContent('€200.00');
    expect(await button(/^Groceries/)).toHaveTextContent('Spent €410.00 · €190.00 left');
    expect(await button(/^Emergency fund/)).toHaveTextContent('Saved 28 Nov');
    const titles = screen.getAllByRole('heading', { level: 2 }).map((one) => one.textContent);
    expect(titles).toEqual(expect.arrayContaining(['Fixed', 'Saving', 'Variable']));
  });

  it('puts aside an amount each month into a savings account', async () => {
    const saving = planned('Emergency fund', 'saving', 30000);
    const into = {
      ...saving,
      versions: saving.versions.map((one) => ({ ...one, account_id: 'jar' })),
    };
    const { writes } = await show('/plan', {
      accounts: [CASH, BANK, JAR],
      items: [planned('Phone', 'fixed', 20000), into],
    });
    expect(await button(/^Emergency fund/)).toHaveTextContent('Into Jar · Saved 28 Nov');
    await press(/^Put aside each month/);
    // Only an account that holds savings, the first already chosen.
    const select = dialog().getByLabelText('Goes into');
    expect(select).toHaveValue('jar');
    const offered = within(select)
      .getAllByRole('option')
      .map((one) => one.textContent);
    expect(offered).toEqual(['Choose an account…', 'Jar']);
    // Found by its account, not by category.
    expect(dialog().queryByLabelText('Categories it covers')).toBeNull();
    await type('Name', 'Holidays');
    await type(/^Amount a month/, '100');
    await type(/^Usual day/, '5');
    await submit('Add to the plan');
    await closed();
    expect(writes[0]).toEqual({
      method: 'POST',
      path: '/api/plan-items',
      body: {
        type: 'saving',
        applies_from: '2026-11-27',
        name: 'Holidays',
        amount_minor: 10000,
        due_day: 5,
        categories: [],
        account_id: 'jar',
      },
    });
    expect(await button(/^Holidays/)).toHaveTextContent('Into Jar · Due day 5 · to come');
  });

  it('a saving needs an account to go into', async () => {
    const { writes } = await show('/plan');
    await press(/^Add a fixed item/);
    await fireEvent.click(dialog().getByRole('radio', { name: 'Put aside each month' }));
    expect(dialog().getByText(/You have no savings account yet/)).toBeInTheDocument();
    await type('Name', 'Holidays');
    await type(/^Amount a month/, '100');
    await submit('Add to the plan');
    expect(dialog().getByText('Choose the account the money goes into.')).toBeInTheDocument();
    expect(writes).toEqual([]);
  });

  it('speaks Portuguese about savings', async () => {
    setLocale('pt-BR');
    await show('/plan', { accounts: [CASH, BANK, JAR] }, 'Plano');
    expect(await button(/^Emergency fund/)).toHaveTextContent(/^Emergency fund.*Guardado/);
    await press(/^Guardar um valor por mês/);
    expect(dialog().getByLabelText('Vai para')).toHaveValue('jar');
  });

  it('adds an envelope from this month, and undo takes it out', async () => {
    const { writes } = await show('/plan');
    await press(/^Add an envelope/);
    await type('Name', 'Pets');
    await type(/^Amount a month/, '40');
    await submit('Add to the plan');
    await closed();
    expect(writes[0]).toEqual({
      method: 'POST',
      path: '/api/plan-items',
      body: {
        type: 'variable',
        applies_from: '2026-11-27',
        name: 'Pets',
        amount_minor: 4000,
        due_day: null,
        categories: [],
        account_id: null,
      },
    });
    expect(await button(/^Pets/)).toBeInTheDocument();
    await press('Undo');
    await waitFor(() => expect(screen.queryByRole('button', { name: /^Pets/ })).toBeNull());
    expect(writes.at(-1)?.method).toBe('DELETE');
  });

  it('a change from next month keeps this month as it is', async () => {
    const { writes } = await show('/plan');
    await press(/^Phone/);
    await type(/^Amount a month/, '250');
    await fireEvent.click(dialog().getByRole('radio', { name: /January/ }));
    await submit('Save changes');
    await closed();
    expect(writes[0]).toMatchObject({
      method: 'PUT',
      path: '/api/plan-items/Phone/versions',
      body: {
        versions: [
          { applies_from: '2026-08-27', amount_minor: 20000 },
          { applies_from: '2026-12-27', amount_minor: 25000, active: true },
        ],
      },
    });
    expect(screen.getByText('Saved. It applies from January.')).toBeInTheDocument();
    expect(await button(/^Phone/)).toHaveTextContent('€250.00 from January');
  });

  describe('the months before it', () => {
    const figures = {
      fixed_minor: 0,
      saving_minor: 0,
      variable_minor: 0,
      unplanned_minor: 90000,
      overrun_minor: 0,
      result_minor: 5000,
    };
    const change = (month: string, result_minor = 5000): ClosedMonthPreview => ({
      start: month,
      month,
      before: figures,
      after: { ...figures, fixed_minor: 85000, unplanned_minor: 5000, result_minor },
    });
    const history = ['2026-06-01', '2026-07-01'].map((day) => ({ start: day, month: day }));

    it('asks before changing closed months, saying how many, and undoes it', async () => {
      const { writes } = await show('/plan', {
        history,
        closed: [change('2026-06-01'), change('2026-07-01')],
      });
      await press(/^Phone/);
      await dialog().findByLabelText('Also in the months before your plan');
      await choose('Also in the months before your plan', '2026-06-01');
      await submit('See what changes');
      expect(dialog().getByText('Change closed months too?')).toBeInTheDocument();
      expect(
        await dialog().findByText('2 closed months change, from June 2026 to July 2026'),
      ).toBeInTheDocument();
      expect(dialog().getByText('Fixed').parentElement).toHaveTextContent('€0.00 → €1,700.00');
      expect(dialog().getByText('Unplanned').parentElement).toHaveTextContent(
        '€1,800.00 → €100.00',
      );
      expect(dialog().getByText(/What was left in each month stays the same/)).toBeInTheDocument();
      expect(writes).toEqual([]);

      await submit('Save and change 2 months');
      await closed();
      expect(writes[0]).toMatchObject({
        method: 'PUT',
        path: '/api/plan-items/Phone/versions',
        body: {
          versions: [{ applies_from: '2026-08-27' }, { applies_from: '2026-11-27' }],
          history_from: '2026-06-01',
        },
      });
      expect(
        screen.getByText(/^Saved. The months before your plan changed too./),
      ).toBeInTheDocument();
      await press('Undo');
      await waitFor(() => expect(writes).toHaveLength(2));
      expect(writes[1]?.body).toEqual({ versions: planned('Phone', 'fixed', 20000).versions });
    });

    it('goes back to the form with what was typed, and names a result that changes', async () => {
      const { writes } = await show('/plan', { history, closed: [change('2026-07-01', 6000)] });
      await press(/^Add a fixed item/);
      await type('Name', 'Rent');
      await type(/^Amount a month/, '850');
      await dialog().findByLabelText('Also in the months before your plan');
      await choose('Also in the months before your plan', '2026-07-01');
      await submit('See what changes');
      expect(await dialog().findByText('1 closed month changes: July 2026')).toBeInTheDocument();
      expect(dialog().getByText('Result of July 2026').parentElement).toHaveTextContent(
        '€50.00 → €60.00',
      );
      expect(dialog().queryByText(/What was left in each month/)).toBeNull();
      await submit('Back to the form');
      expect(dialog().getByLabelText('Name')).toHaveValue('Rent');
      await submit('See what changes');
      await fireEvent.click(await dialog().findByRole('button', { name: /^Save and change 1/ }));
      await closed();
      expect(writes[0]?.body).toMatchObject({ name: 'Rent', history_from: '2026-07-01' });
    });

    it('are not offered when every closed month had a plan', async () => {
      await show('/plan');
      await press(/^Phone/);
      expect(dialog().getByText('Closed months keep the plan they had.')).toBeInTheDocument();
      expect(dialog().queryByLabelText('Also in the months before your plan')).toBeNull();
    });

    it('asks in Portuguese', async () => {
      setLocale('pt-BR');
      await show('/plan', { history, closed: [change('2026-06-01')] }, 'Plano');
      await press(/^Phone/);
      await dialog().findByLabelText('Também nos meses antes do seu plano');
      await choose('Também nos meses antes do seu plano', '2026-06-01');
      await submit('Ver o que muda');
      expect(await dialog().findByText('1 mês fechado muda: junho de 2026')).toBeInTheDocument();
    });
  });

  it('refuses a name that is taken', async () => {
    const { writes } = await show('/plan');
    await press(/^Add a fixed item/);
    await type('Name', 'phone');
    await type(/^Amount a month/, '10');
    await submit('Add to the plan');
    expect(dialog().getByText('The plan already has an item with this name.')).toBeInTheDocument();
    expect(writes).toEqual([]);
  });

  it('deletes an item with nothing paid from this month, and brings it back', async () => {
    const { writes } = await show('/plan');
    await press(/^Phone/);
    await submit('Delete');
    expect(dialog().getByText('Delete “Phone” from the plan?')).toBeInTheDocument();
    await submit('Delete');
    await closed();
    expect(writes[0]).toMatchObject({
      body: { versions: [{ active: true }, { applies_from: '2026-11-27', active: false }] },
    });
    expect(screen.queryByRole('button', { name: /^Phone/ })).not.toBeInTheDocument();
    await press('Undo');
    expect(await button(/^Phone/)).toBeInTheDocument();
    expect(writes[1]).toMatchObject({ body: { versions: [{ active: true }] } });
  });

  it('without a month yet, points to what starts one', async () => {
    await show('/plan', { accounts: [], transactions: [], items: [], month: null });
    expect(
      await screen.findByRole('heading', { name: 'The plan starts with your first transaction' }),
    ).toBeInTheDocument();
  });
});

describe('skipping a fixed item', () => {
  it('leaves it out of this month only', async () => {
    const { writes } = await show('/plan');
    await press(/^Phone/);
    await submit('Skip this month');
    expect(await dialog().findByText('What this changes')).toBeInTheDocument();
    expect(writes).toEqual([]);
    await submit('Skip this month');
    await closed();
    expect(writes).toMatchObject([
      { method: 'PUT', path: '/api/plan-items/Phone/skips/2026-11-27' },
    ]);
  });
});

describe('an account kept by hand', () => {
  it('is added, and its first transaction starts in it', async () => {
    const { writes } = await show('/accounts');
    await openNew('Add an account');
    await fireEvent.click(screen.getByRole('button', { name: /^Kept by hand/ }));
    await type('Name', 'Meal card');
    await type('How much is in it today?', '80');
    await submit('Add account');
    await closed();
    expect(writes[0]).toMatchObject({
      method: 'POST',
      path: '/api/accounts',
      body: { name: 'Meal card', kind: 'checking', currency: 'EUR', balance_minor: 8000 },
    });
    expect(await screen.findByText('Meal card')).toBeInTheDocument();

    await press('Write one');
    expect(await screen.findByRole('dialog')).toBeInTheDocument();
    expect(location.pathname).toBe('/transactions');
    expect(dialog().getByLabelText(/^Account/)).toHaveValue('new');
  });
});

describe('plan items that do not come every month', () => {
  const apart = () => {
    const month = december();
    month.items = [...month.items, ...IN_DECEMBER];
    return { items: [planned('Phone', 'fixed', 20000), ...APART], month, outlook: AHEAD };
  };
  const date = (label: string | RegExp, value: string) => type(label, value);

  it('come under their own heading, with their rhythm, date and what is put aside', async () => {
    await show('/plan', apart());
    expect(await screen.findByText('Not every month')).toBeInTheDocument();
    const insurance = await button(/^Car insurance/);
    expect(insurance).toHaveTextContent('Every year · next 12 Jan · €385.00 of €420.00 put aside');
    // Its part of this month, not the whole.
    expect(insurance).toHaveTextContent(/€35\.00\s*this month/);
    expect(await button(/^Barber/)).toHaveTextContent('About every 6–8 weeks · paid 16 Dec');
    expect(await button(/^Dentist/)).toHaveTextContent('Just once · 21 Dec · to come');
    // What December plans: the phone, the part, the barber and the dentist.
    const fixed = screen.getByRole('heading', { name: 'Fixed' }).parentElement;
    expect(fixed).toHaveTextContent('€347.00');
  });

  it('shows the next twelve months, and what falls in each', async () => {
    await show('/plan', apart());
    const table = within(
      await screen.findByRole('table', {
        name: 'When each item falls, over the next twelve months',
      }),
    );
    const cells = (name: RegExp) =>
      within(table.getByRole('row', { name }))
        .getAllByRole('cell')
        .map((one) => one.textContent.trim());
    expect(table.getAllByRole('columnheader')).toHaveLength(13);
    expect(cells(/^Car insurance/).slice(0, 3)).toEqual([
      'a part put aside',
      'falls here',
      'a part put aside',
    ]);
    expect(cells(/^Barber/).slice(0, 5)).toEqual([
      'falls here',
      '',
      'around here',
      '',
      'around here',
    ]);
    expect(cells(/^Falls in the month, €/).slice(0, 5)).toEqual(['112', '420', '22', '–', '22']);
  });

  it('a plan where everything comes every month has no such table', async () => {
    await show('/plan');
    await button(/^Phone/);
    expect(screen.queryByRole('table')).toBeNull();
    expect(screen.queryByText('Not every month')).toBeNull();
  });

  it('adds one that comes every year, a part every month unless said otherwise', async () => {
    const { writes } = await show('/plan');
    await press(/^Add a fixed item/);
    await type('Name', 'Website domain');
    await type(/^Amount a month/, '15');
    await choose('Repeats', 'year');
    // A day of the month is of no use now.
    expect(dialog().queryByLabelText(/^Usual day/)).toBeNull();
    expect(dialog().getByLabelText(/^Amount each time/)).toHaveValue('15');
    await submit('Add to the plan');
    expect(dialog().getByText('Choose a date.')).toBeInTheDocument();
    expect(writes).toEqual([]);
    await date('Next on', '2027-03-14');
    expect(dialog().getByRole('radio', { name: /^Put a part aside every month/ })).toBeChecked();
    expect(
      dialog().getByText('€3.75 a month until 14 Mar, then €1.25 a month'),
    ).toBeInTheDocument();
    await submit('Add to the plan');
    await closed();
    expect(writes[0]).toEqual({
      method: 'POST',
      path: '/api/plan-items',
      body: {
        type: 'fixed',
        applies_from: '2026-11-27',
        name: 'Website domain',
        amount_minor: 1500,
        due_day: null,
        categories: [],
        account_id: null,
        repeat: { kind: 'every_months', every: 12, on: '2027-03-14' },
        spread: true,
      },
    });
  });

  it('adds one that comes about every few weeks, counted from the last time', async () => {
    const { writes } = await show('/plan');
    await press(/^Add a fixed item/);
    await type('Name', 'Barber');
    await type(/^Amount a month/, '22');
    await choose('Repeats', 'about');
    expect(dialog().getByLabelText('Every')).toHaveValue('6');
    await type('to … weeks', '5');
    await date('Last time', '2026-12-16');
    await submit('Add to the plan');
    expect(dialog().getByText(/^Two numbers of weeks/)).toBeInTheDocument();
    await type('to … weeks', '8');
    expect(dialog().getByText(/^Next: between 27 Jan and 10 Feb/)).toBeInTheDocument();
    expect(dialog().getByRole('radio', { name: /^All in the month it falls in/ })).toBeChecked();
    await submit('Add to the plan');
    await closed();
    expect(writes[0]?.body).toMatchObject({
      repeat: { kind: 'about_weeks', every: 6, to: 8, on: '2026-12-16' },
      spread: false,
    });
  });

  it('adds a one-off expense from its own button', async () => {
    const { writes } = await show('/plan');
    await press(/^Add a one-off expense/);
    expect(dialog().getByRole('heading', { name: 'New one-off expense' })).toBeInTheDocument();
    expect(dialog().getByText(/^It is reserved from now until it is paid/)).toBeInTheDocument();
    expect(dialog().queryByText('How it counts in the month')).toBeNull();
    await type('Name', 'Dentist');
    await type('Amount', '90');
    await date('On', '2026-12-21');
    await submit('Add to the plan');
    await closed();
    const body = writes[0]?.body as NewPlanItem;
    expect(body.repeat).toEqual({ kind: 'once', on: '2026-12-21' });
    expect(body).not.toHaveProperty('spread');
  });

  it('a new amount alone keeps the rhythm as it was', async () => {
    const { writes } = await show('/plan', apart());
    await press(/^Barber/);
    expect(dialog().getByLabelText(/^Last time/)).toHaveValue('2026-12-16');
    await type(/^Amount each time/, '24');
    await submit('Save changes');
    await closed();
    const { versions } = writes[0]?.body as Pick<PlanItem, 'versions'>;
    expect(versions.at(-1)).toMatchObject({
      amount_minor: 2400,
      repeat: REPEATS.barber,
      spread: false,
    });
  });

  it('a one-off item that won’t happen leaves the plan; a part put aside has nothing to skip', async () => {
    const { writes } = await show('/plan', apart());
    await press(/^Dentist/);
    await submit('It won’t happen');
    expect(dialog().getByText(/^It leaves the plan/)).toBeInTheDocument();
    await submit('It won’t happen');
    await closed();
    expect(writes).toMatchObject([
      { method: 'PUT', path: '/api/plan-items/Dentist/skips/2026-11-27' },
    ]);
    await press(/^Car insurance/);
    expect(dialog().queryByRole('button', { name: 'Not this time' })).toBeNull();
    expect(dialog().getByRole('button', { name: 'Delete from the plan' })).toBeInTheDocument();
  });

  it('one that was paid is gone once its month is over', async () => {
    const was = apart();
    was.month.items = was.month.items.filter(({ id }) => id !== 'Dentist');
    await show('/plan', { ...was, outlook: { ...AHEAD, finished: ['Dentist'] } });
    expect(await button(/^Barber/)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^Dentist/ })).toBeNull();
  });

  it('speaks Portuguese', async () => {
    setLocale('pt-BR');
    await show('/plan', apart(), 'Plano');
    expect(await screen.findByText('Não é todo mês')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Próximos doze meses' })).toBeInTheDocument();
    await press(/^Adicionar um gasto único/);
    expect(dialog().getByLabelText('Repete')).toHaveValue('once');
  });
});

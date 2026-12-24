import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../../App.svelte';
import {
  Api,
  type Account,
  type CardSettings,
  type CardView,
  type Me,
  type Month,
  type NewAccount,
  type NewTransaction,
  type Statement,
  type StatementDetail,
  type StatementLine,
  type Transaction,
} from '../../lib/api/client';
import { cardQuery } from '../../lib/address';
import { limitCells } from '../../lib/cards';
import { setLocale } from '../../lib/i18n/index.svelte';
import { setHideAmounts } from '../../lib/prefs.svelte';
import { current, go, query } from '../../lib/router.svelte';
import { december, TODAY } from '../month/fixture';

const ALEX: Me = {
  id: '00000000-0000-4000-8000-000000000001',
  name: 'Alex Doe',
  email: 'alex@example.com',
  initials: 'AD',
  is_admin: true,
  signed_in_with: null,
};

const SETTINGS: CardSettings = {
  credit_limit_minor: 200_000,
  closing_day: 4,
  due_day: 20,
  pays_from: 'main',
  entry: 'purchases',
};
const MAIN: Account = {
  id: 'main',
  name: 'Everyday',
  kind: 'checking',
  currency: 'EUR',
  by_hand: false,
  connection_id: 'connection',
  tracked: true,
  iban: null,
  balance_minor: 90_000,
  transactions: 3,
  last_booked_on: '2026-12-16',
  pending: 0,
  history_start: null,
  balance_off_minor: null,
  shared: true,
  gaps: [],
  investment: null,
  card: null,
};
const GOLD: Account = {
  ...MAIN,
  id: 'gold',
  name: 'Gold card',
  kind: 'credit_card',
  balance_minor: -17_085,
  card: { number_end: '4021', settings: SETTINGS },
};
const STORE: Account = {
  ...GOLD,
  id: 'store',
  name: 'Store card',
  by_hand: true,
  connection_id: null,
  card: { number_end: null, settings: { ...SETTINGS, credit_limit_minor: null } },
};

const DUE: Statement = {
  month: '2026-12-01',
  from: '2026-11-05',
  closes_on: '2026-12-04',
  usually_closes_on: '2026-12-04',
  due_on: '2026-12-20',
  status: 'due',
  purchases: 2,
  purchases_minor: 12_935,
  refunds_minor: 1_500,
  carried_minor: 0,
  total_minor: 11_435,
  paid_minor: 0,
  left_minor: 11_435,
  rolls_over: false,
};
const OPEN: Statement = {
  ...DUE,
  month: '2027-01-01',
  from: '2026-12-05',
  closes_on: '2027-01-04',
  usually_closes_on: '2027-01-04',
  due_on: '2027-01-20',
  status: 'open',
  purchases: 1,
  purchases_minor: 5_650,
  refunds_minor: 0,
  total_minor: 5_650,
  left_minor: 5_650,
};

const line = (id: string, on: string, amount_minor: number): StatementLine => ({
  id,
  name: id,
  on,
  booked_on: on,
  amount_minor,
  plan_item_id: null,
});

function tx(id: string, amount_minor: number, rest: Partial<Transaction> = {}): Transaction {
  return {
    id,
    account_id: 'gold',
    manual: false,
    deleted: false,
    main_income: false,
    booked_on: '2026-12-10',
    amount_minor,
    currency: 'EUR',
    description: id,
    counterparty_name: null,
    flow: 'expense',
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
}

interface State {
  accounts: Account[];
  transactions: Transaction[];
  statements: Statement[];
  detail: Partial<StatementDetail>;
  month: Month;
}

/** A server in memory with the card's statements as they are given. */
function server(change: Partial<State> = {}) {
  const state: State = {
    accounts: [MAIN, GOLD],
    transactions: [],
    statements: [OPEN, DUE],
    detail: {},
    month: december(),
    ...change,
  };
  const writes: { method: string; path: string; body?: unknown }[] = [];
  const fetchFn = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const { pathname, searchParams } = new URL(String(input), 'http://localhost');
    const method = init?.method ?? 'GET';
    const body: unknown = init?.body ? JSON.parse(String(init.body)) : undefined;
    const month = { today: TODAY, currency: 'EUR', month: state.month };
    const [, , place, id, action, , last] = pathname.split('/');
    if (place === 'month' && id === 'preview')
      return Response.json({ before: month, after: month });
    if (pathname === '/api/trading212/values') return Response.json({ refreshed: 0 });
    if (place === 'cards' && last === 'preview') {
      const { closes_on } = body as { closes_on: string };
      if (closes_on > '2027-01-03')
        return Response.json(
          { error: { code: 'closing_date_invalid', message: 'no' } },
          { status: 422 },
        );
      return Response.json({
        before: DUE,
        after: { ...DUE, closes_on, total_minor: 12_675 },
        bank_total_minor: 12_675,
        joined: [line('Bakery', '2026-12-05', -1_240)],
        left: [],
      });
    }
    if (method === 'GET') {
      if (place === 'setup')
        return Response.json({ needed: false, sign_up_open: false, providers: [] });
      if (place === 'me') return Response.json(ALEX);
      if (place === 'month') return Response.json(month);
      if (place === 'accounts') return Response.json(state.accounts);
      if (place === 'transactions')
        return Response.json(searchParams.get('deleted') === 'true' ? [] : state.transactions);
      if (place === 'cards' && !id) {
        const statement = state.statements.find((one) => one.status !== 'open') ?? null;
        const cards = state.accounts.filter(({ kind }) => kind === 'credit_card');
        return Response.json(cards.map((card) => ({ account_id: card.id, statement })));
      }
      if (place === 'cards' && id) {
        const wanted = searchParams.get('statement');
        const statement =
          state.statements.find((one) => one.month === wanted) ??
          state.statements.find((one) => !['open', 'paid'].includes(one.status)) ??
          state.statements[0];
        const shown = statement && {
          statement,
          bank_total_minor: null,
          lines: [],
          payments: [],
          ...state.detail,
        };
        const view = { account_id: id, shown: shown ?? null, statements: state.statements };
        return Response.json(view satisfies CardView);
      }
      return Response.json([]);
    }
    writes.push({ method, path: pathname, body });
    if (place === 'accounts') {
      const { name, card } = body as NewAccount;
      const made = { ...STORE, id: 'new', name, card: { number_end: null, settings: card } };
      state.accounts = [...state.accounts, made as Account];
      return Response.json(made, { status: 201 });
    }
    if (place === 'cards' && action === undefined) {
      state.accounts = state.accounts.map((one) =>
        one.id === id
          ? { ...one, card: { number_end: null, settings: body as CardSettings } }
          : one,
      );
      return Response.json(state.accounts.find((one) => one.id === id));
    }
    if (place === 'transactions' && method === 'POST') {
      return Response.json({ ...tx('new', 0), ...(body as NewTransaction) }, { status: 201 });
    }
    return new Response(null, { status: 204 });
  });
  return { api: new Api('', fetchFn), state, writes };
}

async function show(
  path: '/' | '/accounts' | '/card',
  change: Partial<State> = {},
  address: string = '',
) {
  const made = server(change);
  go(path, { replace: true, query: address });
  render(App, { api: made.api, today: new Date(2026, 11, 18) });
  await screen.findByRole('heading', { level: 1 });
  return made;
}
const card = (change: Partial<State> = {}, id = 'gold') => show('/card', change, cardQuery(id));

const button = (name: string | RegExp) => screen.findByRole('button', { name });
const press = async (name: string | RegExp) => fireEvent.click(await button(name));
const dialog = async () => within(await screen.findByRole('dialog'));
const closed = () => waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());

beforeEach(() => {
  localStorage.clear();
  setHideAmounts(false);
  setLocale('en');
});

describe('the cards among the accounts', () => {
  it('has them apart, with what is owed and the statement to pay', async () => {
    await show('/accounts');
    const link = await screen.findByRole('link', { name: /Gold card/ });
    expect(link).toHaveAttribute('href', '/card?id=gold');
    await waitFor(() => expect(link).toHaveTextContent('December: €114.35 due 20 Dec'));
    expect(link).toHaveTextContent('•••• 4021');
    expect(link).toHaveTextContent('−€170.85');
    expect(link).toHaveTextContent('owed');

    await fireEvent.click(link);
    expect(current()).toBe('card');
    expect(query('id')).toBe('gold');
    await screen.findByRole('heading', { name: 'December statement' });
  });

  it('says when a card is no longer read, and the days it misses', async () => {
    const gaps = [{ from: '2026-11-20', to: '2026-11-25', reason: 'consent_lapsed' as const }];
    await show('/accounts', { accounts: [MAIN, { ...GOLD, shared: false, gaps }] });
    const link = await screen.findByRole('link', { name: /Gold card/ });
    expect(link).toHaveTextContent('No longer shared');
    expect(link).toHaveTextContent('No data: 20–25 Nov.');
    await fireEvent.click(link);
    expect(await screen.findByText('No data: 20–25 Nov.')).toBeInTheDocument();
    expect(screen.getByText(/NO LONGER SHARED/)).toBeInTheDocument();
  });

  it('adds one by hand, once it has its days', async () => {
    const { writes } = await show('/accounts');
    await press('Add a card');
    const form = await dialog();
    await fireEvent.input(form.getByLabelText('Name'), { target: { value: 'Store card' } });
    await fireEvent.click(form.getByRole('button', { name: 'Add card' }));
    expect(form.getAllByText('Choose a day.')).toHaveLength(2);
    expect(writes).toEqual([]);

    await fireEvent.change(form.getByLabelText('Closes on day'), { target: { value: '4' } });
    await fireEvent.change(form.getByLabelText('Due on day'), { target: { value: '20' } });
    await fireEvent.input(form.getByLabelText(/^How much do you owe/), {
      target: { value: '86.00' },
    });
    await fireEvent.click(form.getByRole('radio', { name: /Each statement as one line/ }));
    await fireEvent.click(form.getByRole('button', { name: 'Add card' }));
    await closed();
    expect(writes).toHaveLength(1);
    expect(writes[0]).toMatchObject({
      method: 'POST',
      path: '/api/accounts',
      body: {
        name: 'Store card',
        kind: 'credit_card',
        // What is owed is below zero, whatever was typed.
        balance_minor: -8_600,
        card: {
          credit_limit_minor: null,
          closing_day: 4,
          due_day: 20,
          pays_from: null,
          entry: 'statements',
        },
      },
    });
  });
});

describe('a card and its statement', () => {
  it('shows what is owed, the limit and the last closed statement', async () => {
    await card({
      detail: {
        lines: [
          { ...line('Florist', '2026-12-04', -2_200), booked_on: '2026-12-06' },
          line('Shoe shop', '2026-11-20', 1_500),
        ],
      },
    });
    expect(await screen.findByText('€2,000.00')).toBeInTheDocument();
    expect(screen.getByText('€1,829.15')).toBeInTheDocument();
    await screen.findByRole('heading', { name: 'December statement' });
    expect(screen.getByText('December’s statement closed.')).toBeInTheDocument();
    expect(screen.getByText('Due 20 Dec')).toBeInTheDocument();
    expect(screen.getByText(/bought Friday, 4 Dec · booked Sunday, 6 Dec/)).toBeInTheDocument();
    expect(screen.getByText('Refund · lowers spending')).toBeInTheDocument();
    // The other one is a step away, and its address says so.
    await press(/January statement/);
    expect(location.search).toBe('?id=gold&statement=2027-01-01');
    expect(await screen.findByRole('heading', { name: 'Open statement' })).toBeInTheDocument();
  });

  it('says that what was not paid rolls over', async () => {
    const partly: Statement = {
      ...DUE,
      due_on: '2026-12-14',
      status: 'partly_paid',
      paid_minor: 10_000,
      left_minor: 1_435,
      rolls_over: true,
    };
    await card({
      statements: [OPEN, partly],
      detail: { payments: [line('Payment', '2026-12-12', 10_000)] },
    });
    expect(
      await screen.findByText('December’s card statement was not paid in full:'),
    ).toBeInTheDocument();
    expect(screen.getByText('Partly paid')).toBeInTheDocument();
    expect(screen.getByText('Statement payment · counts nowhere')).toBeInTheDocument();
  });

  it('says nothing is asked once it is paid, and shows the open one', async () => {
    await card({ statements: [OPEN, { ...DUE, status: 'paid', left_minor: 0 }] });
    await screen.findByRole('heading', { name: 'January statement' });
    expect(screen.queryByText(/statement closed/)).not.toBeInTheDocument();
    expect(screen.getByText('Paid')).toBeInTheDocument();
  });

  it('finds the payment among what came in', async () => {
    const { writes } = await card({
      statements: [OPEN, { ...DUE, due_on: '2026-12-14', status: 'overdue' }],
      transactions: [
        tx('Payment received', 11_435),
        tx('A purchase', -900),
        tx('Before it closed', 11_435, { booked_on: '2026-12-01' }),
        tx('Elsewhere', 11_435, { account_id: 'main' }),
      ],
    });
    await screen.findByText('December’s statement is overdue.');
    await press('Find the payment');
    const sheet = await dialog();
    expect(sheet.queryByText('A purchase')).not.toBeInTheDocument();
    expect(sheet.queryByText('Before it closed')).not.toBeInTheDocument();
    expect(sheet.queryByText('Elsewhere')).not.toBeInTheDocument();
    await fireEvent.click(sheet.getByRole('button', { name: /Payment received/ }));
    await closed();
    expect(writes).toHaveLength(1);
    expect(writes[0]?.path).toBe('/api/transactions/Payment%20received/flow');
    expect(writes[0]?.body).toMatchObject({ flow: 'transfer' });
  });

  it('writes the payment of a card kept by hand', async () => {
    const { writes } = await card({ accounts: [MAIN, STORE] }, 'store');
    await press('I paid it from an account Rahvo doesn’t see');
    const form = await dialog();
    expect(form.getByLabelText('Amount')).toHaveValue('114.35');
    await fireEvent.click(form.getByRole('button', { name: 'Add transaction' }));
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]?.body).toMatchObject({
      account_id: 'store',
      amount_minor: 11_435,
      flow: 'transfer',
    });
  });

  it('asks for the days of a card that has none', async () => {
    const card_ = { number_end: '4021', settings: { ...SETTINGS, closing_day: null } };
    const { writes } = await card({ accounts: [MAIN, { ...GOLD, card: card_ }], statements: [] });
    await screen.findByText('When does it close?');
    await press('Set the days');
    const form = await dialog();
    await fireEvent.change(form.getByLabelText('Closes on day'), { target: { value: '7' } });
    await fireEvent.click(form.getByRole('button', { name: /^Save/ }));
    await closed();
    expect(writes).toEqual([
      { method: 'PUT', path: '/api/cards/gold', body: { ...SETTINGS, closing_day: 7 } },
    ]);
  });

  it('says when there is no such card', async () => {
    await card({}, 'nope');
    expect(await screen.findByText('There is no such card.')).toBeInTheDocument();
  });
});

describe('moving a closing date', () => {
  it('shows what changes, moves it and undoes it', async () => {
    const { writes } = await card({ detail: { bank_total_minor: 12_675 } });
    await screen.findByText(/The bank says €126.75: Rahvo is €12.40 off./);
    await press('See what’s different');
    const sheet = await dialog();
    const day = sheet.getByLabelText('This time it closed on');
    expect(day).toHaveValue('2026-12-04');

    await fireEvent.input(day, { target: { value: '2027-01-15' } });
    await waitFor(() => expect(sheet.getByRole('button', { name: 'Move it' })).toBeDisabled());

    await fireEvent.input(day, { target: { value: '2026-12-05' } });
    expect(await sheet.findByText(/Bakery · 5 Dec/)).toBeInTheDocument();
    expect(sheet.getByText('Off from the bank (€126.75)')).toBeInTheDocument();
    await fireEvent.click(sheet.getByRole('button', { name: 'Move it' }));
    await closed();
    const path = '/api/cards/gold/closings/2026-12-01';
    expect(writes).toEqual([{ method: 'PUT', path, body: { closes_on: '2026-12-05' } }]);

    await press('Undo');
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes[1]).toEqual({ method: 'PUT', path, body: { closes_on: '2026-12-04' } });
  });
});

describe('the card in the month', () => {
  const withCard = (statement: Statement) => {
    const month = december();
    const cards = [{ account_id: 'gold', name: 'Gold card', statement }];
    return { month: { ...month, signals: { ...month.signals, cards } } };
  };

  it('says what is owed already counted, and goes to the card', async () => {
    await show('/', withCard(DUE));
    expect(await screen.findByText('The card is already counted.')).toBeInTheDocument();
    const link = screen.getByRole('link', { name: 'See the card' });
    await fireEvent.click(link);
    expect(location.pathname + location.search).toBe('/card?id=gold');
  });

  it('warns about an overdue statement', async () => {
    await show('/', withCard({ ...DUE, status: 'overdue', due_on: '2026-12-14' }));
    expect(await screen.findByText('December’s card statement is overdue.')).toBeInTheDocument();
    expect(screen.getByText(/€114.35 on Gold card was due on 14 Dec/)).toBeInTheDocument();
  });
});

describe('the limit in cells', () => {
  const used = (owed: number, limit: number) =>
    limitCells(owed, limit).split('var(--ink)').length - 1;

  it('fills what is owed, never more than all of it', () => {
    expect(used(50_000, 200_000)).toBe(10);
    expect(used(300_000, 200_000)).toBe(40);
    expect(used(-5_000, 200_000)).toBe(0);
  });
});

import { NOTHING_AHEAD } from '../plan/fixture';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../../App.svelte';
import {
  Api,
  type Account,
  type CardOwed,
  type CardSettings,
  type CardView,
  type InstalmentPlan,
  type InstalmentPlans,
  type Me,
  type NewInstalments,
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
  email_confirmation: null,
};

const SETTINGS: CardSettings = {
  credit_limit_minor: 200_000,
  closing_day: 4,
  due_day: 20,
  pays_from: 'main',
  entry: 'purchases',
  payer_signal_pct: 20,
  total_signal_pct: 20,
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
  card: { number_end: '4021', bank_limit_minor: null, settings: SETTINGS },
};
const STORE: Account = {
  ...GOLD,
  id: 'store',
  name: 'Store card',
  by_hand: true,
  connection_id: null,
  card: {
    number_end: null,
    bank_limit_minor: null,
    settings: { ...SETTINGS, credit_limit_minor: null },
  },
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
  instalments: 0,
  instalments_minor: 0,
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
  instalment: null,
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

/** €600.00 on 2 October in 6: two billed, one on the open statement. */
const LAPTOP: InstalmentPlan = {
  id: 'plan',
  account_id: 'gold',
  transaction_id: 'Laptop',
  name: 'Laptop',
  bought_on: '2026-10-02',
  purchase_minor: 60_000,
  total_minor: 60_000,
  interest: null,
  instalments: ['2026-11', '2026-12', '2027-01', '2027-02', '2027-03', '2027-04'].map(
    (month, i) => ({
      number: i + 1,
      month: `${month}-01`,
      on: `${month}-04`,
      amount_minor: 10_000,
      state: i < 2 ? 'billed' : i === 2 ? 'open' : 'to_come',
      transaction_id: null,
      capital_minor: 10_000,
      by_hand: false,
      charges: null,
    }),
  ),
  ended: null,
  made_on: '2026-10-03',
};

/** €730.00 in 3 at 9.9% and 4% of tax: the bank's lines of the first are found. */
const SOFA: InstalmentPlan = {
  ...LAPTOP,
  id: 'sofa',
  transaction_id: 'Sofa',
  name: 'Sofa',
  purchase_minor: 73_000,
  total_minor: 74_255,
  interest: { rate_millipct: 9_900, tax_millipct: 4_000 },
  instalments: [
    { month: '2026-12', capital: 24_126, interest: 602, tax: 24, found: true },
    { month: '2027-01', capital: 24_333, interest: 403, tax: 16, found: false },
    { month: '2027-02', capital: 24_541, interest: 202, tax: 8, found: false },
  ].map(({ month, capital, interest, tax, found }, i) => ({
    number: i + 1,
    month: `${month}-01`,
    on: `${month}-04`,
    amount_minor: capital + interest + tax,
    state: (['billed', 'open', 'to_come'] as const)[i] ?? 'to_come',
    transaction_id: null,
    capital_minor: capital,
    by_hand: false,
    charges: {
      interest: { amount_minor: interest, transaction_id: found ? 'juros' : null, by_hand: false },
      tax: { amount_minor: tax, transaction_id: found ? 'selo' : null, by_hand: false },
    },
  })),
};

interface State {
  accounts: Account[];
  transactions: Transaction[];
  statements: Statement[];
  detail: Partial<StatementDetail>;
  month: Month;
  plans: InstalmentPlan[];
  owed: CardOwed | null;
}

/** A server in memory with the card's statements as they are given. */
function server(change: Partial<State> = {}) {
  const state: State = {
    accounts: [MAIN, GOLD],
    transactions: [],
    statements: [OPEN, DUE],
    detail: {},
    month: december(),
    plans: [],
    owed: null,
    ...change,
  };
  const writes: { method: string; path: string; body?: unknown }[] = [];
  const fetchFn = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const { pathname, searchParams } = new URL(String(input), 'http://localhost');
    const method = init?.method ?? 'GET';
    const body: unknown = init?.body ? JSON.parse(String(init.body)) : undefined;
    const today = searchParams.get('today');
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
    if (place === 'instalments' && id === 'preview') {
      const { count, total_minor, interest } = body as NewInstalments;
      const { instalments } = SOFA;
      if (interest)
        return Response.json({ first_statements: [], instalments, total_minor: 74_255 });
      const each = (total_minor ?? 60_000) / count;
      const months = Array.from({ length: count }, (_, i) => LAPTOP.instalments[i % 6]);
      return Response.json({
        first_statements: [
          { month: '2026-11-01', closes_on: '2026-11-04' },
          { month: '2026-12-01', closes_on: '2026-12-04' },
        ],
        instalments: months.map((one, i) => ({ ...one, number: i + 1, amount_minor: each })),
        total_minor: total_minor ?? 60_000,
      });
    }
    if (method === 'GET') {
      if (action === 'transfer')
        return Response.json({
          confidence_pct: 95,
          reasons: [
            { why: 'same_amount', pct: 40 },
            { why: 'pays_card', pct: 20 },
            { why: 'statement_total', pct: 20 },
          ],
          statement: { account_id: 'gold', month: '2026-12-01', total_minor: 11_435 },
        });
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
        return Response.json(
          cards.map((card) => ({ account_id: card.id, statement, owed: state.owed })),
        );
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
        const view = {
          account_id: id,
          owed: state.owed,
          shown: shown ?? null,
          statements: state.statements,
          instalments: state.plans.filter(({ account_id }) => account_id === id),
        };
        return Response.json(view satisfies CardView);
      }
      if (place === 'plan-items' && id === 'outlook') return Response.json(NOTHING_AHEAD);
      if (place === 'instalments')
        return Response.json({ plans: state.plans, declined: [] } satisfies InstalmentPlans);
      return Response.json([]);
    }
    writes.push({ method, path: pathname, body });
    if (place === 'instalments') {
      expect(method === 'DELETE' || today === TODAY).toBe(true);
      if (method === 'POST') {
        state.plans = [LAPTOP];
        return Response.json(LAPTOP, { status: 201 });
      }
      if (!action) state.plans = [];
      return new Response(null, { status: 204 });
    }
    if (place === 'accounts') {
      const { name, card } = body as NewAccount;
      const kept = { number_end: null, bank_limit_minor: null, settings: card };
      const made = { ...STORE, id: 'new', name, card: kept };
      state.accounts = [...state.accounts, made as Account];
      return Response.json(made, { status: 201 });
    }
    if (place === 'cards' && action === undefined) {
      state.accounts = state.accounts.map((one) =>
        one.id === id
          ? {
              ...one,
              card: {
                number_end: null,
                bank_limit_minor: one.card?.bank_limit_minor ?? null,
                settings: body as CardSettings,
              },
            }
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

  /** The bank counts only what it billed, and gives a limit of €20.00. */
  const BLUE: Partial<State> = {
    accounts: [
      MAIN,
      {
        ...GOLD,
        balance_minor: 0,
        card: {
          number_end: '4021',
          bank_limit_minor: 2_000,
          settings: { ...SETTINGS, credit_limit_minor: null },
        },
      },
    ],
    statements: [OPEN, { ...DUE, status: 'paid', left_minor: 0 }],
    plans: [LAPTOP],
    owed: { total_minor: 40_000, closed_minor: 0, open_minor: 10_000, to_come_minor: 30_000 },
  };

  it('counts the instalments to come that the bank leaves out', async () => {
    await card(BLUE);
    const open = await screen.findByText('Open statement so far · closes 4 Jan');
    expect(open.nextElementSibling).toHaveTextContent('€100.00');
    const later = screen.getByText('3 instalments after that · until April');
    expect(later.nextElementSibling).toHaveTextContent('€300.00');
    expect(screen.getByText(/The bank says €0.00: it leaves some of that out/)).toBeInTheDocument();
    expect(screen.getByText(/That is more than the limit/)).toBeInTheDocument();
    expect(screen.queryByText('On no statement here')).not.toBeInTheDocument();
  });

  it('says so among the accounts too', async () => {
    await show('/accounts', BLUE);
    const link = await screen.findByRole('link', { name: /Gold card/ });
    await waitFor(() => expect(link).toHaveTextContent('−€400.00'));
  });

  it('says that the interest to come is not in what is owed', async () => {
    const owed = {
      total_minor: 49_293,
      closed_minor: 0,
      open_minor: 24_752,
      to_come_minor: 24_541,
    };
    await card({ ...BLUE, plans: [SOFA], owed });
    const later = await screen.findByText(
      '1 instalment after that · February, without the interest to come',
    );
    expect(later.nextElementSibling).toHaveTextContent('€245.41');
    expect(screen.queryByText('On no statement here')).not.toBeInTheDocument();
  });

  it('says what the balance knows of and no statement has', async () => {
    const owed = { total_minor: 17_085, closed_minor: 11_435, open_minor: 5_000, to_come_minor: 0 };
    await card({ owed });
    const due = await screen.findByText('December statement · due 20 Dec');
    expect(due.nextElementSibling).toHaveTextContent('€114.35');
    const rest = screen.getByText('On no statement here');
    expect(rest.nextElementSibling).toHaveTextContent('€6.50');
    expect(screen.getByText(/What you owe now, from the bank\./)).toBeInTheDocument();
  });

  it('takes a limit over the bank’s, and goes back to it', async () => {
    const { writes } = await card(BLUE);
    await press('Card settings');
    let form = await dialog();
    expect(form.getByText(/^The bank says €20.00\./)).toBeInTheDocument();
    const typed = form.getByLabelText('Limit · optional');
    expect(typed).toHaveValue('');
    await fireEvent.input(typed, { target: { value: '1500' } });
    await fireEvent.click(form.getByRole('button', { name: /^Save/ }));
    await closed();
    expect(await screen.findByText('€1,500.00')).toBeInTheDocument();
    expect(screen.getByText('€1,100.00')).toBeInTheDocument();

    await press('Card settings');
    form = await dialog();
    await fireEvent.click(form.getByRole('button', { name: 'Use the bank’s limit' }));
    await fireEvent.click(form.getByRole('button', { name: /^Save/ }));
    await closed();
    expect(await screen.findByText('€20.00')).toBeInTheDocument();
    const limits = writes.map(({ body }) => (body as CardSettings).credit_limit_minor);
    expect(limits).toEqual([150_000, null]);
  });

  it('points to the instalments in progress and the past statements', async () => {
    await card(BLUE);
    await press('Instalments in progress · 1');
    expect(screen.getByRole('heading', { name: 'Instalments' })).toHaveFocus();
    await press('Past statements · 1');
    expect(screen.getByRole('heading', { name: 'Past statements' })).toHaveFocus();
  });

  it('says where to split a purchase when nothing is in instalments', async () => {
    await card();
    expect(await screen.findByText(/^Bought something in instalments\?/)).toBeInTheDocument();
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
    const card_ = {
      number_end: '4021',
      bank_limit_minor: null,
      settings: { ...SETTINGS, closing_day: null },
    };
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

describe('purchases in instalments', () => {
  const billed = {
    ...line('Laptop', '2026-12-04', -10_000),
    booked_on: '2026-10-02',
    instalment: { plan_id: 'plan', number: 2, count: 6 },
  };

  it('splits a purchase booked whole, and undoes it', async () => {
    const { writes } = await card({ detail: { lines: [line('Laptop', '2026-12-02', -60_000)] } });
    await press('Split a purchase in instalments');
    await fireEvent.click((await dialog()).getByRole('button', { name: /Laptop/ }));
    const form = await dialog();
    expect(form.getByRole('heading', { name: 'Laptop' })).toBeInTheDocument();
    await fireEvent.click(form.getByRole('button', { name: 'Split in instalments' }));
    expect(form.getByText('From 2 to 99.')).toBeInTheDocument();

    await fireEvent.input(form.getByLabelText('In how many?'), { target: { value: '6' } });
    expect(await form.findByText('6 instalments, Nov – Apr')).toBeInTheDocument();
    expect(form.getByText('€100.00')).toBeInTheDocument();
    await fireEvent.change(form.getByLabelText('First on the statement of'), {
      target: { value: '2026-12-01' },
    });
    const total = form.getByLabelText(/^What you’ll pay in the end/);
    await fireEvent.input(total, { target: { value: '500' } });
    await fireEvent.click(form.getByRole('button', { name: 'Split in 6' }));
    expect(form.getByText('At least what it cost: 600.00.')).toBeInTheDocument();
    await fireEvent.input(total, { target: { value: '630' } });
    await fireEvent.click(form.getByRole('button', { name: 'Split in 6' }));

    // It goes on to the plan it made.
    const plan = await dialog();
    expect(await plan.findByText('You · split on 3 Oct')).toBeInTheDocument();
    const body = {
      transaction_id: 'Laptop',
      count: 6,
      first_statement: '2026-12-01',
      total_minor: 63_000,
      interest: null,
    };
    expect(writes).toEqual([{ method: 'POST', path: '/api/instalments', body }]);
    await press('Undo');
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes[1]).toMatchObject({ method: 'DELETE', path: '/api/instalments/plan' });
  });

  it('says on the statement where each instalment came from', async () => {
    const statement = { ...DUE, instalments: 1, instalments_minor: 10_000 };
    await card({ plans: [LAPTOP], statements: [OPEN, statement], detail: { lines: [billed] } });
    expect(await screen.findByText('Instalments billed · 1')).toBeInTheDocument();
    expect(screen.getByText('On the closing day · 4 Dec')).toBeInTheDocument();
    const row = await button(/Instalment 2 of 6 · bought 2 Oct · Fixed/);
    expect(row).toHaveTextContent('−€100.00');
    await fireEvent.click(row);
    expect((await dialog()).getByText('3 to come · €300.00')).toBeInTheDocument();
  });

  it('counts the instalments of the other statements', async () => {
    const november = { ...DUE, month: '2026-11-01', instalments: 2 };
    const october = { ...DUE, month: '2026-10-01', purchases: 0, instalments: 1 };
    await card({ statements: [OPEN, DUE, november, october] });
    expect(await button(/^November statement/)).toHaveTextContent('2 purchases · 2 instalments');
    expect(await button(/^October statement/)).toHaveTextContent(/ · 1 instalment /);
    expect(await button(/^October statement/)).not.toHaveTextContent('purchase');
  });

  it('lists its plans, and ends one on a statement', async () => {
    const { writes } = await card({ plans: [LAPTOP] });
    const row = await button(/€600.00 in 6 · 2 billed · split by you/);
    expect(row).toHaveTextContent('€300.00');
    await fireEvent.click(row);
    await fireEvent.click(
      (await dialog()).getByRole('button', { name: /^Paid off early: the rest/ }),
    );
    const form = await dialog();
    const on = form.getByLabelText('On the statement of');
    // The open one, and none that was billed before the last one.
    expect(on).toHaveValue('2027-01-01');
    expect(within(on).queryByRole('option', { name: 'November' })).not.toBeInTheDocument();
    await fireEvent.click(form.getByRole('button', { name: 'End it' }));
    const path = '/api/instalments/plan/end';
    const body = { month: '2027-01-01', why: 'paid_off' };
    await waitFor(() => expect(writes).toEqual([{ method: 'PUT', path, body }]));
  });

  it('undoes a split, and makes it again as it was', async () => {
    const { writes } = await card({ plans: [LAPTOP] });
    await fireEvent.click(await button(/€600.00 in 6/));
    await fireEvent.click((await dialog()).getByRole('button', { name: 'Undo the split' }));
    await closed();
    await press('Undo');
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes[1]?.body).toEqual({
      transaction_id: 'Laptop',
      count: 6,
      first_statement: '2026-11-01',
      total_minor: 60_000,
      interest: null,
    });
  });

  it('splits one in fixed payments with interest inside', async () => {
    const { writes } = await card({ detail: { lines: [line('Sofa', '2026-12-02', -73_000)] } });
    await press('Split a purchase in instalments');
    await fireEvent.click((await dialog()).getByRole('button', { name: /Sofa/ }));
    const form = await dialog();
    const type = (label: string, value: string) =>
      fireEvent.input(form.getByLabelText(label), { target: { value } });
    await type('In how many?', '3');
    await fireEvent.click(form.getByLabelText('Fixed payment with interest'));
    expect(form.queryByLabelText(/^What you’ll pay in the end/)).not.toBeInTheDocument();
    await type('Tax on the interest, %', '400');
    await fireEvent.click(form.getByRole('button', { name: 'Split in 3' }));
    expect(form.getByText('Above 0 and up to 1000, like 9.9.')).toBeInTheDocument();
    expect(form.getByText('From 0 to 100, like 4.')).toBeInTheDocument();
    await type('Interest a year, % (TAN)', '9,9 %');
    await type('Tax on the interest, %', '4');
    expect(await form.findByText('3 instalments, Dec – Feb')).toBeInTheDocument();
    expect(form.getByText('€247.52')).toBeInTheDocument();
    expect(form.getByText('€12.55')).toBeInTheDocument();
    await fireEvent.click(form.getByRole('button', { name: 'Split in 3' }));
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]?.body).toEqual({
      transaction_id: 'Sofa',
      count: 3,
      first_statement: null,
      total_minor: null,
      interest: { rate_millipct: 9_900, tax_millipct: 4_000 },
    });
  });

  it('says what a fixed payment is made of, and corrects one', async () => {
    const fee = { ...line('Encargos', '2026-12-04', -750), id: 'fee' };
    const { writes } = await card({ plans: [SOFA], detail: { lines: [fee] } });
    await fireEvent.click(await button(/€742.55 in 3/));
    const plan = await dialog();
    expect(plan.getByText('9.9% a year + 4% tax on it')).toBeInTheDocument();
    const first = plan.getByRole('button', { name: /^Instalment 1 of 3/ });
    expect(first).toHaveTextContent(
      '€241.26 of the purchase · €6.26 interest and tax · from the bank’s lines',
    );
    expect(plan.getByRole('button', { name: /^Instalment 2 of 3/ })).toHaveTextContent(
      '€243.33 of the purchase · €4.19 interest and tax · worked out',
    );
    await fireEvent.click(first);

    const form = await dialog();
    const capital = form.getByLabelText('How much of the purchase it pays');
    expect(capital).toHaveValue('241.26');
    const interest = form.getByLabelText('Its interest, on the bank’s lines');
    expect(within(interest).getByRole('option', { name: /^Found by Rahvo/ })).toHaveTextContent(
      '€6.02',
    );
    await waitFor(() =>
      expect(within(interest).getByRole('option', { name: /^Encargos/ })).toBeInTheDocument(),
    );
    // Left as it was, the capital goes on being worked out.
    await fireEvent.change(interest, { target: { value: 'fee' } });
    await fireEvent.click(form.getByRole('button', { name: 'Save' }));
    const path = '/api/instalments/sofa/1';
    const chosen = {
      capital_minor: null,
      interest_transaction_id: 'fee',
      tax_transaction_id: null,
    };
    await waitFor(() => expect(writes).toEqual([{ method: 'PUT', path, body: chosen }]));
    await press('Undo');
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes[1]?.body).toEqual({ ...chosen, interest_transaction_id: null });
  });

  it('corrects the capital of an instalment, also of equal parts', async () => {
    const { writes } = await card({ plans: [LAPTOP] });
    await fireEvent.click(await button(/€600.00 in 6/));
    await fireEvent.click((await dialog()).getByRole('button', { name: /^Instalment 4 of 6/ }));
    const form = await dialog();
    expect(form.queryByLabelText('The tax on that interest')).not.toBeInTheDocument();
    const capital = form.getByLabelText('How much of the purchase it pays');
    await fireEvent.input(capital, { target: { value: 'ten' } });
    await fireEvent.click(form.getByRole('button', { name: 'Save' }));
    expect(form.getByText('An amount, like 241.26.')).toBeInTheDocument();
    await fireEvent.input(capital, { target: { value: '110' } });
    await fireEvent.click(form.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]).toMatchObject({
      path: '/api/instalments/plan/4',
      body: { capital_minor: 11_000 },
    });
  });

  it('keeps what was corrected when undoing a split is taken back', async () => {
    const instalments = SOFA.instalments.map((one, i) =>
      i === 0 ? { ...one, by_hand: true, capital_minor: 24_000 } : one,
    );
    const { writes } = await card({ plans: [{ ...SOFA, instalments }] });
    await fireEvent.click(await button(/in 3/));
    await fireEvent.click((await dialog()).getByRole('button', { name: 'Undo the split' }));
    await closed();
    await press('Undo');
    await waitFor(() => expect(writes).toHaveLength(3));
    expect(writes[1]?.body).toMatchObject({ total_minor: null, interest: SOFA.interest });
    // The server of these tests always makes the same plan.
    expect(writes[2]).toMatchObject({
      path: '/api/instalments/plan/1',
      body: { capital_minor: 24_000, interest_transaction_id: null },
    });
  });

  it('says on the statement how much interest an instalment has', async () => {
    const one = { ...line('Sofa', '2026-12-04', -24_752), booked_on: '2026-12-02' };
    const billedSofa = { ...one, instalment: { plan_id: 'sofa', number: 1, count: 3 } };
    await card({ plans: [SOFA], detail: { lines: [billedSofa] } });
    expect(
      await button(/Instalment 1 of 3 · €6.26 interest and tax · bought 2 Oct/),
    ).toBeInTheDocument();
  });

  it('says on the Fixed line what this month has, and what the next one has already', async () => {
    const month = december();
    await show('/', {
      month: {
        ...month,
        instalments: [
          {
            plan_id: 'plan',
            transaction_id: 'Laptop',
            name: 'Laptop',
            account: 'Gold card',
            number: 3,
            month: '2027-01-01',
            on: '2027-01-04',
            amount_minor: 10_000,
            states: LAPTOP.instalments.map(({ state }) => state),
          },
        ],
        committed_next: { count: 2, amount_minor: 14_000 },
      },
    });
    const fixed = await button(/^Fixed/);
    expect(fixed).toHaveTextContent('1 card instalment');
    await fireEvent.click(fixed);
    expect(
      await screen.findByText('Card instalment 3 of 6 · January’s statement'),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/^Already committed next month: €140.00 in 2 card instalments\./),
    ).toBeInTheDocument();
  });

  it('says why a payment was matched to the statement', async () => {
    const transfer = {
      account_id: 'main',
      transaction_id: 'out',
      booked_on: '2026-12-10',
      auto: true,
      in_transit: false,
      confidence_pct: 95,
      rule_id: null,
    };
    const paid = tx('Payment received', 11_435, { flow: 'transfer', transfer });
    await card({
      transactions: [paid],
      detail: { payments: [line('Payment received', '2026-12-10', 11_435)] },
    });
    await fireEvent.click(await button(/^Payment received/));
    const detail = await dialog();
    expect(await detail.findByText('Equals December’s statement')).toBeInTheDocument();
    expect(detail.getByText('From the account that pays the card')).toBeInTheDocument();
    expect(detail.getByText('Score').nextElementSibling).toHaveTextContent('95%');
    expect(detail.getByRole('button', { name: 'Not a card payment' })).toBeInTheDocument();
  });

  it('takes what each sign of a payment counts, up to 100', async () => {
    const { writes } = await card();
    await press('Card settings');
    const form = await dialog();
    const total = form.getByLabelText('Equals a statement’s total');
    expect(total).toHaveValue('20');
    await fireEvent.input(total, { target: { value: '120' } });
    await fireEvent.click(form.getByRole('button', { name: /^Save/ }));
    expect(form.getByText('From 0 to 100.')).toBeInTheDocument();
    await fireEvent.input(total, { target: { value: '35' } });
    await fireEvent.click(form.getByRole('button', { name: /^Save/ }));
    await closed();
    expect(writes[0]?.body).toEqual({ ...SETTINGS, total_signal_pct: 35 });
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

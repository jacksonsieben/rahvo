/* Rules, suggestions, the groups of Review, several at once and what is unplanned. */
import { NOTHING_AHEAD } from '../plan/fixture';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../../App.svelte';
import {
  Api,
  type Account,
  type Categorised,
  type Category,
  type CategoryQuestion,
  type CategoryRule,
  type CategoryRulePreview,
  type Me,
  type ReviewTransaction,
  type Rule,
  type RuleConditions,
  type Transaction,
} from '../../lib/api/client';
import { setLocale } from '../../lib/i18n/index.svelte';
import { setHideAmounts } from '../../lib/prefs.svelte';
import { go, type Path } from '../../lib/router.svelte';
import { december, TODAY, transaction } from '../month/fixture';

const ALEX: Me = {
  id: '00000000-0000-4000-8000-000000000001',
  name: 'Alex Doe',
  email: 'alex@example.com',
  initials: 'AD',
  is_admin: false,
  signed_in_with: null,
  email_confirmation: null,
};

const BANK: Account = {
  id: 'bank',
  name: 'Everyday',
  kind: 'checking',
  currency: 'EUR',
  by_hand: false,
  connection_id: 'connection',
  tracked: true,
  shared: true,
  gaps: [],
  iban: null,
  balance_minor: 5000,
  transactions: 1,
  last_booked_on: '2026-12-16',
  pending: 0,
  history_start: null,
  balance_off_minor: null,
  investment: null,
  card: null,
};

const category = (id: string, name: string, rest: Partial<Category> = {}): Category => ({
  id,
  built_in: true,
  name,
  kind: 'expense',
  parent: null,
  mark: 'square',
  hidden: false,
  archived_at: null,
  merged_into: null,
  transactions: 0,
  rules: 0,
  in_use: true,
  plan_item_id: null,
  ...rest,
});

const CATEGORIES = [
  category('groceries', 'Groceries', { transactions: 12, rules: 1 }),
  category('leisure', 'Leisure'),
  category('travel', 'Travel', { parent: 'leisure' }),
  category('transport', 'Transport', { rules: 2 }),
  category('old', 'Gym', { built_in: false, archived_at: '2026-11-01T10:00:00Z', rules: 1 }),
  category('salary', 'Salary', { kind: 'income' }),
];

const ANY: RuleConditions = {
  payee: null,
  description: null,
  counterparty_iban: null,
  account_id: null,
  side: null,
  amount: null,
  days: null,
};
const payee = (name: string): RuleConditions => ({ ...ANY, payee: name });

function rule(id: string, when: RuleConditions, set: string, rest: Partial<CategoryRule> = {}) {
  const made: CategoryRule = {
    id,
    when,
    category: set,
    transactions: 0,
    closed_transactions: 0,
    overtaken: 0,
    ...rest,
  };
  return made;
}

const RULES = [
  rule('rides', payee('City Rides'), 'transport', { transactions: 40, closed_transactions: 25 }),
  rule('late', { ...ANY, description: 'city' }, 'leisure', { overtaken: 40 }),
  rule('gym', payee('Gym'), 'old', { transactions: 3 }),
];

const FLOW_RULE: Rule = {
  id: 'flow',
  account_id: 'bank',
  way: 'out',
  counterparty_iban: null,
  description: 'top-up',
  to_account_id: null,
  transfers: 0,
};

function tx(id: string, name: string, amount_minor: number, rest: Partial<Transaction> = {}) {
  const made: Transaction = {
    id,
    account_id: 'bank',
    manual: false,
    deleted: false,
    main_income: false,
    booked_on: '2026-12-16',
    amount_minor,
    currency: 'EUR',
    description: name,
    counterparty_name: name,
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

const TRANSACTIONS = [
  tx('market', 'Market', -4210, {
    category: 'groceries',
    suggestion: {
      category: 'groceries',
      confidence_pct: 95,
      accepted: true,
      reason: 'iban',
      similar: 3,
    },
  }),
  tx('bakery', 'Bakery', -350, {
    suggestion: {
      category: 'groceries',
      confidence_pct: 80,
      accepted: false,
      reason: 'name',
      similar: 2,
    },
  }),
  tx('ride', 'City Rides', -900, { category: 'transport', category_rule_id: 'rides' }),
  tx('trip', 'Train', -3000, { category: 'travel' }),
  tx('kiosk', 'Kiosk', -250),
  tx('pay', 'Acme Ltd', 300000),
];

const side = (id: string, name: string, amount_minor: number, day: string): ReviewTransaction => ({
  id,
  account_id: 'bank',
  booked_on: day,
  amount_minor,
  currency: 'EUR',
  description: name,
  counterparty_name: name,
  counterparty_iban: null,
});

const GROUPS: CategoryQuestion[] = [
  {
    kind: 'expense',
    transactions: [
      side('k3', 'Corner Kiosk', -350, '2026-12-16'),
      side('k2', 'Corner Kiosk', -350, '2026-12-02'),
      side('k1', 'Corner Kiosk', -350, '2026-11-20'),
    ],
    suggestion: null,
    rules: [payee('Corner Kiosk'), { ...ANY, description: 'corner kiosk' }],
  },
  {
    kind: 'expense',
    transactions: [side('bakery', 'Bakery', -350, '2026-12-16')],
    suggestion: {
      category: 'groceries',
      confidence_pct: 80,
      accepted: false,
      reason: 'name',
      similar: 2,
    },
    rules: [payee('Bakery')],
  },
];

interface State {
  rules: CategoryRule[];
  flowRules: Rule[];
  groups: CategoryQuestion[];
  preview: Partial<CategoryRulePreview>;
  /** What the next categorising answers. */
  done: Partial<Categorised>;
  /** The next write answers with this instead. */
  refuse: { status: number; code: string } | null;
}

async function show(path: Path, change: Partial<State> = {}) {
  const state: State = {
    rules: RULES,
    flowRules: [],
    groups: [],
    preview: {},
    done: {},
    refuse: null,
    ...change,
  };
  const month = december({
    unplanned: [
      { ...transaction('shoes', 'Shoe Shop', -5000, '2026-12-12'), category: 'transport' },
      { ...transaction('trip', 'Train', -3000, '2026-12-13'), category: 'travel' },
      { ...transaction('fair', 'Fair', -4000, '2026-12-14'), category: 'leisure' },
      transaction('kiosk', 'Kiosk', -9000, '2026-12-15'),
    ],
  });
  const view = { today: TODAY, currency: 'EUR', month };
  const writes: { method: string; path: string; body?: unknown }[] = [];
  const tried: unknown[] = [];
  const fetchFn = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const { pathname, search, searchParams } = new URL(String(input), 'http://localhost');
    const method = init?.method ?? 'GET';
    const body: unknown = init?.body ? JSON.parse(String(init.body)) : undefined;
    if (pathname === '/api/trading212/values') return Response.json({ refreshed: 0 });
    if (pathname === '/api/category-rules/preview') {
      tried.push(body);
      const nothing = { transactions: 0, moves: [], closed: [], narrows: false };
      return Response.json({ ...nothing, before: view, after: view, ...state.preview });
    }
    if (method === 'GET') {
      if (pathname.endsWith('/category-rules') && pathname !== '/api/category-rules')
        return Response.json([payee('Kiosk'), { ...ANY, description: 'kiosk' }]);
      const wanted = searchParams.get('category');
      const listed = TRANSACTIONS.filter((one) => {
        if (searchParams.get('deleted') === 'true') return false;
        if (wanted === 'none') return one.category === null;
        return !wanted || one.category === wanted || (wanted === 'leisure' && one.id === 'trip');
      });
      const answers: Record<string, unknown> = {
        '/api/me': ALEX,
        '/api/month': view,
        '/api/accounts': [BANK],
        '/api/categories': CATEGORIES,
        '/api/transactions': listed,
        '/api/plan-items/outlook': NOTHING_AHEAD,
        '/api/instalments': { plans: [], declined: [] },
        '/api/category-rules': state.rules,
        '/api/rules': state.flowRules,
        '/api/review/categories': state.groups,
      };
      return Response.json(answers[pathname] ?? []);
    }
    if (state.refuse) {
      const { status, code } = state.refuse;
      state.refuse = null;
      return Response.json({ error: { code, message: code } }, { status });
    }
    writes.push({ method, path: pathname + search, ...(body === undefined ? {} : { body }) });
    if (pathname.endsWith('/category')) {
      return Response.json({ before: [], rule: null, others: 0, ...state.done });
    }
    if (pathname === '/api/category-rules/order') {
      const { ids } = body as { ids: string[] };
      state.rules = ids.flatMap((id) => state.rules.filter((one) => one.id === id));
    } else if (pathname.startsWith('/api/category-rules') && method !== 'DELETE') {
      return Response.json({ id: 'rides', rest_id: 'rest' });
    }
    return new Response(null, { status: 204 });
  });
  go(path, { replace: true });
  render(App, { api: new Api('', fetchFn), today: new Date(2026, 11, 18) });
  await screen.findByRole('heading', { level: 1 });
  return { state, writes, tried };
}

const button = (name: string | RegExp) => screen.findByRole('button', { name });
const press = async (name: string | RegExp) => fireEvent.click(await button(name));
const dialog = () => within(screen.getByRole('dialog'));
const submit = (name: string | RegExp) => fireEvent.click(dialog().getByRole('button', { name }));
const closed = () => waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());

beforeEach(() => {
  localStorage.clear();
  setHideAmounts(false);
  setLocale('en');
});

describe('the category of a transaction', () => {
  it('one only suggested is asked about, and a yes keeps it', async () => {
    const { writes, state } = await show('/transactions');
    state.done = { before: [{ transaction_id: 'bakery', category: null }] };
    expect(await button(/^Bakery/)).toHaveTextContent('Groceries?');
    await press(/^Bakery/);
    expect(dialog().getByText(/^Suggested: same name as 2 earlier payments/)).toHaveTextContent(
      '80% sure',
    );
    expect(dialog().getByText(/^Not sure enough to count yet/)).toBeInTheDocument();
    await submit('Yes, Groceries');
    expect(await screen.findByText('Kept as Groceries, chosen by you.')).toBeInTheDocument();
    await press('Undo');
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes).toEqual([
      {
        method: 'PUT',
        path: '/api/transactions/bakery/category',
        body: { category: 'groceries' },
      },
      {
        method: 'POST',
        path: '/api/transactions/category/undo',
        body: { before: [{ transaction_id: 'bakery', category: null }], rule: null, others: 0 },
      },
    ]);
  });

  it('says whether Rahvo, a rule or the person chose it', async () => {
    await show('/transactions');
    expect(await button(/^Market/)).toHaveTextContent('Groceries auto');
    expect(await button(/^City Rides/)).toHaveTextContent('Transport rule');
    expect(await button(/^Train/)).toHaveTextContent(/Travel Everyday/);
    await press(/^Market/);
    expect(dialog().getByText(/^Suggested and accepted on its own/)).toBeInTheDocument();
    expect(dialog().getByRole('button', { name: 'Right' })).toBeInTheDocument();
    await fireEvent.keyDown(window, { key: 'Escape' });
    await closed();
    await press(/^City Rides/);
    expect(dialog().getByText(/^Rule:/)).toHaveTextContent(
      'Rule: payments to City Rides → Transport. See the rules',
    );
    await fireEvent.keyDown(window, { key: 'Escape' });
    await closed();
    await press(/^Train/);
    expect(dialog().getByText(/^Chosen by you\./)).toBeInTheDocument();
    await fireEvent.keyDown(window, { key: 'Escape' });
    await closed();
    await press(/^Kiosk/);
    expect(dialog().getByText(/^Nothing suggested/)).toBeInTheDocument();
  });

  it('offers a rule with a choice, says what else it changes, and saves both', async () => {
    const { writes, tried } = await show('/transactions', {
      preview: {
        transactions: 4,
        closed: [
          {
            month: '2026-11-01',
            transactions: 3,
            result_before_minor: 0,
            result_after_minor: 0,
          },
        ],
      },
      done: { rule: { id: 'new', was: null }, others: 4 },
    });
    await press(/^Kiosk/);
    await submit('Choose a category');
    expect(dialog().getByText(/^One category per transaction/)).toBeInTheDocument();
    await submit(/^Groceries/);
    const keep = await dialog().findByRole('checkbox');
    expect(keep).toBeChecked();
    expect(keep.closest('label')).toHaveTextContent(
      'From now on, payments to Kiosk are Groceries.',
    );
    expect(
      await dialog().findByText(
        'This also changes 4 other transactions, none chosen by you. 3 of them in a closed month: November.',
      ),
    ).toBeInTheDocument();
    // Nothing is saved until the person says so.
    expect(writes).toEqual([]);

    await submit('Change the condition');
    await fireEvent.change(dialog().getByLabelText('When'), { target: { value: '1' } });
    const text = dialog().getByLabelText('Text');
    expect(text).toHaveValue('kiosk');
    await fireEvent.input(text, { target: { value: 'k' } });
    await submit('Save');
    expect(text).toHaveAttribute('aria-invalid', 'true');
    expect(writes).toEqual([]);
    await fireEvent.input(text, { target: { value: 'the kiosk' } });
    await waitFor(() =>
      expect(tried.at(-1)).toEqual({
        change: 'categorise',
        transaction_ids: ['kiosk'],
        category: 'groceries',
        rule: { ...ANY, description: 'the kiosk' },
      }),
    );
    await submit('Save');
    expect(
      await screen.findByText('Saved as Groceries. Rule kept: 4 other transactions also changed.'),
    ).toBeInTheDocument();
    expect(writes).toEqual([
      {
        method: 'PUT',
        path: '/api/transactions/kiosk/category',
        body: { category: 'groceries', rule: { ...ANY, description: 'the kiosk' } },
      },
    ]);
  });

  it('the rule can be left out, and taking the category away offers none', async () => {
    const { writes } = await show('/transactions');
    await press(/^Train/);
    await submit('Change');
    await submit(/^Groceries/);
    await fireEvent.click(await dialog().findByRole('checkbox'));
    await submit('Save');
    await waitFor(() => expect(writes).toHaveLength(1));
    await waitFor(() => expect(dialog().getByRole('button', { name: 'Change' })).toBeEnabled());
    await submit('Change');
    await submit(/^Uncategorised/);
    expect(await screen.findByText(/^Uncategorised\. Rules and/)).toBeInTheDocument();
    expect(writes.map(({ body }) => body)).toEqual([{ category: 'groceries' }, { category: null }]);
  });
});

describe('several transactions at once', () => {
  it('get one category, without a rule', async () => {
    const { writes } = await show('/transactions');
    await press('Select');
    const row = (name: RegExp) => screen.getByRole('checkbox', { name });
    await fireEvent.click(row(/^Kiosk/));
    await fireEvent.click(row(/^Train/));
    await fireEvent.click(row(/^Market/));
    await fireEvent.click(row(/^Market/));
    expect(row(/^Kiosk/)).toBeChecked();
    expect(row(/^Market/)).not.toBeChecked();
    expect(screen.getByText('2 selected')).toBeInTheDocument();
    // Money in takes other categories.
    await fireEvent.click(row(/^Acme/));
    expect(screen.getByRole('button', { name: 'Categorise' })).toBeDisabled();
    expect(screen.getByText(/^Money in and money out take/)).toBeInTheDocument();
    await fireEvent.click(row(/^Acme/));
    await press('Categorise');
    expect(dialog().getByText(/No rule is offered/)).toBeInTheDocument();
    await submit(/^Leisure/);
    await closed();
    expect(screen.getByText('2 transactions saved as Leisure.')).toBeInTheDocument();
    expect(writes).toEqual([
      {
        method: 'POST',
        path: '/api/transactions/category',
        body: { transaction_ids: ['kiosk', 'trip'], category: 'leisure' },
      },
    ]);
    // The list opens them again.
    expect(screen.queryByRole('checkbox')).not.toBeInTheDocument();
  });
});

describe('the rules', () => {
  it('are listed in their order, with what each sets or why it sets nothing', async () => {
    await show('/category-rules', { flowRules: [FLOW_RULE] });
    const list = within(await screen.findByRole('list', { name: 'Rules' }));
    const rows = list.getAllByRole('listitem').map((one) => one.textContent);
    expect(rows).toHaveLength(4);
    expect(rows[0]).toContain('About transfers, so it runs first');
    expect(rows[1]).toContain('40 transactions · 25 in closed months');
    expect(rows[2]).toContain('rules above decide the 40 transactions it fits. Move it up.');
    expect(rows[3]).toContain('Archived category');
    expect(list.getByRole('button', { name: 'Move up: Rule 1' })).toBeDisabled();
    expect(list.getByRole('button', { name: 'Move down: Rule 3' })).toBeDisabled();
  });

  it('move, and undo puts them back', async () => {
    const { writes } = await show('/category-rules');
    await press('Move up: Rule 2');
    await press('Undo');
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes.map(({ body }) => body)).toEqual([
      { ids: ['late', 'rides', 'gym'] },
      { ids: ['rides', 'late', 'gym'] },
    ]);
  });

  it('say so when they changed on another device', async () => {
    const { state } = await show('/category-rules');
    await button('Move up: Rule 2');
    state.refuse = { status: 409, code: 'rules_changed' };
    await press('Move up: Rule 2');
    expect(await screen.findByText(/^The rules changed meanwhile/)).toBeInTheDocument();
  });

  it('are changed after seeing what moves, and undo takes back the rest too', async () => {
    const { writes, tried } = await show('/category-rules', {
      preview: {
        transactions: 35,
        moves: [{ from: 'transport', to: 'groceries', transactions: 35 }],
        closed: [
          {
            month: '2026-11-01',
            transactions: 8,
            result_before_minor: -8000,
            result_after_minor: -9500,
          },
        ],
        narrows: true,
      },
    });
    await press(/^payments to City Rides/);
    expect(dialog().getByText(/^Nothing yet\./)).toBeInTheDocument();
    await submit('Add a condition');
    await submit('Amount above');
    await submit('Save rule');
    expect(dialog().getByText('Fill it in, or remove it.')).toBeInTheDocument();
    await fireEvent.input(dialog().getByLabelText('Amount above'), { target: { value: '15' } });
    await fireEvent.change(dialog().getByLabelText('Then the category is'), {
      target: { value: 'groceries' },
    });
    expect(
      await dialog().findByText('35 transactions change from Transport to Groceries'),
    ).toBeInTheDocument();
    expect(dialog().getByText('8 of them in a closed month: November.')).toBeInTheDocument();
    expect(dialog().getByText('Result of November').parentElement).toHaveTextContent(
      '−€80.00 → −€95.00',
    );
    expect(
      dialog().getByRole('checkbox', { name: /^Keep the other payments as Transport/ }),
    ).toBeChecked();
    const when = {
      ...payee('City Rides'),
      amount: { currency: 'EUR', above_minor: 1500, below_minor: null },
    };
    const next = { rule: { when, category: 'groceries' }, keep_rest: true };
    expect(tried.at(-1)).toEqual({ change: 'change', id: 'rides', ...next });
    await submit('Save rule');
    await closed();
    await press('Undo');
    await waitFor(() => expect(writes).toHaveLength(3));
    expect(writes).toEqual([
      { method: 'PUT', path: '/api/category-rules/rides', body: next },
      { method: 'DELETE', path: '/api/category-rules/rest' },
      {
        method: 'PUT',
        path: '/api/category-rules/rides',
        body: { rule: { when: payee('City Rides'), category: 'transport' }, keep_rest: false },
      },
    ]);
  });

  it('are deleted, and undo gives one its place back', async () => {
    const { writes } = await show('/category-rules');
    await press(/^description contains/);
    await submit('Delete rule');
    await closed();
    await press('Undo');
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes).toEqual([
      { method: 'DELETE', path: '/api/category-rules/late' },
      {
        method: 'POST',
        path: '/api/category-rules?at=1',
        body: { when: { ...ANY, description: 'city' }, category: 'leisure' },
      },
    ]);
  });

  it('say where they come from when there is none', async () => {
    await show('/category-rules', { rules: [] });
    expect(await screen.findByText('No rules yet')).toBeInTheDocument();
    expect(screen.getByText(/^A rule is made from a transaction/)).toBeInTheDocument();
  });

  it('are counted with their category', async () => {
    await show('/categories');
    expect(await button(/^Groceries/)).toHaveTextContent('12 transactions · 1 rule');
    await press('Archived and hidden (1)');
    expect(await button(/^Gym/)).toHaveTextContent('1 rule still sets it');
    await press(/^Transport/);
    expect(dialog().getByText('Rules that set it').parentElement).toHaveTextContent(
      'payments to City Rides',
    );
  });
});

describe('what has no category, in Review', () => {
  it('is grouped by payee, and one answer covers the group', async () => {
    const { writes } = await show('/review', {
      groups: GROUPS,
      done: { rule: { id: 'new', was: null } },
    });
    expect(await button(/^1 payment to Bakery/)).toHaveTextContent('Groceries?');
    const kiosk = await button(/^3 payments to Corner Kiosk/);
    expect(kiosk).toHaveTextContent('−€10.50 in all · last 16 Dec');
    await fireEvent.click(kiosk);
    expect(dialog().getByRole('button', { name: 'Save' })).toBeDisabled();
    await fireEvent.change(dialog().getByLabelText('What are they?'), {
      target: { value: 'leisure' },
    });
    expect(dialog().getByText('These 3 get it as your choice.')).toBeInTheDocument();
    expect(dialog().getByRole('checkbox').closest('label')).toHaveTextContent(
      'From now on, payments to Corner Kiosk are Leisure.',
    );
    await submit('Save');
    await closed();
    expect(screen.getByText('3 transactions are Leisure. Rule kept.')).toBeInTheDocument();
    expect(writes).toEqual([
      {
        method: 'POST',
        path: '/api/transactions/category',
        body: {
          transaction_ids: ['k3', 'k2', 'k1'],
          category: 'leisure',
          rule: payee('Corner Kiosk'),
        },
      },
    ]);
  });

  it('starts from what is suggested, and can wait', async () => {
    const { writes } = await show('/review', { groups: GROUPS });
    await press(/^1 payment to Bakery/);
    expect(dialog().getByLabelText('What is it?')).toHaveValue('groceries');
    await submit('Not now');
    await closed();
    expect(writes).toEqual([]);
  });
});

it('what is unplanned is summed by category, and opens its transactions', async () => {
  await show('/unplanned');
  await screen.findByText('By category');
  const rows = screen
    .getAllByRole('button', { name: /payments?/ })
    .map((one) => one.textContent?.replace(/\s+/g, ' ').trim());
  // A child counts in its parent; what has no category comes last.
  expect(rows).toEqual([
    'Leisure 2 payments −€70.00',
    'Transport 1 payment −€50.00',
    'Uncategorised 1 payment −€90.00',
  ]);
  await press(/^Leisure/);
  expect(await button(/^Train/)).toBeInTheDocument();
  expect(location.pathname).toBe('/transactions');
  expect(screen.queryByRole('button', { name: /^Kiosk/ })).not.toBeInTheDocument();
});

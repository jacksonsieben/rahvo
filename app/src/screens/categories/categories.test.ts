import { NOTHING_AHEAD } from '../plan/fixture';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../../App.svelte';
import {
  Api,
  type Account,
  type Category,
  type Categorised,
  type CategoryUpdate,
  type Me,
  type NewCategory,
  type PlanItem,
  type PlanItemType,
  type Transaction,
} from '../../lib/api/client';
import { setLocale } from '../../lib/i18n/index.svelte';
import { setHideAmounts } from '../../lib/prefs.svelte';
import { go } from '../../lib/router.svelte';
import { december, TODAY } from '../month/fixture';

const ALEX: Me = {
  id: '00000000-0000-4000-8000-000000000001',
  name: 'Alex Doe',
  email: 'alex@example.com',
  initials: 'AD',
  is_admin: false,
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
const own = (id: string, name: string, rest: Partial<Category> = {}) =>
  category(id, name, { built_in: false, in_use: false, ...rest });

const CATEGORIES = [
  category('groceries', 'Groceries', { transactions: 12, plan_item_id: 'Food' }),
  category('leisure', 'Leisure'),
  category('travel', 'Travel', { parent: 'leisure', transactions: 2 }),
  category('education', 'Education', { hidden: true }),
  category('salary', 'Salary', { kind: 'income' }),
  own('pets', 'Pets'),
  own('gym', 'Gym', { transactions: 3, in_use: true }),
];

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

const planned = (id: string, type: PlanItemType, categories: string[]): PlanItem => ({
  id,
  type,
  versions: [
    {
      applies_from: '2026-08-27',
      name: id,
      amount_minor: 60000,
      due_day: null,
      active: true,
      categories,
      account_id: null,
    },
  ],
});

interface State {
  categories: Category[];
  transactions: Transaction[];
  items: PlanItem[];
  /** The next write answers with this instead. */
  refuse: { status: number; code: string } | null;
}

/** A server in memory that keeps the categories, as the API does. */
function server(change: Partial<State> = {}) {
  const state: State = {
    categories: CATEGORIES,
    transactions: [
      tx('market', 'Supermarket', -4210, { category: 'groceries', category_item_id: 'Food' }),
      tx('trip', 'Train', -3000, { category: 'travel' }),
      tx('parking', 'Parking', -650),
      tx('drawer', 'To the drawer', -5000, { flow: 'transfer', idle_category: 'leisure' }),
    ],
    items: [planned('Food', 'variable', ['groceries']), planned('Fun', 'variable', ['leisure'])],
    refuse: null,
    ...change,
  };
  const writes: { method: string; path: string; body?: unknown }[] = [];
  const done = () => new Response(null, { status: 204 });
  const month = {
    ...december(),
    categories: [
      { category: 'leisure', total_minor: 1000 },
      { category: 'travel', total_minor: 3000 },
    ],
  };

  const fetchFn = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const { pathname, searchParams } = new URL(String(input), 'http://localhost');
    const method = init?.method ?? 'GET';
    const body: unknown = init?.body ? JSON.parse(String(init.body)) : undefined;
    const view = { today: TODAY, currency: 'EUR', month };
    const [, , place, id, action] = pathname.split('/');
    // What every opening of the app asks: no write of the person.
    if (pathname === '/api/trading212/values') return Response.json({ refreshed: 0 });
    if (place === 'month' && id === 'preview') return Response.json({ before: view, after: view });
    if (method === 'GET') {
      if (place === 'me') return Response.json(ALEX);
      if (place === 'month') return Response.json(view);
      if (place === 'accounts') return Response.json([CASH]);
      if (place === 'plan-items' && id === 'outlook') return Response.json(NOTHING_AHEAD);
      if (place === 'plan-items') return Response.json(state.items);
      if (place === 'instalments') return Response.json({ plans: [], declined: [] });
      if (place === 'categories') return Response.json(state.categories);
      if (place === 'transactions' && !action) {
        const wanted = searchParams.get('category');
        const inside = state.categories.filter((one) => one.parent === wanted).map((one) => one.id);
        return Response.json(
          state.transactions.filter((one) => {
            if (searchParams.get('deleted') === 'true') return one.deleted;
            if (wanted === 'none') return one.category === null && one.flow !== 'transfer';
            return !wanted || [wanted, ...inside].includes(one.category ?? '');
          }),
        );
      }
      return Response.json([]);
    }
    if (state.refuse) {
      const { status, code } = state.refuse;
      state.refuse = null;
      return Response.json({ error: { code, message: code } }, { status });
    }
    writes.push({ method, path: pathname, body });
    const update = (rest: Partial<Category>) => {
      state.categories = state.categories.map((one) => (one.id === id ? { ...one, ...rest } : one));
      return done();
    };
    if (place === 'transactions') {
      const given = body as Partial<Transaction>;
      if (id === 'category') {
        const [first] = (body as Categorised).before;
        state.transactions = state.transactions.map((one) =>
          one.id === first?.transaction_id ? { ...one, category: first.category } : one,
        );
        return done();
      }
      const old = state.transactions.find((one) => one.id === id);
      if (!id) return Response.json({ ...tx('new', '', 0), ...given }, { status: 201 });
      state.transactions = state.transactions.map((one) =>
        one.id === id ? { ...one, ...given } : one,
      );
      if (action === 'category') {
        const before = [{ transaction_id: id, category: old?.category ?? null }];
        return Response.json({ before, rule: null, others: 0 });
      }
      return done();
    }
    if (place !== 'categories') return done();
    if (method === 'POST' && !id) {
      const made = own('new', '', body as NewCategory);
      state.categories = [...state.categories, made];
      return Response.json(made, { status: 201 });
    }
    if (method === 'PATCH') return update(body as CategoryUpdate);
    if (method === 'DELETE') {
      state.categories = state.categories.filter((one) => one.id !== id);
      return done();
    }
    const archived_at = '2026-12-18T10:00:00Z';
    switch (action) {
      case 'hide':
        return update({ hidden: true });
      case 'unhide':
        return update({ hidden: false });
      case 'archive':
        return update({ archived_at });
      case 'unarchive':
        return update({ archived_at: null, merged_into: null });
      default:
        update({ archived_at, merged_into: (body as { into: string }).into });
        return Response.json({ transactions: 3, rules: 0, plan_items: 0 });
    }
  });
  return { api: new Api('', fetchFn), state, writes };
}

async function show(path: '/categories' | '/transactions' | '/plan', change: Partial<State> = {}) {
  const made = server(change);
  go(path, { replace: true });
  render(App, { api: made.api, today: new Date(2026, 11, 18) });
  await screen.findByRole('heading', { name: /^(Categories|Transactions|Plan)$/, level: 1 });
  return made;
}

const button = (name: string | RegExp) => screen.findByRole('button', { name });
const press = async (name: string | RegExp) => fireEvent.click(await button(name));
const gone = (name: string | RegExp) =>
  waitFor(() => expect(screen.queryByRole('button', { name })).not.toBeInTheDocument());
const dialog = () => within(screen.getByRole('dialog'));
const submit = (name: string | RegExp) => fireEvent.click(dialog().getByRole('button', { name }));
const type = (label: string, value: string) =>
  fireEvent.input(dialog().getByLabelText(label), { target: { value } });
const choose = (label: string, value: string) =>
  fireEvent.change(dialog().getByLabelText(label), { target: { value } });
const closed = () => waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());

beforeEach(() => {
  localStorage.clear();
  setHideAmounts(false);
  setLocale('en');
});

describe('the categories', () => {
  it('are listed by kind, with what each has and its total this month', async () => {
    await show('/categories');
    expect(await button(/^Groceries/)).toHaveTextContent('12 transactions · Food');
    expect(await button(/^Pets/)).toHaveTextContent('Not used yet');
    // A parent has its children's.
    expect(await button(/^Leisure/)).toHaveTextContent('2 transactions');
    expect(await button(/^Leisure/)).toHaveTextContent('−€40.00');
    expect(await button(/^Travel/)).toHaveTextContent('−€30.00');
    expect(screen.queryByRole('button', { name: /^Salary/ })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^Education/ })).not.toBeInTheDocument();
    await fireEvent.click(screen.getByRole('radio', { name: 'Money in' }));
    expect(await button(/^Salary/)).toBeInTheDocument();
  });

  it('adds one inside another, and undoes it', async () => {
    const { writes } = await show('/categories');
    await press(/^Add a category Like/);
    await type('Name', ' Cinema ');
    await choose('Inside', 'leisure');
    expect(dialog().getByText('A child takes the mark of its parent.')).toBeInTheDocument();
    await submit('Add category');
    await closed();
    expect(writes).toEqual([
      {
        method: 'POST',
        path: '/api/categories',
        body: { name: 'Cinema', kind: 'expense', parent: 'leisure', mark: 'half' },
      },
    ]);
    expect(await button(/^Cinema/)).toBeInTheDocument();
    await press('Undo');
    await gone(/^Cinema/);
  });

  it('says under the name when it is taken, and needs one', async () => {
    const { state, writes } = await show('/categories');
    await press(/^Pets/);
    await type('Name', ' ');
    await submit('Save changes');
    expect(dialog().getByText('Give it a name.')).toBeInTheDocument();
    await type('Name', 'groceries');
    state.refuse = { status: 409, code: 'category_name_taken' };
    await submit('Save changes');
    expect(
      await dialog().findByText('There is already a category with this name here.'),
    ).toBeInTheDocument();
    expect(dialog().getByLabelText('Name')).toHaveAttribute('aria-invalid', 'true');
    expect(dialog().queryByText('Not saved.')).not.toBeInTheDocument();
    expect(writes).toEqual([]);
  });

  it('renames and moves one, and undo puts it back', async () => {
    const { writes } = await show('/categories');
    await press(/^Pets/);
    await type('Name', 'Dogs');
    await choose('Inside', 'leisure');
    await submit('Save changes');
    await closed();
    expect(screen.getByText('Saved. Every month regroups.')).toBeInTheDocument();
    await press('Undo');
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes.map(({ body }) => body)).toEqual([
      { name: 'Dogs', parent: 'leisure' },
      { name: 'Pets', parent: null, mark: 'square' },
    ]);
  });

  it('deletes only what nothing uses; the rest is archived', async () => {
    const { writes } = await show('/categories');
    await press(/^Gym/);
    expect(dialog().queryByRole('button', { name: 'Delete' })).not.toBeInTheDocument();
    await submit('Archive');
    expect(dialog().getByText(/^It can’t be deleted: 3 transactions use it/)).toBeInTheDocument();
    expect(writes).toEqual([]);
    await submit('Archive');
    await closed();
    await gone(/^Gym/);
    await press('Archived and hidden (2)');
    expect(await button(/^Gym/)).toHaveTextContent('Archived');
    await press('Undo');
    await waitFor(() => expect(writes).toHaveLength(2));
    // Nothing opens until the undo is done.
    await waitFor(() => {
      fireEvent.click(screen.getByRole('button', { name: /^Pets/ }));
      expect(screen.getByRole('dialog')).toBeInTheDocument();
    });
    await submit('Delete');
    expect(dialog().getByText(/^Nothing ever used it/)).toBeInTheDocument();
    await submit('Delete');
    await closed();
    expect(writes.map(({ method, path }) => `${method} ${path}`)).toEqual([
      'POST /api/categories/gym/archive',
      'POST /api/categories/gym/unarchive',
      'DELETE /api/categories/pets',
    ]);
  });

  it('merges one into another, and undo gives it back', async () => {
    const { writes } = await show('/categories');
    await press(/^Gym/);
    await submit('Merge');
    await submit('Merge');
    expect(dialog().getByText('Choose a category.')).toBeInTheDocument();
    expect(dialog().queryByRole('option', { name: 'Gym' })).not.toBeInTheDocument();
    await choose('Into', 'leisure');
    expect(dialog().getByText(/^All of it counts as Leisure/)).toBeInTheDocument();
    await submit('Merge');
    await closed();
    expect(screen.getByText('Gym merged into Leisure.')).toBeInTheDocument();
    await press('Undo');
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes).toEqual([
      {
        method: 'POST',
        path: '/api/categories/gym/merge',
        body: { into: 'leisure', children: 'top_level' },
      },
      { method: 'POST', path: '/api/categories/gym/unarchive', body: undefined },
    ]);
  });

  it('one of Rahvo’s can only be hidden, and shown again', async () => {
    const { writes } = await show('/categories');
    await press(/^Leisure/);
    expect(dialog().queryByLabelText('Name')).not.toBeInTheDocument();
    expect(dialog().getByRole('button', { name: 'Add a category inside it' })).toBeInTheDocument();
    await submit('Hide it');
    await closed();
    await press('Archived and hidden (2)');
    await press(/^Education/);
    await submit('Show it again');
    await closed();
    expect(writes.map(({ path }) => path)).toEqual([
      '/api/categories/leisure/hide',
      '/api/categories/education/unhide',
    ]);
  });

  it('opens its transactions', async () => {
    await show('/categories');
    await press(/^Travel/);
    await submit('See its transactions');
    expect(await button(/^Train/)).toBeInTheDocument();
    expect(location.pathname).toBe('/transactions');
    expect(screen.queryByRole('button', { name: /^Parking/ })).not.toBeInTheDocument();
    expect(screen.getByLabelText('Category')).toHaveValue('travel');
  });
});

describe('the category of a transaction', () => {
  it('is a chip in the list, which filters by it', async () => {
    await show('/transactions');
    expect(await button(/^Supermarket/)).toHaveTextContent('Groceries Cash');
    expect(await button(/^Parking/)).toHaveTextContent('Uncategorised');
    expect(await button(/^To the drawer/)).not.toHaveTextContent('Uncategorised');

    await press('Uncategorised · 1');
    await gone(/^Supermarket/);
    expect(await button(/^Parking/)).toBeInTheDocument();

    const filter = screen.getByLabelText('Category');
    await fireEvent.change(filter, { target: { value: 'leisure' } });
    expect(await button(/^Train/)).toBeInTheDocument();
    expect(screen.getByText('With its children: Travel.')).toBeInTheDocument();
    await gone(/^Parking/);
    await fireEvent.change(filter, { target: { value: 'pets' } });
    expect(await screen.findByText('No transaction has this category.')).toBeInTheDocument();
    await press('All');
    expect(await button(/^Supermarket/)).toBeInTheDocument();
  });

  it('is picked, and undo takes it away', async () => {
    const { writes } = await show('/transactions');
    await press('Uncategorised · 1');
    await press(/^Parking/);
    await submit('Choose a category');
    // Expenses take expense categories, and not the hidden ones.
    expect(dialog().queryByRole('button', { name: 'Salary' })).not.toBeInTheDocument();
    expect(dialog().queryByRole('button', { name: 'Education' })).not.toBeInTheDocument();
    await fireEvent.input(dialog().getByRole('searchbox'), { target: { value: 'trav' } });
    expect(dialog().queryByRole('button', { name: 'Groceries' })).not.toBeInTheDocument();
    await submit(/^Travel/);
    // It left the filter, and its panel stays.
    expect(await dialog().findByText('Leisure › Travel')).toBeInTheDocument();
    expect(screen.getByText('Saved as Travel.')).toBeInTheDocument();
    await press('Undo');
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes).toEqual([
      { method: 'PUT', path: '/api/transactions/parking/category', body: { category: 'travel' } },
      {
        method: 'POST',
        path: '/api/transactions/category/undo',
        body: { before: [{ transaction_id: 'parking', category: null }], rule: null, others: 0 },
      },
    ]);
  });

  it('says what it counts against, and what a transfer had', async () => {
    await show('/transactions');
    await press(/^Supermarket/);
    expect(dialog().getByText('from the category').parentElement).toHaveTextContent('Food');
    await fireEvent.keyDown(window, { key: 'Escape' });
    await closed();
    await press(/^To the drawer/);
    expect(dialog().getByText('None while it moves between your accounts')).toBeInTheDocument();
    expect(dialog().getByText(/^Was/)).toHaveTextContent('Was Leisure while it was an expense.');
    expect(dialog().queryByRole('button', { name: 'Choose a category' })).not.toBeInTheDocument();
  });
});

describe('writing a transaction', () => {
  const openNew = async () => {
    const [first] = await screen.findAllByRole('button', { name: 'New transaction' });
    await fireEvent.click(first as HTMLElement);
    await screen.findByRole('dialog');
    await type('Amount', '10');
    await type('Description', 'Shop');
  };

  it('counts against the item of its category, unless another is chosen', async () => {
    const { writes } = await show('/transactions');
    await openNew();
    const follow = () => document.querySelector('.ca-follow');
    expect(follow()).toHaveTextContent('No category, no plan item.');
    await choose('Category', 'pets');
    expect(follow()).toHaveTextContent('No plan item covers this category.');
    await choose('Category', 'groceries');
    expect(follow()).toHaveTextContent('Counts against Food');
    expect(await dialog().findByText(/Groceries this month: €0.00/)).toBeInTheDocument();
    await submit('Change');
    expect(dialog().getByLabelText('Counts against')).toHaveValue('Food');
    await choose('Counts against', 'none');
    await submit('Add transaction');
    await closed();
    expect(writes[0]?.body).toMatchObject({
      category: 'groceries',
      plan_item_id: null,
      outside_plan: true,
      flow: 'expense',
    });
  });

  it('money to another account of mine takes no category', async () => {
    const { writes } = await show('/transactions');
    await openNew();
    await choose('Category', 'transfer');
    expect(document.querySelector('.ca-follow')).toBeNull();
    await submit('Add transaction');
    await closed();
    expect(writes[0]?.body).toMatchObject({ flow: 'transfer', plan_item_id: null });
    expect(writes[0]?.body).not.toHaveProperty('category');
  });

  it('money in takes income categories, or an expense one when it is money back', async () => {
    const { writes } = await show('/transactions');
    await openNew();
    await fireEvent.click(dialog().getByRole('radio', { name: 'Money in' }));
    expect(dialog().getByRole('option', { name: 'Salary' })).toBeInTheDocument();
    expect(dialog().queryByRole('option', { name: 'Groceries' })).not.toBeInTheDocument();
    await submit('Change');
    await choose('Counts against', 'Food');
    await choose('Category', 'groceries');
    await submit('Add transaction');
    await closed();
    expect(writes[0]?.body).toMatchObject({
      amount_minor: 1000,
      plan_item_id: 'Food',
      flow: 'expense',
      category: 'groceries',
    });
  });
});

describe('the categories a plan item covers', () => {
  it('are chips to add and take out', async () => {
    const { writes } = await show('/plan');
    expect(await button(/^Food/)).toHaveTextContent('Groceries');
    await press(/^Food/);
    await choose('Categories it covers', 'pets');
    await submit('Remove Groceries');
    await submit('Save changes');
    await closed();
    expect(writes[0]).toMatchObject({
      path: '/api/plan-items/Food/versions',
      body: { versions: [{ categories: ['groceries'] }, { categories: ['pets'] }] },
    });
  });

  it('can’t be covered by another item too', async () => {
    const { writes } = await show('/plan');
    await press(/^Food/);
    // Fun covers Leisure, and so what is inside it.
    await choose('Categories it covers', 'travel');
    expect(dialog().getByRole('alert')).toHaveTextContent('Travel is already covered by Fun.');
    expect(dialog().getByRole('button', { name: 'Save changes' })).toBeDisabled();
    await choose('Categories it covers', '');
    expect(dialog().getByRole('button', { name: 'Save changes' })).toBeEnabled();
    expect(writes).toEqual([]);
  });
});

it('speaks Portuguese, and asks for the names in it', async () => {
  setLocale('pt-BR');
  const made = server();
  const asked = vi.spyOn(made.api, 'categories');
  go('/categories', { replace: true });
  render(App, { api: made.api, today: new Date(2026, 11, 18) });
  await screen.findByRole('heading', { name: 'Categorias', level: 1 });
  expect(await button(/^Groceries/)).toHaveTextContent('12 transações');
  expect(asked).toHaveBeenCalledWith('pt-BR', TODAY);
});

import { NOTHING_AHEAD } from '../plan/fixture';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../../App.svelte';
import {
  Api,
  type Account,
  type Answered,
  type NewRule,
  type PairChoice,
  type RejectedTransfer,
  type ReviewQuestion,
  type ReviewTransaction,
  type Rule,
  type Transaction,
} from '../../lib/api/client';
import { setLocale } from '../../lib/i18n/index.svelte';
import { setHideAmounts } from '../../lib/prefs.svelte';
import { go } from '../../lib/router.svelte';
import { december, TODAY } from '../month/fixture';

function account(id: string, name: string): Account {
  return {
    id,
    name,
    kind: 'checking',
    currency: 'EUR',
    by_hand: false,
    connection_id: 'connection',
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
}

function side(id: string, account_id: string, amount_minor: number, description: string) {
  const made: ReviewTransaction = {
    id,
    account_id,
    booked_on: '2026-12-15',
    amount_minor,
    currency: 'EUR',
    description,
    counterparty_name: null,
    counterparty_iban: null,
  };
  return made;
}

const RULE: NewRule = {
  account_id: 'main',
  way: 'out',
  counterparty_iban: null,
  description: 'top-up wallet',
  to_account_id: 'wallet',
};

function choice(debit: string, credit: string, rule: NewRule | null = RULE): PairChoice {
  return {
    pairs: [{ debit_transaction_id: debit, credit_transaction_id: credit }],
    debit: side(debit, 'main', -5000, `Top-up ${debit}`),
    credit: side(credit, 'wallet', 5000, 'Received'),
    confidence_pct: 70,
    days_apart: 1,
    signals: ['wording'],
    rule,
  };
}

const pair = (choices: PairChoice[], ambiguous = false): ReviewQuestion => ({
  question: 'pair',
  ambiguous,
  choices,
  none: choices.flatMap(({ pairs }) => pairs),
});
const NOT_ARRIVED: ReviewQuestion = {
  question: 'not_arrived',
  debit: side('late', 'main', -9000, 'To wallet'),
  account_id: 'wallet',
  credits: [side('near', 'wallet', 8900, 'Received')],
};
const UNKNOWN: ReviewQuestion = {
  question: 'own_account',
  iban: 'PT50000000000000000001234',
  debits: [side('gone', 'main', -12000, 'To myself')],
};

interface State {
  questions: ReviewQuestion[];
  rules: Rule[];
  rejected: RejectedTransfer[];
  transactions: Transaction[];
  /** Too old for the list: only asked for by their day. */
  older: Transaction[];
  /** Besides Everyday and Wallet. */
  accounts: Account[];
  /** What a rule would know the open transaction by. */
  offer: NewRule | null;
  refuse: { status: number; code: string } | null;
}

async function show(change: Partial<State> = {}, path: '/review' | '/transactions' = '/review') {
  const state: State = {
    questions: [],
    rules: [],
    rejected: [],
    transactions: [],
    older: [],
    accounts: [],
    offer: null,
    refuse: null,
    ...change,
  };
  const writes: { method: string; path: string; body?: unknown }[] = [];
  const answered: Answered = {
    transfer_ids: ['transfer'],
    rejection_ids: [],
    rule_id: 'rule',
    account_id: null,
    waiting_transaction_id: null,
    instalment_plan_id: null,
    declined_instalment_id: null,
    plan_item_id: null,
    planned_transaction_ids: [],
    declined_recurring_id: null,
  };
  const before = [...state.questions];
  const fetchFn = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const { pathname, searchParams } = new URL(String(input), 'http://localhost');
    const method = init?.method ?? 'GET';
    const body: unknown = init?.body ? JSON.parse(String(init.body)) : undefined;
    const view = { today: TODAY, currency: 'EUR', month: december() };
    if (pathname === '/api/month/preview') return Response.json({ before: view, after: view });
    // What every opening of the app asks: no write of the person.
    if (pathname === '/api/trading212/values') return Response.json({ refreshed: 0 });
    if (method === 'GET') {
      const deleted = searchParams.get('deleted') === 'true';
      const answers: Record<string, unknown> = {
        '/api/setup': { needed: false, sign_up_open: false, providers: [] },
        '/api/me': {
          id: '00000000-0000-4000-8000-000000000001',
          name: 'Alex Doe',
          email: 'alex@example.com',
          initials: 'AD',
          is_admin: true,
          signed_in_with: null,
          email_confirmation: null,
        },
        '/api/month': view,
        '/api/accounts': [
          account('main', 'Everyday'),
          account('wallet', 'Wallet'),
          ...state.accounts,
        ],
        '/api/plan-items': [],
        '/api/categories': [],
        '/api/transactions': deleted
          ? []
          : searchParams.has('from')
            ? [...state.transactions, ...state.older]
            : state.transactions,
        '/api/review': state.questions,
        '/api/rules': state.rules,
        '/api/category-rules': [],
        '/api/review/categories': [],
        '/api/transfers/rejected': state.rejected,
        '/api/plan-items/outlook': NOTHING_AHEAD,
        '/api/instalments': { plans: [], declined: [] },
      };
      if (pathname.endsWith('/rule')) return Response.json(state.offer);
      return Response.json(pathname.endsWith('/history') ? [] : answers[pathname]);
    }
    if (state.refuse) {
      const { status, code } = state.refuse;
      state.questions = [];
      return Response.json({ error: { code, message: code } }, { status });
    }
    writes.push({ method, path: pathname, ...(body === undefined ? {} : { body }) });
    if (pathname === '/api/review/answers') {
      state.questions = state.questions.slice(1);
      return Response.json(answered);
    }
    if (pathname === '/api/review/undo') state.questions = before;
    if (pathname.endsWith('/transfer')) return Response.json({ rejection_id: 'no' });
    if (pathname === '/api/rules')
      return Response.json({ id: 'made', transfers: 4, ...(body as NewRule) }, { status: 201 });
    if (method === 'PUT') return Response.json({ ...state.rules[0], ...(body as NewRule) });
    return new Response(null, { status: 204 });
  });
  go(path, { replace: true });
  render(App, { api: new Api('', fetchFn), today: new Date(2026, 11, 18) });
  await screen.findByRole('heading', { name: /^(Review|Transactions|Revisão)$/, level: 1 });
  return { writes, answered };
}

const button = (name: string | RegExp) => screen.findByRole('button', { name });
const press = async (name: string | RegExp) => fireEvent.click(await button(name));
const asked = (name: string | RegExp) => screen.findByRole('heading', { name, level: 2 });
const dialog = () => within(screen.getByRole('dialog'));

beforeEach(() => {
  localStorage.clear();
  setHideAmounts(false);
  setLocale('en');
});

describe('the review queue', () => {
  it('a yes keeps its rule, moves on and can be undone', async () => {
    const { writes, answered } = await show({
      questions: [pair([choice('a', 'b')]), NOT_ARRIVED],
    });
    await asked('Is this a transfer from Everyday to Wallet?');
    // In the navigation and, on a phone, in the top bar: the styles show one.
    expect(screen.getAllByRole('link', { name: /^Review.*2 questions/ })).toHaveLength(2);
    expect(screen.getByText(/1 day apart · says it is a transfer · 70% sure/)).toBeInTheDocument();
    expect(screen.getByRole('checkbox')).toBeChecked();

    await press('Change the words');
    await fireEvent.input(screen.getByLabelText('Words in the description'), {
      target: { value: 'wallet' },
    });
    await press('Yes, a transfer');
    await asked(/never arrived/);
    expect(writes).toEqual([
      {
        method: 'POST',
        path: '/api/review/answers',
        body: {
          answer: 'pair',
          pairs: [{ debit_transaction_id: 'a', credit_transaction_id: 'b' }],
          rule: { ...RULE, description: 'wallet' },
        },
      },
    ]);
    await press('Undo');
    await asked('Is this a transfer from Everyday to Wallet?');
    expect(writes.at(-1)).toEqual({ method: 'POST', path: '/api/review/undo', body: answered });
  });

  it('a no offers the opposite rule, which can be left out', async () => {
    const { writes } = await show({ questions: [pair([choice('a', 'b')])] });
    await press('No, not the same money');
    expect(screen.getByRole('checkbox', { name: /never a transfer/ })).toBeChecked();
    await fireEvent.click(screen.getByRole('checkbox'));
    await press('Not a transfer');
    await asked('Nothing to review');
    expect(writes[0]?.body).toEqual({
      answer: 'not_pair',
      pairs: [{ debit_transaction_id: 'a', credit_transaction_id: 'b' }],
      rule: null,
    });
    expect(screen.getAllByRole('link', { name: 'Review' })).toHaveLength(2);
  });

  it('several that fit: one is picked, or none', async () => {
    const { writes } = await show({
      questions: [pair([choice('a', 'b', null), choice('c', 'b', null)], true)],
    });
    await asked('Which of these is the transfer?');
    expect(await button('This one')).toBeDisabled();
    await fireEvent.click(screen.getByRole('radio', { name: /Top-up c/ }));
    await press('This one');
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]?.body).toMatchObject({
      pairs: [{ debit_transaction_id: 'c', credit_transaction_id: 'b' }],
      rule: null,
    });
  });

  it('money that never arrived: this one, elsewhere or later', async () => {
    const { writes } = await show({
      questions: [NOT_ARRIVED],
    });
    await asked('€90.00 left Everyday for Wallet on 15 Dec and never arrived. What happened?');
    expect(await button('It is this one')).toBeDisabled();
    expect(await button('Wait longer')).toBeEnabled();
    await press('It went elsewhere');
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]?.body).toEqual({
      answer: 'elsewhere',
      transaction_id: 'late',
      account_id: 'wallet',
    });
  });

  it('an unknown account is declared with a name', async () => {
    const { writes } = await show({ questions: [UNKNOWN] });
    await asked('Is PT50…1234 an account of yours?');
    await press('Yes, it’s mine');
    await press('Add account');
    expect(screen.getByText('Give it a name.')).toBeInTheDocument();
    expect(writes).toEqual([]);
    await fireEvent.input(screen.getByLabelText('Name'), { target: { value: 'Old bank' } });
    await press('Add account');
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]?.body).toEqual({
      answer: 'own_account',
      account: {
        name: 'Old bank',
        kind: 'checking',
        currency: 'EUR',
        balance_minor: null,
        iban: 'PT50000000000000000001234',
      },
    });
  });

  it('answered on another device: says so and asks what is left', async () => {
    await show({
      questions: [pair([choice('a', 'b')])],
      refuse: { status: 409, code: 'question_gone' },
    });
    await press('Yes, a transfer');
    await asked('Nothing to review');
    expect(screen.getByText(/already answered/)).toBeInTheDocument();
  });

  it('another question can go first', async () => {
    await show({ questions: [pair([choice('a', 'b')]), UNKNOWN] });
    await press(/PT50…1234/);
    await asked('Is PT50…1234 an account of yours?');
    expect(screen.getByText(/2 of 2/)).toBeInTheDocument();
  });

  it('speaks Portuguese', async () => {
    setLocale('pt-BR');
    await show({ questions: [pair([choice('a', 'b')])] });
    await asked('Isto é uma transferência de Everyday para Wallet?');
  });
});

describe('the questions about cards', () => {
  const instalment: ReviewQuestion = {
    question: 'instalments',
    transaction: side('course', 'wallet', -4000, 'ONLINE COURSE 02/04'),
    name: 'ONLINE COURSE',
    number: 2,
    instalments: ['2026-11-01', '2026-12-01', '2027-01-01', '2027-02-01'].map((month, i) => ({
      number: i + 1,
      month,
      on: month,
      amount_minor: 4000,
      state: i < 2 ? 'billed' : 'to_come',
      transaction_id: i < 2 ? `line ${i}` : null,
      capital_minor: 4000,
      by_hand: false,
      charges: null,
    })),
    total_minor: 16000,
  };
  const payment: ReviewQuestion = {
    question: 'card_payment',
    debits: [
      side('paid', 'main', -21000, 'LIQ CARTAO'),
      side('before', 'main', -9000, 'LIQ CARTAO'),
    ],
    account_ids: ['wallet'],
    rule: { ...RULE, description: 'liq cartao' },
  };

  it('a line that reads like an instalment', async () => {
    const { writes } = await show({ questions: [instalment] });
    await screen.findByRole('heading', { name: 'Is this instalment 2 of 4?' });
    expect(
      screen.getByText(/it’s a €160.00 purchase in 4, and the last 2 are already committed/),
    ).toBeInTheDocument();
    await fireEvent.click(await button('Yes, 4 instalments'));
    expect(await screen.findByText(/^Saved as instalments\./)).toBeInTheDocument();
    expect(writes[0]?.body).toEqual({ answer: 'instalments', transaction_id: 'course' });
  });

  it('or is none', async () => {
    const { writes } = await show({ questions: [instalment] });
    await fireEvent.click(await button('Not instalments'));
    await waitFor(() =>
      expect(writes[0]?.body).toEqual({ answer: 'not_instalments', transaction_id: 'course' }),
    );
  });

  it('the payment of a card kept by hand, with its rule', async () => {
    const { writes } = await show({ questions: [payment] });
    await screen.findByRole('heading', { name: 'Did this pay Wallet?' });
    await fireEvent.click(await button('Yes, it paid the card'));
    await waitFor(() =>
      expect(writes[0]?.body).toEqual({
        answer: 'card_payment',
        transaction_ids: ['paid', 'before'],
        account_id: 'wallet',
        rule: { ...RULE, description: 'liq cartao' },
      }),
    );
  });

  it('or something else, without the rule', async () => {
    const { writes } = await show({ questions: [payment] });
    await fireEvent.click(await button('No, it’s something else'));
    await fireEvent.click(screen.getByRole('checkbox'));
    await fireEvent.click(await button('Not a card payment'));
    await waitFor(() =>
      expect(writes[0]?.body).toEqual({
        answer: 'not_card_payment',
        transaction_ids: ['paid', 'before'],
        rule: null,
      }),
    );
  });
});

describe('payments that repeat', () => {
  const paid = (id: string, booked_on: string, amount_minor: number) => ({
    ...side(id, 'main', amount_minor, 'BARBER'),
    booked_on,
  });
  const barber: ReviewQuestion = {
    question: 'plan_item',
    payments: [
      paid('newest', '2026-12-16', -2200),
      paid('second', '2026-10-30', -2200),
      paid('first', '2026-09-04', -2000),
    ],
    name: 'Barber',
    amount_minor: 2200,
    repeat: { kind: 'about_weeks', every: 6, to: 8, on: '2026-12-16' },
    due_day: null,
    next: { on: '2027-01-27', until: '2027-02-10' },
  };
  const registry: ReviewQuestion = {
    question: 'plan_item',
    payments: [paid('now', '2026-04-02', -1500), paid('then', '2025-03-14', -1400)],
    name: 'Web registry',
    amount_minor: 1500,
    repeat: { kind: 'every_months', every: 12, on: '2027-03-14' },
    due_day: null,
    next: { on: '2027-03-14', until: '2027-03-14' },
  };
  const cloud: ReviewQuestion = {
    question: 'plan_item',
    payments: ['2026-12-05', '2026-11-05', '2026-10-05'].map((on) => paid(on, on, -299)),
    name: 'Cloud',
    amount_minor: 299,
    repeat: null,
    due_day: 5,
    next: { on: '2027-01-05', until: '2027-01-05' },
  };

  it('are added to the plan from a form already filled in, and that is undone', async () => {
    const { writes, answered } = await show({ questions: [barber] });
    await asked('Barber');
    expect(screen.getByText('7 weeks after the one before')).toBeInTheDocument();
    expect(
      screen.getByText(
        '3 payments, €20.00 to €22.00. Add it to the plan as about every 6–8 weeks, €22.00? ' +
          'The next one would be planned between 27 Jan and 10 Feb.',
      ),
    ).toBeInTheDocument();
    await press('Add to the plan…');
    const form = dialog();
    expect(form.getByLabelText('Name')).toHaveValue('Barber');
    expect(form.getByLabelText('Repeats')).toHaveValue('about');
    expect(form.getByLabelText('Last time')).toHaveValue('2026-12-16');
    // What was spent is no saving.
    expect(form.queryByRole('radio', { name: 'Saving' })).toBeNull();
    expect(writes).toEqual([]);

    await fireEvent.input(form.getByLabelText('Name'), { target: { value: 'Haircut' } });
    await fireEvent.click(form.getByRole('button', { name: 'Add to the plan' }));
    await asked('Nothing to review');
    expect(writes).toEqual([
      {
        method: 'POST',
        path: '/api/review/answers',
        body: {
          answer: 'plan_item',
          transaction_id: 'newest',
          item: expect.objectContaining({
            type: 'fixed',
            name: 'Haircut',
            amount_minor: 2200,
            repeat: { kind: 'about_weeks', every: 6, to: 8, on: '2026-12-16' },
            spread: false,
          }) as unknown,
        },
      },
    ]);
    await press('Undo');
    await asked('Barber');
    expect(writes.at(-1)).toEqual({ method: 'POST', path: '/api/review/undo', body: answered });
  });

  it('are no plan item, and the next question comes', async () => {
    const { writes } = await show({ questions: [registry, cloud] });
    await asked('Web registry');
    expect(screen.getByText(/^Twice, a year apart, €14.00 to €15.00\./)).toBeInTheDocument();
    expect(screen.getByText('In the plan? · Every month')).toBeInTheDocument();
    await press('Not a plan item');
    await asked('Cloud');
    expect(writes[0]?.body).toEqual({ answer: 'not_plan_item', transaction_id: 'now' });
    await waitFor(async () => expect(await button('Add to the plan…')).toBeEnabled());
    await press('Add to the plan…');
    expect(dialog().getByLabelText('Repeats')).toHaveValue('month');
    expect(dialog().getByPlaceholderText('1–31')).toHaveValue('5');
  });

  it('in Portuguese', async () => {
    setLocale('pt-BR');
    await show({ questions: [barber] });
    await asked('Barber');
    expect(screen.getByText(/mais ou menos a cada 6–8 semanas/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Não é item do plano' })).toBeInTheDocument();
  });
});

describe('what was answered before', () => {
  const rule: Rule = { ...RULE, id: 'rule', transfers: 3 };

  it('a rule is changed and deleted', async () => {
    const { writes } = await show({ rules: [rule] });
    await press(/^Money out of Everyday that says “top-up wallet” is a transfer to Wallet/);
    expect(dialog().getByText(/3 transfers matched/)).toBeInTheDocument();
    await fireEvent.change(dialog().getByLabelText('It is'), { target: { value: 'never' } });
    await fireEvent.click(dialog().getByRole('button', { name: 'Save changes' }));
    await waitFor(() =>
      expect(writes).toEqual([
        { method: 'PUT', path: '/api/rules/rule', body: { ...RULE, to_account_id: null } },
      ]),
    );
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    await press(/top-up wallet/);
    await fireEvent.click(dialog().getByRole('button', { name: 'Delete' }));
    await waitFor(() =>
      expect(writes.at(-1)).toEqual({ method: 'DELETE', path: '/api/rules/rule' }),
    );
  });

  it('a no is taken back', async () => {
    const no: RejectedTransfer = {
      id: 'no',
      debit: side('a', 'main', -5000, 'Top-up'),
      credit: side('b', 'wallet', 5000, 'Received'),
      account_id: null,
      iban: null,
      rejected_at: '2026-12-16T10:00:00Z',
    };
    const { writes } = await show({ rejected: [no] });
    await press('Take back');
    await waitFor(() =>
      expect(writes).toEqual([{ method: 'DELETE', path: '/api/transfers/rejected/no' }]),
    );
  });

  it('undoing one a rule matched: only this one, or the rule', async () => {
    const moved: Transaction = {
      id: 'a',
      account_id: 'main',
      manual: false,
      deleted: false,
      main_income: false,
      booked_on: '2026-12-15',
      amount_minor: -5000,
      currency: 'EUR',
      description: 'Top-up wallet',
      counterparty_name: null,
      flow: 'transfer',
      plan_item_id: null,
      outside_plan: false,
      category_item_id: null,
      category: null,
      idle_category: null,
      category_rule_id: null,
      suggestion: null,
      transfer: {
        account_id: 'wallet',
        transaction_id: 'b',
        booked_on: '2026-12-15',
        auto: true,
        in_transit: false,
        confidence_pct: 100,
        rule_id: 'rule',
      },
    };
    const { writes } = await show({ rules: [rule], transactions: [moved] }, '/transactions');
    await press(/Top-up wallet/);
    expect(dialog().getByText('By a rule of yours')).toBeInTheDocument();
    await fireEvent.click(dialog().getByRole('button', { name: 'Not a transfer' }));
    expect(dialog().getByRole('button', { name: 'Edit the rule' })).toBeInTheDocument();
    await fireEvent.click(dialog().getByRole('button', { name: 'Only this one' }));
    await waitFor(() =>
      expect(writes).toEqual([{ method: 'DELETE', path: '/api/transactions/a/transfer' }]),
    );
    await press('Undo');
    await waitFor(() =>
      expect(writes.at(-1)).toEqual({ method: 'DELETE', path: '/api/transfers/rejected/no' }),
    );
  });
});

describe('said by hand (issue #105)', () => {
  function told(id: string, amount_minor: number, description: string): Transaction {
    return {
      id,
      account_id: 'main',
      manual: false,
      deleted: false,
      main_income: false,
      booked_on: '2026-12-15',
      amount_minor,
      currency: 'EUR',
      description,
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
    };
  }
  const offered = (way: NewRule['way'], description: string): NewRule => ({
    account_id: 'main',
    way,
    counterparty_iban: null,
    description,
    to_account_id: null,
  });

  it('money put aside is between two accounts, and so is the next', async () => {
    const { writes, answered } = await show(
      {
        transactions: [told('aside', -30000, 'TRF P PoupeUp Ferias')],
        offer: offered('out', 'TRF P PoupeUp Ferias'),
        rules: [{ ...RULE, id: 'rule', transfers: 2 }],
      },
      '/transactions',
    );
    await press(/TRF P PoupeUp/);
    await fireEvent.click(dialog().getByRole('button', { name: 'Between my accounts' }));
    // The only other account is chosen already.
    expect(await screen.findByLabelText('Which account did it go to?')).toHaveValue('wallet');
    expect(dialog().getByText(/A transfer from Everyday to Wallet/)).toBeInTheDocument();
    expect(
      dialog().getByRole('checkbox', { name: /money out of Everyday.*a transfer to Wallet/ }),
    ).toBeChecked();
    await press('Change the words');
    const words = screen.getByLabelText('Words in the description');
    await fireEvent.input(words, { target: { value: 'P*' } });
    await press('Save as a transfer');
    expect(dialog().getByText(/three letters or more/)).toBeInTheDocument();
    expect(writes).toEqual([]);
    await fireEvent.input(words, { target: { value: 'TRF P PoupeUp*' } });
    await press('Save as a transfer');
    await screen.findByText(/Saved as a transfer\. The rule matched 2 more\./);
    expect(writes).toEqual([
      {
        method: 'POST',
        path: '/api/review/answers',
        body: {
          answer: 'transfer',
          transaction_id: 'aside',
          account_id: 'wallet',
          rule: { ...offered('out', 'TRF P PoupeUp*'), to_account_id: 'wallet' },
          not_pairs: [],
        },
      },
    ]);
    await press('Undo');
    await waitFor(() =>
      expect(writes.at(-1)).toEqual({ method: 'POST', path: '/api/review/undo', body: answered }),
    );
  });

  it('money taken back comes from the other account, without a rule', async () => {
    const { writes } = await show(
      {
        transactions: [told('back', 5000, 'TRF DE PoupeUp')],
        offer: offered('in', 'TRF DE PoupeUp'),
      },
      '/transactions',
    );
    await press(/TRF DE PoupeUp/);
    await fireEvent.click(dialog().getByRole('button', { name: 'Between my accounts' }));
    expect(await screen.findByLabelText('Which account did it come from?')).toHaveValue('wallet');
    expect(dialog().getByText(/A transfer from Wallet to Everyday/)).toBeInTheDocument();
    await fireEvent.click(
      dialog().getByRole('checkbox', { name: /money into Everyday.*a transfer from Wallet/ }),
    );
    await press('Save as a transfer');
    await waitFor(() =>
      expect(writes[0]?.body).toEqual({
        answer: 'transfer',
        transaction_id: 'back',
        account_id: 'wallet',
        rule: null,
        not_pairs: [],
      }),
    );
  });

  it('a rule is made from nothing, and says how many it matched', async () => {
    const { writes } = await show();
    await press('New rule');
    await fireEvent.click(dialog().getByRole('radio', { name: 'Money in' }));
    expect(dialog().getByLabelText('Money into')).toHaveValue('main');
    await press('Save rule');
    expect(dialog().getByText(/three letters or more/)).toBeInTheDocument();
    await fireEvent.input(dialog().getByLabelText('Words in the description'), {
      target: { value: 'TRF DE PoupeUp*' },
    });
    expect(dialog().getByRole('option', { name: 'a transfer from Wallet' })).toBeInTheDocument();
    await press('Save rule');
    await screen.findByText(/Rule saved\. 4 transfers matched\./);
    expect(writes).toEqual([
      {
        method: 'POST',
        path: '/api/rules',
        body: { ...offered('in', 'TRF DE PoupeUp*'), to_account_id: 'wallet' },
      },
    ]);
    await press('Undo');
    await waitFor(() =>
      expect(writes.at(-1)).toEqual({ method: 'DELETE', path: '/api/rules/made' }),
    );
  });

  describe('another of my accounts (issue #122)', () => {
    const POUPEUP: Account = {
      ...account('poupeup', 'PoupeUp'),
      by_hand: true,
      connection_id: null,
    };
    /** Savings out of open banking, and a deposit of the same amount days later. */
    const WRONG = pair([
      {
        ...choice('aside', 'deposit', null),
        debit: side('aside', 'main', -30000, 'TRF P PoupeUp Ferias'),
        credit: { ...side('deposit', 'wallet', 30000, 'Deposit'), booked_on: '2026-12-18' },
      },
    ]);

    it('the question takes it to an account kept by hand, and says no to the pair', async () => {
      const { writes, answered } = await show({
        questions: [WRONG],
        accounts: [POUPEUP],
        older: [told('aside', -30000, 'TRF P PoupeUp Ferias')],
        offer: offered('out', 'TRF P PoupeUp Ferias'),
      });
      await asked('Is this a transfer from Everyday to Wallet?');
      await press('Another of my accounts…');
      // Named in the description, it is chosen already.
      expect(await screen.findByLabelText('Which account did it go to?')).toHaveValue('poupeup');
      expect(dialog().getByText(/A transfer from Everyday to PoupeUp/)).toBeInTheDocument();
      expect(
        dialog().getByRole('checkbox', { name: /money out of Everyday.*a transfer to PoupeUp/ }),
      ).toBeChecked();
      await press('Save as a transfer');
      await screen.findByText(/Saved as a transfer\./);
      expect(writes).toEqual([
        {
          method: 'POST',
          path: '/api/review/answers',
          body: {
            answer: 'transfer',
            transaction_id: 'aside',
            account_id: 'poupeup',
            rule: { ...offered('out', 'TRF P PoupeUp Ferias'), to_account_id: 'poupeup' },
            not_pairs: [{ debit_transaction_id: 'aside', credit_transaction_id: 'deposit' }],
          },
        },
      ]);
      // Back in the review, with nothing left to ask.
      await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
      expect(await screen.findByText('Nothing to review')).toBeInTheDocument();
      await press('Undo');
      await waitFor(() =>
        expect(writes.at(-1)).toEqual({ method: 'POST', path: '/api/review/undo', body: answered }),
      );
      await asked('Is this a transfer from Everyday to Wallet?');
    });

    it('one deposit, two transfers out: each goes to the account it names', async () => {
      // Two accounts kept by hand; the bank writes one name without its accent.
      const hand = (id: string, name: string): Account => ({ ...POUPEUP, id, name });
      const out = (id: string, description: string) => side(id, 'main', -50000, description);
      const deposit = { ...side('deposit', 'wallet', 50000, 'Deposit'), booked_on: '2026-12-18' };
      const to = (id: string, description: string): PairChoice => ({
        ...choice(id, 'deposit', null),
        debit: out(id, description),
        credit: deposit,
      });
      const BROKER = pair(
        [to('jar', 'TRF P PoupeUp - Mealheiro'), to('fund', 'TRF P PoupeUp - Fundo de Emergencia')],
        true,
      );
      const { writes } = await show({
        questions: [BROKER],
        accounts: [hand('mealheiro', 'Mealheiro'), hand('emergency', 'Fundo de Emergência')],
        older: [told('fund', -50000, 'TRF P PoupeUp - Fundo de Emergencia')],
        offer: offered('out', 'TRF P PoupeUp - Fundo de Emergencia'),
      });
      await asked('Which of these is the transfer?');
      expect(screen.getByRole('button', { name: 'Went to Mealheiro…' })).toBeInTheDocument();
      // The deposit, shared by both, still has the button of its own.
      expect(screen.getByRole('button', { name: 'Another of my accounts…' })).toBeInTheDocument();
      await press('Went to Fundo de Emergência…');
      expect(await screen.findByLabelText('Which account did it go to?')).toHaveValue('emergency');
      expect(
        dialog().getByRole('checkbox', { name: /a transfer to Fundo de Emergência/ }),
      ).toBeChecked();
      await press('Save as a transfer');
      await screen.findByText(/Saved as a transfer\./);
      expect(writes).toEqual([
        {
          method: 'POST',
          path: '/api/review/answers',
          body: {
            answer: 'transfer',
            transaction_id: 'fund',
            account_id: 'emergency',
            rule: {
              ...offered('out', 'TRF P PoupeUp - Fundo de Emergencia'),
              to_account_id: 'emergency',
            },
            // Only its own pair: the other is about the Mealheiro transfer.
            not_pairs: [{ debit_transaction_id: 'fund', credit_transaction_id: 'deposit' }],
          },
        },
      ]);
    });

    it('nothing named, the account is to be chosen, and Back says nothing', async () => {
      const { writes } = await show({
        questions: [WRONG],
        accounts: [POUPEUP, { ...POUPEUP, id: 'cash', name: 'Cash' }],
        transactions: [told('aside', -30000, 'Transfer')],
      });
      await press('Another of my accounts…');
      const which = await screen.findByLabelText('Which account did it go to?');
      expect(which).toHaveValue('');
      await press('Save as a transfer');
      expect(dialog().getByText('Choose the other account.')).toBeInTheDocument();
      await fireEvent.click(dialog().getByRole('button', { name: 'Back' }));
      await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
      await asked('Is this a transfer from Everyday to Wallet?');
      expect(writes).toEqual([]);
    });
  });
});

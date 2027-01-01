import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../App.svelte';
import { Api, type Carry, type Me, type Month, type OtherSide } from '../lib/api/client';
import { setLocale } from '../lib/i18n/index.svelte';
import { setHideAmounts } from '../lib/prefs.svelte';
import { go } from '../lib/router.svelte';
import { december, lateDecember, november, TODAY, transaction } from './month/fixture';
import { IN_DECEMBER } from './plan/fixture';

const ALEX: Me = {
  id: '00000000-0000-4000-8000-000000000001',
  name: 'Alex Doe',
  email: 'alex@example.com',
  initials: 'AD',
  is_admin: true,
  signed_in_with: null,
  email_confirmation: null,
};

/** A server with one month to show per period asked for (`open` without one). */
function server(months: Record<string, Month>, refuse?: { status: number; code: string }) {
  const writes: { method: string; path: string; body?: unknown }[] = [];
  /** The changes the month was asked to try, without saving them. */
  const previews: unknown[] = [];
  const state = { signedIn: true };
  const error = (status: number, code: string) =>
    Response.json({ error: { code, message: code } }, { status });
  const fetchFn = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const url = new URL(String(input), 'http://localhost');
    const method = init?.method ?? 'GET';
    if (url.pathname === '/api/month/preview') {
      previews.push(init?.body ? JSON.parse(String(init.body)) : undefined);
      const view = { today: TODAY, currency: 'EUR', month: months['open'] };
      return Response.json({ before: view, after: view });
    }
    // What every opening of the app asks: no write of the person.
    if (url.pathname === '/api/trading212/values') return Response.json({ refreshed: 0 });
    if (method !== 'GET') {
      if (refuse) return error(refuse.status, refuse.code);
      const body: unknown = init?.body ? JSON.parse(String(init.body)) : undefined;
      writes.push({ method, path: url.pathname + url.search, body });
      return new Response(null, { status: 204 });
    }
    if (url.pathname === '/api/setup') {
      return Response.json({ needed: false, sign_up_open: false, providers: [] });
    }
    if (!state.signedIn) return error(401, 'unauthorized');
    if (url.pathname === '/api/me') return Response.json(ALEX);
    if (url.pathname === '/api/month') {
      const month = months[url.searchParams.get('period') ?? 'open'] ?? months['open'];
      return Response.json({ today: TODAY, currency: 'EUR', month });
    }
    return error(404, 'not_found');
  });
  return { api: new Api('', fetchFn), writes, previews, state };
}

async function show(...args: Parameters<typeof server>) {
  const made = server(...args);
  render(App, { api: made.api, today: new Date(2026, 11, 18) });
  await screen.findByRole('list', { name: /step by step/ });
  return made;
}

const rows = () =>
  within(screen.getByRole('list', { name: /step by step/ })).getAllByRole('button');
/** A line of the cascade, by the start of its text. */
const row = (name: string) => {
  const found = rows().find((r) => r.querySelector('.cz__label')?.textContent === name);
  if (!found) throw new Error(`no line called ${name}`);
  return found;
};
const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }));
const sheet = () => within(screen.getByRole('dialog'));

beforeEach(() => {
  localStorage.clear();
  setHideAmounts(false);
  setLocale('en');
  go('/', { replace: true });
});

describe('the cascade', () => {
  it('shows free now, the days left and every line with what it is made of', async () => {
    await show({ open: december() });

    expect(screen.getByRole('heading', { name: 'December' })).toBeInTheDocument();
    expect(screen.getByText('27 NOV – 26 DEC · DAY 22 OF 30')).toBeInTheDocument();
    expect(screen.getByRole('img', { name: '€549.70' })).toBeInTheDocument();
    expect(screen.getByText('9 days')).toBeInTheDocument();

    const expected = [
      ['Income received', 'Salary', '+€3,000.00'],
      ['Carried from November', 'All of its result · can be changed', '−€80.00'],
      ['Fixed', '1 of 2 paid · €200.00 to come', '−€1,200.00'],
      ['Saving', '1 of 1 done', '−€300.00'],
      ['Variable', '€410.00 spent of €600.00', '−€600.00'],
      ['Free to spend', 'What the plan leaves', '€820.00'],
      ['Unplanned so far', '1 expense with no plan item', '−€250.30'],
      ['Overrun', 'Rent over', '−€20.00'],
      ['Free now', '9 days to salary · €61.07 a day', '€549.70'],
    ];
    const shown = rows().map((r) =>
      ['.cz__label', '.cz__meta', '.cz__val'].map((c) => r.querySelector(c)?.textContent.trim()),
    );
    expect(shown).toEqual(expected);
  });

  it('speaks Portuguese', async () => {
    setLocale('pt-BR');
    const { api } = server({ open: december() });
    render(App, { api, today: new Date(2026, 11, 18) });
    expect(await screen.findByRole('heading', { name: 'Dezembro' })).toBeInTheDocument();
    expect(await screen.findByRole('img', { name: /549,70/ })).toBeInTheDocument();
  });

  it('with nothing to carry from, the line is a dash', async () => {
    const month = december({ previous: null });
    month.cascade.carried_minor = null;
    await show({ open: month });
    expect(row('Carried')).toHaveTextContent('—');
    expect(row('Carried')).toHaveTextContent('Nothing to carry · first month');
  });

  it('over budget says by how much', async () => {
    const month = december();
    month.cascade.free_now_minor = -11350;
    month.cascade.per_day_minor = null;
    await show({ open: month });
    expect(screen.getByRole('img', { name: '−€113.50' })).toBeInTheDocument();
    expect(screen.getByText('Over by €113.50')).toBeInTheDocument();
  });

  it('says which days a bank never gave, so that they are not taken for quiet ones', async () => {
    const gap = { account: 'Everyday', from: '2026-11-20', to: '2026-12-02' };
    await show({ open: december({ gaps: [gap] }) });
    expect(screen.getByText(/^No data in Everyday: 20 Nov.*2 Dec\.$/)).toBeVisible();
  });

  it('says when transactions in other currencies are left out', async () => {
    await show({ open: december({ other_currencies: 2 }) });
    expect(
      screen.getByText('2 transactions in other currencies are not counted here.'),
    ).toBeInTheDocument();
  });

  it('hides every amount', async () => {
    setHideAmounts(true);
    await show({ open: december() });
    expect(document.body.textContent).not.toMatch(/€\d/);
    for (const name of [
      'Income received',
      'Carried from November',
      'Fixed',
      'Overrun',
      'Free now',
    ]) {
      await fireEvent.click(row(name));
      expect(screen.getByRole('dialog').textContent).not.toMatch(/€\d/);
      await click('Close');
    }
  });
});

describe('what is behind a line', () => {
  it('opens in a sheet: planned against actual, and what went over', async () => {
    await show({ open: december() });
    await fireEvent.click(row('Fixed'));

    expect(screen.getByRole('dialog', { name: 'December · Fixed' })).toBeInTheDocument();
    expect(sheet().getByText('Paid 1 Dec · planned €1,000.00')).toBeInTheDocument();
    expect(sheet().getByText('+€20.00 over')).toBeInTheDocument();
    expect(sheet().getByText('Due 22 Dec · to come')).toBeInTheDocument();
    await click('Close');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('an envelope says what is left of it', async () => {
    await show({ open: december() });
    await fireEvent.click(row('Variable'));
    expect(screen.getByText('€410.00 of €600.00 · 5 payments · €190.00 left')).toBeInTheDocument();
  });

  it('an item opens its payments', async () => {
    await show({ open: december() });
    await fireEvent.click(row('Variable'));
    expect(sheet().queryByText('Bakery')).not.toBeInTheDocument();

    const toggle = sheet().getByRole('button', { name: 'See its 5 payments' });
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    await fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
    expect(sheet().getByText('Bakery')).toBeInTheDocument();
    expect(sheet().getAllByText('Market')).toHaveLength(3);
    expect(sheet().getByText('Everyday · 3 Dec')).toBeInTheDocument();

    await fireEvent.click(sheet().getByRole('button', { name: 'Hide payments' }));
    expect(sheet().queryByText('Bakery')).not.toBeInTheDocument();
  });

  it('an item with nothing linked has no payments to open', async () => {
    await show({ open: december() });
    await fireEvent.click(row('Fixed'));
    expect(sheet().getAllByRole('button', { name: 'See its payment' })).toHaveLength(1);
  });

  it('overrun shows the transactions that went over', async () => {
    await show({ open: december() });
    await fireEvent.click(row('Overrun'));
    expect(sheet().getByText('Payments to Rent')).toBeInTheDocument();
    expect(sheet().getByText('Landlord')).toBeInTheDocument();
    expect(sheet().getByText('Everyday · 1 Dec')).toBeInTheDocument();
  });

  it('every line opens', async () => {
    await show({ open: december() });
    for (const name of ['Income received', 'Saving', 'Free to spend', 'Unplanned so far']) {
      await fireEvent.click(row(name));
      expect(screen.getByRole('dialog', { name: `December · ${name}` })).toBeInTheDocument();
      await click('Close');
    }
    await fireEvent.click(row('Carried from November'));
    expect(
      screen.getByRole('dialog', { name: 'December · Carried from November' }),
    ).toBeInTheDocument();
  });
});

describe('money in and out of investments', () => {
  const side = (change: Partial<OtherSide>): OtherSide => ({
    account_id: 'i1',
    account: 'Trading 212 Invest',
    kind: 'investment',
    booked_on: '2026-12-16',
    amount_minor: 10000,
    currency: 'EUR',
    ...change,
  });
  const invested = (taken: number): Month => {
    const month = december();
    const cascade = { ...month.cascade, saving_minor: 40000 - taken };
    return december({
      cascade: { ...cascade, taken_from_savings_minor: taken },
      other_saving: [
        transaction('in', 'Trading 212', -10000, '2026-12-15', false, { other_side: side({}) }),
      ],
      taken_from_savings: [
        transaction('out', 'Withdrawal', -taken, '2026-12-17', false, {
          account: 'Trading 212 Invest',
          other_side: side({
            account_id: 'c1',
            account: 'Checking',
            kind: 'checking',
            booked_on: '2026-12-18',
            amount_minor: taken,
          }),
        }),
      ],
      left_invested: [{ account_id: 'i1', account: 'Trading 212 Invest', amount_minor: 2109 }],
    });
  };

  it('the Saving line says what was taken, and shows both sides', async () => {
    await show({ open: invested(25000) });
    expect(row('Saving')).toHaveTextContent('−€250.00 taken from savings');
    expect(row('Saving').querySelector('.cz__val')).toHaveTextContent('−€150.00');
    await fireEvent.click(row('Saving'));
    const detail = screen.getByRole('dialog');
    expect(detail).toHaveTextContent('17 Dec · from Trading 212 Invest · to Checking');
    expect(detail).toHaveTextContent('+€250.00');
    expect(detail).toHaveTextContent(
      'Trading 212 Invest · 17 Dec −€250.00 → Checking · 18 Dec +€250.00',
    );
    expect(detail).toHaveTextContent(
      'Everyday · 15 Dec −€100.00 → Trading 212 Invest · 16 Dec +€100.00',
    );
    await fireEvent.click(sheet().getByRole('link', { name: 'Open Trading 212 Invest' }));
    expect(location.pathname).toBe('/accounts/i1');
  });

  it('more taken than saved adds to what is free', async () => {
    await show({ open: invested(60000) });
    expect(row('Saving').querySelector('.cz__val')).toHaveTextContent('+€200.00');
  });

  it('a planned deposit says where it went', async () => {
    const month = december();
    const items = month.items.map((item) =>
      item.type === 'saving'
        ? { ...item, payments: item.payments.map((tx) => ({ ...tx, other_side: side({}) })) }
        : item,
    );
    await show({ open: december({ items }) });
    await fireEvent.click(row('Saving'));
    expect(screen.getByRole('dialog')).toHaveTextContent('Done 28 Nov · to Trading 212 Invest');
  });

  it('the income says what the investments were paid, and kept', async () => {
    await show({ open: invested(25000) });
    await fireEvent.click(row('Income received'));
    expect(screen.getByRole('dialog')).toHaveTextContent(
      'Not here: +€21.09 of dividends and interest in December. They stay in Trading 212 Invest.',
    );
    await fireEvent.click(sheet().getByRole('link', { name: 'See them' }));
    expect(location.pathname).toBe('/accounts/i1/dividends');
  });
});

describe('other months', () => {
  it('the arrows go to the month before and back', async () => {
    await show({ open: december(), '2026-10-27': november(), '2026-11-27': december() });
    expect(screen.getByRole('button', { name: 'Next month' })).toBeDisabled();

    // The two arrows are the same line icon, mirrored: the dot matrix has other sizes.
    for (const name of ['Previous month: November', 'Next month']) {
      const svg = screen.getByRole('button', { name }).querySelector('svg');
      expect(svg).toHaveAttribute('viewBox', '0 0 24 24');
      expect(svg).toHaveAttribute('stroke-width', '1.75');
    }

    await click('Previous month: November');
    expect(await screen.findByRole('heading', { name: 'November' })).toBeInTheDocument();
    expect(screen.getByText('27 OCT – 26 NOV · CLOSED')).toBeInTheDocument();
    expect(row('Result')).toHaveTextContent('−€80.00');
    expect(screen.getByRole('button', { name: 'Previous month' })).toBeDisabled();

    await click('Next month: December');
    expect(await screen.findByRole('heading', { name: 'December' })).toBeInTheDocument();
  });
});

describe('carry-over', () => {
  it('a month that just closed asks what to carry, and part of it is saved', async () => {
    const { writes } = await show({ open: december({ just_closed: true }) });
    expect(screen.getByRole('heading', { name: 'November is closed' })).toBeInTheDocument();

    await click('Choose what to carry');
    expect(screen.getByText('December starts €80.00 tighter.')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('radio', { name: 'Nothing' }));
    expect(
      screen.getByText('December starts clean. November keeps its −€80.00.'),
    ).toBeInTheDocument();

    await fireEvent.click(screen.getByRole('radio', { name: 'Part' }));
    const part = screen.getByRole('textbox');
    expect(part).toHaveValue('40.00');
    await fireEvent.input(part, { target: { value: '90' } });
    expect(screen.getByRole('button', { name: 'Done' })).toBeDisabled();
    await fireEvent.input(part, { target: { value: '30,50' } });
    expect(
      screen.getByText('December starts €30.50 tighter. November keeps −€49.50.'),
    ).toBeInTheDocument();

    await click('Done');
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(writes).toEqual([
      {
        method: 'PUT',
        path: `/api/periods/2026-10-27/carry?today=${TODAY}`,
        body: { kind: 'part', amount_minor: 3050 },
      },
    ]);
  });

  it('once chosen the card goes, the month says what was chosen, and it can change again', async () => {
    const months: Record<string, Month> = { open: december({ just_closed: true }) };
    const { writes } = await show(months);
    const chosen = (carry: Carry, carried_minor: number) => {
      const month = december();
      if (month.previous) month.previous.carry = carry;
      month.cascade.carried_minor = carried_minor;
      months['open'] = month;
    };

    await click('Choose what to carry');
    await fireEvent.click(screen.getByRole('radio', { name: 'Nothing' }));
    chosen({ kind: 'nothing' }, 0);
    await click('Done');
    const note = (await screen.findByText('Choice saved.')).closest('[role=status]');
    expect(note).toHaveTextContent('December starts clean. November keeps its −€80.00.');
    await waitFor(() => expect(note?.parentElement).toHaveFocus());
    expect(screen.queryByRole('heading', { name: 'November is closed' })).not.toBeInTheDocument();
    expect(row('Carried from November')).toHaveTextContent('Nothing · can be changed');

    await click('Change');
    expect(screen.getByRole('radio', { name: 'Nothing' })).toBeChecked();
    await fireEvent.click(screen.getByRole('radio', { name: 'Part' }));
    await fireEvent.input(screen.getByRole('textbox'), { target: { value: '30,50' } });
    chosen({ kind: 'part', amount_minor: 3050 }, -3050);
    await click('Done');
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(
      await screen.findByText(/December starts €30\.50 tighter\. November keeps −€49\.50\./),
    ).toBeInTheDocument();
    expect(row('Carried from November')).toHaveTextContent('€30.50 of €80.00 · can be changed');
    expect(writes.map(({ body }) => body)).toEqual([
      { kind: 'nothing' },
      { kind: 'part', amount_minor: 3050 },
    ]);

    await click('OK');
    expect(screen.queryByText('Choice saved.')).not.toBeInTheDocument();

    // Later in the month, from the line itself.
    await fireEvent.click(row('Carried from November'));
    await click('Change what to carry');
    expect(screen.getByRole('radio', { name: 'Part' })).toBeChecked();
  });

  it('a refused change says why and keeps the sheet open', async () => {
    await show({ open: december() }, { status: 409, code: 'period_open' });
    await fireEvent.click(row('Carried from November'));
    await click('Change what to carry');
    await click('Done');
    const alert = await sheet().findByRole('alert');
    expect(alert).not.toHaveTextContent('period_open');
    expect(alert).not.toBeEmptyDOMElement();
  });
});

describe('signals', () => {
  it('heavier than usual leads to the unplanned expenses', async () => {
    const heavier = { so_far_minor: 33610, usual_minor: 15000, day: 22 };
    await show({
      open: december({
        signals: { heavier, missing: [], coming_up: [], suggestion: null, cards: [] },
      }),
    });
    expect(screen.getByText(/336\.10/)).toBeInTheDocument();
    await click('See unplanned');
    expect(screen.getByRole('dialog', { name: /Unplanned/ })).toHaveTextContent('Shoe Shop');
  });

  it('a bill nobody paid can be skipped, or linked to the expense that paid it', async () => {
    const month = december({
      signals: { heavier: null, missing: ['Phone'], coming_up: [], suggestion: null, cards: [] },
    });
    month.items = month.items.map((i) => (i.id === 'Phone' ? { ...i, status: 'missing' } : i));
    const { writes, previews } = await show({ open: month });
    expect(screen.getByText('Phone is missing.')).toBeInTheDocument();

    // First what it changes, then nothing is saved until it is confirmed.
    await click('Skip it this month');
    expect(sheet().getByText('What this changes')).toBeInTheDocument();
    await waitFor(() =>
      expect(previews).toEqual([{ change: 'skip_plan_item', id: 'Phone', day: '2026-11-27' }]),
    );
    expect(writes).toHaveLength(0);
    await fireEvent.click(sheet().getByRole('button', { name: 'Skip it this month' }));
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]).toMatchObject({
      method: 'PUT',
      path: `/api/plan-items/Phone/skips/2026-11-27?today=${TODAY}`,
    });
    await waitFor(() =>
      expect(screen.getByRole('button', { name: 'Skip it this month' })).toBeEnabled(),
    );

    await click('Link a payment');
    await fireEvent.click(sheet().getByRole('button', { name: /Shoe Shop/ }));
    await waitFor(() =>
      expect(previews.at(-1)).toEqual({
        change: 'link_plan_item',
        id: 'shoes',
        plan_item_id: 'Phone',
      }),
    );
    expect(writes).toHaveLength(1);
    await fireEvent.click(sheet().getByRole('button', { name: 'Link it' }));
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes[1]).toEqual({
      method: 'PUT',
      path: '/api/transactions/shoes/plan-item',
      body: { plan_item_id: 'Phone' },
    });
  });

  it('a late salary gives no amount a day, and the credit that was it starts the month', async () => {
    const credit = transaction('transfer', 'Acme Payroll', 300000, '2026-12-16');
    const month = lateDecember();
    const { writes } = await show({ open: { ...month, income: [...month.income, credit] } });
    expect(screen.getByText('27 NOV – OPEN · DAY 35 · SALARY LATE')).toBeInTheDocument();
    expect(row('Free now')).not.toHaveTextContent('a day');

    await click('It came to another account');
    expect(sheet().queryByRole('button', { name: /Acme Ltd/ })).not.toBeInTheDocument();
    await fireEvent.click(sheet().getByRole('button', { name: /Acme Payroll/ }));
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]?.path).toBe(`/api/period-starts/2026-12-16?today=${TODAY}`);
  });

  it('or the next month starts on a chosen day', async () => {
    const { writes } = await show({ open: lateDecember() });
    await click('Start January on a date');
    const day = screen.getByLabelText('First day');
    expect(day).toHaveAttribute('min', '2026-11-28');
    expect(day).toHaveAttribute('max', TODAY);
    await fireEvent.input(day, { target: { value: '2026-12-17' } });
    await click('Start on this day');
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]?.path).toBe(`/api/period-starts/2026-12-17?today=${TODAY}`);
  });

  it('the open month can start earlier: its start moves, no new month begins', async () => {
    const { writes } = await show({ open: december(), '2026-11-25': december() });
    await fireEvent.click(row('Income received'));
    expect(sheet().getByText('December started on 27 Nov.')).toBeInTheDocument();
    await fireEvent.click(sheet().getByRole('button', { name: 'Move the start' }));

    const move = within(screen.getByRole('dialog', { name: 'Move the start of December' }));
    expect(move.getByText(/November ends the day before/)).toBeInTheDocument();
    const day = move.getByLabelText('First day');
    expect(day).toHaveValue('2026-11-27');
    expect(day).toHaveAttribute('min', '2026-10-28');
    expect(day).toHaveAttribute('max', TODAY);
    // The day it already starts on moves nothing.
    expect(move.getByRole('button', { name: 'Move the start' })).toBeDisabled();

    await fireEvent.input(day, { target: { value: '2026-11-25' } });
    await fireEvent.click(move.getByRole('button', { name: 'Move the start' }));
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]).toEqual({
      method: 'PUT',
      path: `/api/period-starts/2026-11-25?today=${TODAY}`,
      body: { replaces: '2026-11-27' },
    });
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  });

  it('a closed month’s start moves too, up to its own last day', async () => {
    const { writes } = await show({ open: december(), '2026-10-27': november() });
    await click('Previous month: November');
    await screen.findByRole('heading', { name: 'November' });
    await fireEvent.click(row('Income received'));
    await fireEvent.click(sheet().getByRole('button', { name: 'Move the start' }));

    const move = within(screen.getByRole('dialog', { name: 'Move the start of November' }));
    const day = move.getByLabelText('First day');
    expect(day).not.toHaveAttribute('min');
    expect(day).toHaveAttribute('max', '2026-11-26');
    await fireEvent.input(day, { target: { value: '2026-10-30' } });
    await fireEvent.click(move.getByRole('button', { name: 'Move the start' }));
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]).toEqual({
      method: 'PUT',
      path: `/api/period-starts/2026-10-30?today=${TODAY}`,
      body: { replaces: '2026-10-27' },
    });
  });

  it('a regular credit is offered as the salary, and either answer is kept', async () => {
    const suggestion = {
      transaction_id: 'salary',
      payer: 'Acme Ltd',
      account: null,
      amount_minor: 300000,
      arrived_on: ['2026-11-27', '2026-10-27', '2026-09-28', '2026-08-27'],
    };
    const signals = { heavier: null, missing: [], coming_up: [], suggestion, cards: [] };
    const { writes } = await show({ open: december({ main_income: null, signals }) });
    expect(screen.getByText(/27 Nov, 27 Oct,? and 28 Sept?/)).toBeInTheDocument();

    await click('Yes, it is my salary');
    await waitFor(() => expect(screen.getByRole('button', { name: 'No' })).toBeEnabled());
    await click('No');
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes.map((w) => `${w.method} ${w.path}`)).toEqual([
      'PUT /api/main-income',
      'POST /api/main-income/declined',
    ]);
  });
});

describe('a salary the bank names no payer for', () => {
  const described = { payer: 'PAGAMENTO DE VENCIMENTO', account: 'Current account' };

  it('is offered by its description on its account', async () => {
    const suggestion = {
      ...described,
      transaction_id: 'salary',
      amount_minor: 300000,
      arrived_on: ['2026-11-27', '2026-10-27', '2026-09-28'],
    };
    const signals = { heavier: null, missing: [], coming_up: [], suggestion, cards: [] };
    await show({ open: december({ main_income: null, signals }) });
    expect(
      screen.getByText(/Credits “PAGAMENTO DE VENCIMENTO” on Current account brought/),
    ).toBeInTheDocument();
  });

  it('says what it recognises once it is the main income', async () => {
    const month = december();
    const main_income = {
      from_minor: 225000,
      to_minor: 300000,
      day: 27,
      arrived_on: ['2026-11-27'],
      ...described,
    };
    await show({ open: { ...month, main_income } });
    await fireEvent.click(row('Income received'));
    expect(
      screen.getByText(
        /Main income: credits “PAGAMENTO DE VENCIMENTO” on Current account · €2,250.00 – €3,000.00 · around the 27th/,
      ),
    ).toBeInTheDocument();
  });
});

describe('marking credits by hand', () => {
  it('any credit of the month can be pointed at as the salary', async () => {
    const credit = transaction('freelance', 'Studio North', 90000, '2026-12-05');
    const month = december({ main_income: null });
    const { writes } = await show({ open: { ...month, income: [credit] } });
    await fireEvent.click(row('Income received'));
    await click('Pick your salary');
    expect(screen.getByRole('dialog', { name: 'Which one is your salary?' })).toBeInTheDocument();
    await fireEvent.click(sheet().getByRole('button', { name: /Studio North/ }));
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]).toEqual({
      method: 'PUT',
      path: '/api/main-income',
      body: { transaction_id: 'freelance' },
    });
  });

  it('with a salary, another credit can take its place; the salary itself is not offered', async () => {
    const credit = transaction('bonus', 'Acme Payroll', 300000, '2026-12-10');
    const month = december();
    await show({ open: { ...month, income: [...month.income, credit] } });
    await fireEvent.click(row('Income received'));
    await click('It’s another one');
    expect(sheet().getByRole('button', { name: /Acme Payroll/ })).toBeInTheDocument();
    expect(sheet().queryByRole('button', { name: /Acme Ltd/ })).not.toBeInTheDocument();
  });

  it('money back on a bill can be linked to it from the income', async () => {
    const refund = transaction('back', 'Phone Co', 1500, '2026-12-12');
    const month = december({
      signals: { heavier: null, missing: ['Phone'], coming_up: [], suggestion: null, cards: [] },
    });
    month.items = month.items.map((i) => (i.id === 'Phone' ? { ...i, status: 'missing' } : i));
    const { writes } = await show({ open: { ...month, income: [...month.income, refund] } });
    await click('Link a payment');
    expect(sheet().getByText(/money that came back on it/)).toBeInTheDocument();
    expect(sheet().queryByRole('button', { name: /Acme Ltd/ })).not.toBeInTheDocument();
    await fireEvent.click(sheet().getByRole('button', { name: /Phone Co/ }));
    expect(writes).toHaveLength(0);
    await fireEvent.click(await sheet().findByRole('button', { name: 'Link it' }));
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]).toEqual({
      method: 'PUT',
      path: '/api/transactions/back/plan-item',
      body: { plan_item_id: 'Phone' },
    });
  });
});

it('a session that ended leads to the sign-in, and forgets the month', async () => {
  const { state } = await show({ open: december() });
  state.signedIn = false;
  await click('Previous month: November');
  expect(await screen.findByLabelText('Password')).toBeInTheDocument();
  expect(location.pathname).toBe('/sign-in');
  expect(screen.queryByText('Free now')).not.toBeInTheDocument();
});

describe('what does not come every month', () => {
  const COMING = {
    id: 'Car insurance',
    type: 'fixed' as const,
    name: 'Car insurance',
    amount_minor: 42000,
    due: { on: '2027-01-12', until: '2027-01-12' },
    put_aside_minor: 38500,
  };
  const NONE = { heavier: null, missing: [], coming_up: [], suggestion: null, cards: [] };
  const withItems = (change: Partial<Month> = {}) => {
    const month = december({ coming_next: [COMING], ...change });
    month.items = [...month.items, ...IN_DECEMBER];
    return month;
  };
  const TITLE = 'Coming up in January: Car insurance, €420.00 on 12 Jan.';

  it('is pointed out once in the last days, and stays closed', async () => {
    const open = withItems({ signals: { ...NONE, coming_up: ['Car insurance'] } });
    await show({ open });
    const said = screen.getByText(TITLE).closest('.mo-signal') as HTMLElement;
    expect(said).toHaveTextContent('January puts aside the last €35.00.');
    await fireEvent.click(within(said).getByRole('button', { name: 'Close' }));
    expect(screen.queryByText(TITLE)).toBeNull();
    expect(localStorage.getItem('rahvo-coming-seen')).toContain('Car insurance/2027-01-12');
  });

  it('is not pointed out before, but the detail of Fixed has it', async () => {
    await show({ open: withItems({ signals: NONE }) });
    expect(screen.queryByText(TITLE)).toBeNull();
    expect(row('Fixed')).toHaveTextContent('2 of 4 paid · €290.00 to come · 1 part put aside');
    await fireEvent.click(row('Fixed'));
    expect(sheet().getByText('Not every month')).toBeInTheDocument();
    expect(
      sheet().getByText('A part put aside · €385.00 of €420.00 · due 12 Jan'),
    ).toBeInTheDocument();
    expect(sheet().getByText('Coming up next month: Car insurance €420.00.')).toBeInTheDocument();
  });

  it('late, it can be linked, called off, or moved in the plan', async () => {
    const open = withItems({ signals: { ...NONE, missing: ['Dentist'] } });
    open.items = open.items.map((one) =>
      one.id === 'Dentist' ? { ...one, status: 'missing' } : one,
    );
    const { writes } = await show({ open });
    expect(screen.getByText('Dentist, planned on 21 Dec, isn’t paid yet.')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Link a payment' })).toBeInTheDocument();
    await click('It won’t happen');
    expect(sheet().getByText(/^It leaves the plan/)).toBeInTheDocument();
    await fireEvent.click(sheet().getByRole('button', { name: 'It won’t happen' }));
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]?.path).toBe(`/api/plan-items/Dentist/skips/2026-11-27?today=${TODAY}`);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await click('Move the date');
    expect(location.pathname).toBe('/plan');
  });
});

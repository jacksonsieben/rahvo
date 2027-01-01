import { AHEAD } from './plan/fixture';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../App.svelte';
import {
  Api,
  type Account,
  type Me,
  type Projection,
  type Spending,
  type TrendsView,
} from '../lib/api/client';
import { setLocale } from '../lib/i18n/index.svelte';
import { setHideAmounts } from '../lib/prefs.svelte';
import { go } from '../lib/router.svelte';
import { atClose, december, november, projection, trends, year } from './analytics/fixture';
import { december as openMonth, transaction, TODAY } from './month/fixture';

const ALEX: Me = {
  id: '00000000-0000-4000-8000-000000000001',
  name: 'Alex Doe',
  email: 'alex@example.com',
  initials: 'AD',
  is_admin: true,
  signed_in_with: null,
  email_confirmation: null,
};

function account(id: string, name: string, by_hand: boolean, tracked = true): Account {
  return {
    id,
    name,
    kind: 'checking',
    currency: 'EUR',
    by_hand,
    connection_id: null,
    tracked,
    iban: null,
    balance_minor: null,
    transactions: 3,
    last_booked_on: null,
    pending: 0,
    history_start: null,
    balance_off_minor: null,
    investment: null,
    card: null,
    shared: false,
    gaps: [],
  };
}

const PARKING = {
  id: 't6',
  account_id: 'main',
  manual: false,
  deleted: false,
  main_income: false,
  booked_on: '2026-12-09',
  amount_minor: -2000,
  currency: 'EUR',
  description: 'Parking',
  counterparty_name: 'Parking',
  flow: 'expense',
  plan_item_id: null,
  outside_plan: false,
  category_item_id: null,
  category: null,
  idle_category: null,
  transfer: null,
};

const TRANSPORT = {
  id: 'transport',
  built_in: true,
  name: 'Transport',
  kind: 'expense',
  parent: null,
  mark: 'half',
  hidden: false,
  archived_at: null,
  merged_into: null,
  transactions: 0,
  in_use: true,
  plan_item_id: null,
};

const PARKING_RULE = {
  payee: 'Parking',
  description: null,
  counterparty_iban: null,
  account_id: null,
  side: null,
  amount: null,
  days: null,
};

/** A server with one period per start asked for (`open` without one). */
function server(
  periods: Record<string, Spending | null>,
  trend: TrendsView = trends(),
  projected: Projection = projection(),
) {
  const paths: string[] = [];
  const asked: URLSearchParams[] = [];
  const writes: { path: string; body: unknown }[] = [];
  const fetchFn = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const url = new URL(String(input), 'http://localhost');
    if ((init?.method ?? 'GET') !== 'GET') {
      const body: unknown = JSON.parse(String(init?.body));
      if (url.pathname === '/api/category-rules/preview') {
        const month = { today: TODAY, currency: 'EUR', month: openMonth() };
        return Response.json({
          transactions: 0,
          moves: [],
          closed: [],
          narrows: false,
          before: month,
          after: month,
        });
      }
      writes.push({ path: url.pathname, body });
      return Response.json({
        before: [{ transaction_id: 't6', category: null }],
        rule: { id: 'parking', was: null },
        others: 0,
      });
    }
    paths.push(url.pathname);
    switch (url.pathname) {
      case '/api/analytics/trends':
        return Response.json(trend);
      case '/api/analytics/projection':
        return Response.json({ currency: 'EUR', projection: projected });
      case '/api/me':
        return Response.json(ALEX);
      case '/api/month':
        return Response.json({ today: TODAY, currency: 'EUR', month: openMonth() });
      case '/api/accounts':
        return Response.json([
          account('main', 'Main', false),
          account('cash', 'Cash', true),
          account('old', 'Old', false, false),
        ]);
      case '/api/transactions':
        return Response.json(url.searchParams.get('category') === 'none' ? [PARKING] : []);
      case '/api/plan-items/outlook':
        return Response.json(AHEAD);
      case '/api/instalments':
        return Response.json({ plans: [], declined: [] });
      case '/api/categories':
        return Response.json([TRANSPORT]);
      case '/api/transactions/t6/category-rules':
        return Response.json([PARKING_RULE]);
      case '/api/analytics/spending': {
        asked.push(url.searchParams);
        const from = url.searchParams.get('from') ?? 'open';
        const found = periods[url.searchParams.has('to') ? `${from}…` : from];
        if (found === undefined) {
          return Response.json({ error: { code: 'not_found', message: '' } }, { status: 404 });
        }
        return Response.json({ today: TODAY, currency: 'EUR', spending: found });
      }
      default:
        return Response.json([]);
    }
  });
  return { api: new Api('', fetchFn), asked, paths, writes };
}

async function show(...answers: Parameters<typeof server>) {
  const made = server(...answers);
  go('/analytics', { replace: true });
  render(App, { api: made.api, today: new Date(2026, 11, 18) });
  await screen.findByRole('heading', { level: 1, name: 'Analytics' });
  return made;
}

const row = (name: RegExp) => screen.findByRole('button', { name });

beforeEach(() => {
  localStorage.clear();
  setLocale('en');
  setHideAmounts(false);
  go('/', { replace: true });
});

afterEach(() => vi.restoreAllMocks());

describe('analytics', () => {
  it('shows the four lines and every category, the uncategorised too', async () => {
    await show({ open: december() });
    expect(await screen.findByText(/DECEMBER · 27 NOV – 26 DEC · DAY 22 OF 30/)).toBeVisible();
    const headline = screen.getByRole('region', { name: 'Spent so far' });
    expect(within(headline).getByRole('img', { name: '€1,200.00' })).toBeVisible();
    expect(headline).toHaveTextContent('usually €1,100.00 by day 22');
    expect(headline).toHaveTextContent('Day 22 of ~30');
    for (const line of ['Came in +€3,045.00', 'Spent −€1,200.00', 'Kept −€300.00']) {
      expect(within(headline).getByRole('button', { name: line })).toBeVisible();
    }
    expect(within(headline).getByRole('button', { name: 'Left €1,545.00' })).toBeVisible();
    expect(await row(/^Housing 67% −€800.00/)).toBeVisible();
    expect(await row(/^Eating out Above usual 13% · usually €80.00 by now/)).toBeVisible();
    expect(await row(/^Uncategorised 2% · 1 to categorise −€20.00/)).toBeVisible();
  });

  it('opens what is in a category, and Escape goes back to it', async () => {
    await show({ open: december() });
    const housing = await row(/^Housing/);
    housing.focus();
    await fireEvent.click(housing);
    const panel = await screen.findByRole('dialog', { name: 'Housing' });
    expect(housing).toHaveAttribute('aria-current', 'true');
    expect(panel).toHaveTextContent('67% of spending · usually €800.00 by day 22');
    expect(panel).toHaveTextContent('Housing, in none of them');
    expect(panel).toHaveTextContent(/Others.*−€12.34/);
    expect(
      within(panel).getByRole('img', { name: /July: €400.00.*December: €800.00/ }),
    ).toBeVisible();
    expect(panel).toHaveTextContent('* partial');
    const names = within(panel).getAllByText(/Example Homes|City Utilities/);
    // The counterparties, largest first, then the transactions, newest first.
    expect(names.map((name) => name.textContent?.trim())).toEqual([
      'Example Homes',
      'City Utilities',
      'City Utilities',
      'Example Homes',
    ]);
    await fireEvent.keyDown(document.body, { key: 'Escape' });
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(housing).toHaveFocus();
  });

  it('opens each line, and what is in no total', async () => {
    const gift = transaction('b1', 'Gift', -30000, '2026-12-10');
    await show({
      open: december({
        left_out: [{ currency: 'BRL', amount_minor: -30000, transactions: [gift] }],
      }),
    });
    await fireEvent.click(await row(/^Kept/));
    expect(await screen.findByRole('dialog', { name: 'Kept' })).toHaveTextContent(
      /Wise Jar\s*−€300.00/,
    );
    await fireEvent.click(await row(/^Came in/));
    expect(await screen.findByRole('dialog', { name: 'Came in' })).toHaveTextContent(
      /Other income\s*\+€45.00/,
    );
    await fireEvent.click(await row(/Also 1 transaction in BRL, −R\$300.00, not included/));
    expect(await screen.findByRole('dialog', { name: 'Not included' })).toHaveTextContent('Gift');
  });

  it('gives a category to a transaction that has none', async () => {
    const { asked, writes } = await show({ open: december() });
    await fireEvent.click(await row(/^Uncategorised/));
    await fireEvent.click(await row(/^Categorise: Parking/));
    const picker = await screen.findByRole('dialog', { name: /^Parking/ });
    // Escape closes only what is on top.
    await fireEvent.keyDown(document.body, { key: 'Escape' });
    expect(picker).not.toBeInTheDocument();
    expect(screen.getByRole('dialog', { name: 'Uncategorised' })).toBeVisible();

    await fireEvent.click(await row(/^Categorise: Parking/));
    await fireEvent.click(await row(/^Transport/));
    const offer = await screen.findByRole('dialog', { name: /^Parking/ });
    await waitFor(() => expect(offer).toHaveTextContent('From now on, payments to Parking'));
    expect(writes).toEqual([]);
    const before = asked.length;
    await fireEvent.click(await row(/^Save$/));
    await waitFor(() => expect(asked.length).toBeGreaterThan(before));
    expect(writes).toEqual([
      {
        path: '/api/transactions/t6/category',
        body: { category: 'transport', rule: PARKING_RULE },
      },
    ]);
    await waitFor(() => expect(screen.queryByRole('dialog', { name: /^Parking/ })).toBeNull());
    expect(screen.getByRole('dialog', { name: 'Uncategorised' })).toBeVisible();
  });

  it('moves to a closed period, which has landed', async () => {
    const { asked } = await show({ open: december(), '2026-10-27': november() });
    await fireEvent.click(await row(/^Previous period: November/));
    expect(await screen.findByRole('region', { name: 'Spent · November' })).toHaveTextContent(
      'usually €1,100.00 a period',
    );
    expect(screen.getByRole('region', { name: 'Where did it land?' })).toHaveTextContent('−€80.00');
    await fireEvent.click(await row(/^Next period: December/));
    await screen.findByRole('region', { name: 'Spent so far' });
    expect(asked.at(-1)?.get('from')).toBeNull();
  });

  it('picks a period and the accounts to look at', async () => {
    const { asked } = await show({ open: december(), '2026-10-27': november() });
    await fireEvent.click(await row(/^All accounts/));
    const picker = await screen.findByRole('dialog', { name: 'Periods and accounts' });
    // An untracked account counts nowhere.
    await waitFor(() => expect(within(picker).getAllByRole('checkbox')).toHaveLength(2));
    expect(within(picker).queryByRole('checkbox', { name: /Old/ })).toBeNull();
    await fireEvent.click(within(picker).getByRole('radio', { name: /November 2026/ }));
    await fireEvent.click(within(picker).getByRole('checkbox', { name: /Main/ }));
    await fireEvent.click(within(picker).getByRole('button', { name: 'Show' }));
    expect(await row(/^1 of 2 accounts/)).toBeVisible();
    expect(asked.at(-1)?.get('from')).toBe('2026-10-27');
    expect(asked.at(-1)?.getAll('account')).toEqual(['cash']);
  });

  it('has no end date while the salary is late', async () => {
    const { period } = openMonth();
    const late = {
      ...period,
      day: 35,
      days_left: null,
      expected: { on: '2026-12-27', from: '2026-12-26', to: '2026-12-28', late: true },
    };
    const close = atClose({ method: 'no_end_date', unplanned_to_come_minor: 0 });
    await show({ open: december({ period: late }) }, trends(), projection({ period: late, close }));
    expect(await screen.findByText(/27 NOV – OPEN · DAY 35 · SALARY LATE/)).toBeVisible();
    expect(screen.getByText(/the period has no end date yet. Projected to today/)).toBeVisible();
    await fireEvent.click(await row(/^How it is worked out/));
    expect(await screen.findByRole('dialog')).toHaveTextContent('the end date is unknown');
  });

  it('says how long until there is a usual, and marks a partial period', async () => {
    await show({
      open: december({ usual_minor: null, usual_needs: 2 }),
      '2026-10-27': november({ usual_minor: null, usual_needs: 3, partial: true }),
    });
    expect(await screen.findByText(/no usual yet: 2 more periods to close/)).toBeVisible();
    await fireEvent.click(await row(/^Previous period/));
    expect(await screen.findByText(/left out of every usual/)).toBeVisible();
    expect(screen.getByText(/CLOSED · PARTIAL/)).toBeVisible();
  });

  it('goes back to the open period when the one asked for is gone', async () => {
    const { asked } = await show({ open: december() });
    await fireEvent.click(await row(/^Previous period/));
    await waitFor(() => expect(asked).toHaveLength(3));
    expect(asked.at(-1)?.get('from')).toBeNull();
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('hides every amount', async () => {
    setHideAmounts(true);
    await show({ open: december() });
    await fireEvent.click(await row(/^Housing/));
    await screen.findByRole('dialog', { name: 'Housing' });
    expect(document.body).not.toHaveTextContent('800');
    expect(document.body.innerHTML).not.toContain('800.00');
  });

  it('is empty before the first transaction', async () => {
    await show({ open: null });
    expect(await screen.findByRole('heading', { name: 'Nothing to look at yet' })).toBeVisible();
  });
});

const region = (name: string) => screen.findByRole('region', { name });

describe('the trend', () => {
  it('draws the last periods, the open one up to its projection', async () => {
    await show({ open: december(), '2026-10-27': november() });
    const trend = await region('Is it changing?');
    const bars = within(within(trend).getByRole('group')).getAllByRole('button');
    expect(bars.map((bar) => bar.getAttribute('aria-label'))).toEqual([
      'July: €400.00 · partial',
      'August: €1,100.00',
      'September: €1,050.00',
      'October: €1,150.00',
      'November: €1,100.00',
      'December: €1,200.00 so far · about €1,430.00 at close',
    ]);
    expect(bars[5]).toHaveTextContent('€1.4k?');
    expect(bars[0]).toHaveTextContent('€400');
    expect(bars[5]).toHaveAttribute('aria-current', 'true');
    expect(trend).toHaveTextContent('pale: December at close, estimate (?)');
    expect(trend).toHaveTextContent('the usual for a whole period, €1.1k');
    await fireEvent.click(await row(/^November: €1,100.00/));
    expect(await region('Spent · November')).toBeVisible();
    expect(await row(/^November: €1,100.00/)).toHaveAttribute('aria-current', 'true');
  });

  it('says which categories are above and below their usual', async () => {
    const open = december();
    Object.assign(open.categories[3] ?? {}, { usual_minor: 6000, below_usual: true });
    await show({ open });
    const trend = await region('Is it changing?');
    expect(trend).toHaveTextContent(
      /Above their usual\s*Eating out €150.00 so far, usually €80.00 by now\s*\+88%/,
    );
    expect(trend).toHaveTextContent(
      /Below their usual\s*Health €30.00 so far, usually €60.00 by now\s*−50%/,
    );
  });

  it('has a table of the categories, whose cells open them in their period', async () => {
    // Only wide screens show it.
    const { matchMedia } = window;
    vi.spyOn(window, 'matchMedia').mockImplementation((media) =>
      Object.assign(matchMedia(media), { matches: media.includes('1100px') }),
    );
    const { asked } = await show({ open: december(), '2026-10-27': november() });
    await fireEvent.click(await row(/^Housing, November: €800.00/));
    expect(await screen.findByRole('dialog', { name: 'Housing' })).toHaveTextContent('November');
    expect(asked.at(-1)?.get('from')).toBe('2026-10-27');
  });
});

describe('the projection', () => {
  it('says what is free at close, and how it is worked out', async () => {
    await show({ open: december() });
    const landing = await region('Where will it land?');
    expect(landing).toHaveTextContent('€52.70');
    expect(landing).toHaveTextContent('spent at close about €1,430.00');
    expect(landing).toHaveTextContent('your usual unplanned spending after day 22');
    expect(within(landing).queryByText('Rough')).toBeNull();
    await fireEvent.click(await row(/^How it is worked out/));
    const method = await screen.findByRole('dialog', { name: 'How it is worked out' });
    for (const line of [
      /Spent so far\s*−€1,200.00/,
      /Fixed still to come\s*−€120.00/,
      /Envelopes still to come\s*−€50.00/,
      /Usual unplanned, day 23 to 30\s*−€60.00/,
      /Spent at close\s*−€1,430.00/,
      /Free now \(the month\)\s*€112.70/,
      /Saving still to come \(€100.00\) goes to Kept/,
    ]) {
      expect(method).toHaveTextContent(line);
    }
  });

  it('is rough while there is little history', async () => {
    const close = atClose({ method: 'pace' });
    await show(
      { open: december({ usual_minor: null, usual_needs: 1 }) },
      trends({ usual_minor: null }),
      projection({ close }),
    );
    const landing = await region('Where will it land?');
    expect(landing).toHaveTextContent('Rough');
    expect(landing).toHaveTextContent('fewer than 3 periods have closed');
    const trend = await region('Is it changing?');
    expect(trend).toHaveTextContent('needs at least 3: 1 more to go');
    expect(trend).toHaveTextContent('no usual line yet');
    await fireEvent.click(await row(/^How it is worked out/));
    expect(await screen.findByRole('dialog')).toHaveTextContent('€88.00 ÷ 22 × 8');
  });

  it('says nothing in the first days', async () => {
    const period = { ...projection().period, day: 3 };
    const { year } = projection();
    await show(
      { open: december({ period }) },
      trends(),
      projection({ period, close: null, year: { ...year, projected: null } }),
    );
    const landing = await region('Where will it land?');
    expect(landing).toHaveTextContent('a projection starts on day 5. Today is day 3.');
    expect(landing).toHaveTextContent(/Projected, estimate\s*—/);
    expect(await row(/^December: €1,200.00 so far$/)).toBeVisible();
  });

  it('needs every account', async () => {
    const { paths } = await show({ open: december() });
    await fireEvent.click(await row(/^All accounts/));
    await fireEvent.click(await screen.findByRole('checkbox', { name: /Main/ }));
    paths.length = 0;
    await fireEvent.click(screen.getByRole('button', { name: 'Show' }));
    expect(await screen.findByText(/Choose all accounts to see it/)).toBeVisible();
    expect(paths).not.toContain('/api/analytics/projection');
  });
});

describe('several periods', () => {
  async function pick(name: RegExp) {
    await fireEvent.click(await row(/^This period/));
    await fireEvent.click(await screen.findByRole('radio', { name }));
    await fireEvent.click(screen.getByRole('button', { name: 'Show' }));
  }

  it('adds up the last ones, without a usual', async () => {
    const { recent } = december();
    const added = recent.slice(-3).map(({ start, month }) => ({ start, month }));
    const { asked } = await show({
      open: december(),
      '2026-09-27…': december({ added, spent_minor: 350000, usual_minor: null, usual_needs: 0 }),
    });
    await pick(/Last 3 Oct – Dec, added up/);
    const headline = await region('Spent · Oct – Dec · so far');
    expect(headline).toHaveTextContent('3 periods added up');
    expect(headline).toHaveTextContent('Sums, never averages');
    expect(asked.at(-1)?.get('to')).toBe(TODAY);
    expect(screen.getByText('ADDED UP: 3 PERIODS, DECEMBER SO FAR')).toBeVisible();
    expect(screen.queryByRole('button', { name: /^Previous period/ })).toBeNull();
    expect(screen.queryByRole('region', { name: 'Where will it land?' })).toBeNull();
    await fireEvent.click(await row(/^Housing/));
    const panel = await screen.findByRole('dialog', { name: 'Housing' });
    expect(panel).toHaveTextContent('Oct – Dec · so far');
    expect(panel).not.toHaveTextContent('usual');
    // Back to one of them.
    await fireEvent.click(await row(/^December: /));
    expect(await region('Spent so far')).toBeVisible();
    expect(asked.at(-1)?.get('to')).toBeNull();
  });

  it('shows the year, so far and projected', async () => {
    await show({ open: december(), '2026-06-27…': year() });
    await fireEvent.click(await row(/^The year 2026/));
    const hero = await region('Kept this year, so far');
    expect(within(hero).getByRole('img', { name: '€12,000.00' })).toBeVisible();
    expect(hero).toHaveTextContent('€11,770.00 projected at year end');
    const lines = await region('The four lines');
    expect(lines).toHaveTextContent(/Spent\s*−€6,000.00\s*−€6,230.00/);
    expect(lines).toHaveTextContent(/Kept this year\s*€12,000.00\s*€11,770.00/);
    expect(lines).toHaveTextContent('27 Jun 2026 to about 26 Dec 2026');
    expect(lines).toHaveTextContent('July is partial');
    expect(lines).toHaveTextContent('Projected is lower than so far');
    expect(lines).toHaveTextContent('Not projected: yearly bills outside the plan.');
    expect(screen.getByText(/^2026 · THE PERIODS NAMED AFTER ITS MONTHS/)).toBeVisible();
    await fireEvent.click(within(lines).getByRole('button', { name: 'Kept' }));
    expect(await screen.findByRole('dialog', { name: 'Kept' })).toHaveTextContent('Jul – Dec');
  });

  it('says what the periods to come are projected from', async () => {
    const { year: ahead } = projection();
    const to_come = 2;
    const projected_to_come = {
      came_in_minor: 600000,
      spent_minor: 220000,
      kept_minor: 60000,
      left_minor: 320000,
    };
    const answers = { open: december(), '2026-06-27…': year() };
    await show(answers, trends(), projection({ year: { ...ahead, to_come, projected_to_come } }));
    await pick(/The year/);
    expect(await region('The four lines')).toHaveTextContent(
      'Then 2 periods to come, by your plan and your usual: €6,000.00 in, €2,200.00 spent, €600.00 kept.',
    );
  });

  it('projects no year without a main income', async () => {
    const { year: ahead } = projection();
    const none = { ...ahead, to_come: 2, projected: null, projected_to_come: null };
    await show({ open: december(), '2026-06-27…': year() }, trends(), projection({ year: none }));
    await pick(/The year/);
    const lines = await region('The four lines');
    expect(lines).toHaveTextContent('Confirm your salary in the month');
    expect(lines).not.toHaveTextContent('Not projected: yearly bills');
  });
});

describe('where it went, on the month', () => {
  it('shows the three largest and the rest, and leads to the analytics', async () => {
    const { api } = server({ '2026-11-27': december(), open: december() });
    render(App, { api, today: new Date(2026, 11, 18) });
    const section = await screen.findByRole('region', { name: 'Where it went' });
    expect(section).toHaveTextContent('Spent so far €1,200.00');
    expect(within(section).getAllByRole('listitem')).toHaveLength(4);
    expect(section).toHaveTextContent(/The rest\s*2 categories · 4%\s*−€50.00/);
    await fireEvent.click(within(section).getByRole('button', { name: /^Groceries/ }));
    expect(await screen.findByRole('dialog', { name: 'Groceries' })).toBeVisible();
    expect(location.pathname).toBe('/analytics');
  });
});

describe('what is coming that does not come every month', () => {
  it('is listed by month, the open one left out, and leads to the plan', async () => {
    await show({ open: december() });
    const title = await screen.findByRole('heading', { name: 'Coming up' });
    const coming = within(title.closest('section') as HTMLElement);
    const months = coming.getAllByRole('heading', { level: 3 }).map((one) => one.textContent);
    expect(months).toEqual(['January', 'February', 'April']);
    const rows = coming.getAllByRole('listitem');
    expect(rows[0]).toHaveTextContent('Car insurance');
    expect(rows[0]).toHaveTextContent('Every year · 12 Jan · €385.00 put aside');
    expect(rows[1]).toHaveTextContent('Around then · about every 6–8 weeks');
    await fireEvent.click(coming.getByRole('link', { name: 'Plan' }));
    expect(location.pathname).toBe('/plan');
  });
});

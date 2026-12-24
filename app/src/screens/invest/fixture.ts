/* An invented investment account for the tests, on 16 Dec 2026. */
import type {
  DividendYear,
  HoldingHistory,
  InvestmentAccount,
  InvestmentMovement,
} from '../../lib/api/client';

export function moved(
  id: string,
  change: Partial<InvestmentMovement> & Pick<InvestmentMovement, 'kind' | 'amount_minor'>,
): InvestmentMovement {
  return {
    id,
    booked_on: '2026-12-10',
    name: null,
    quantity: null,
    counts: 'inside',
    other_account: null,
    ...change,
  };
}

export function investment(change: Partial<InvestmentAccount> = {}): InvestmentAccount {
  return {
    account_id: 'i1',
    currency: 'EUR',
    worth: {
      read_at: '2026-12-16T14:00:00Z',
      total_minor: 834_063,
      cash_minor: 14_235,
      invested_minor: 819_828,
      cost_minor: 775_350,
    },
    cash_check: {
      checked_at: '2026-12-16T14:00:00Z',
      reported_minor: 14_235,
      off_minor: 0,
      matched: null,
      since: [],
    },
    put_in_minor: 800_000,
    taken_out_minor: 25_000,
    history_start: '2026-02-03',
    over_time: [
      { on: '2026-12-02', worth_minor: null, put_in_minor: 765_000 },
      { on: '2026-12-09', worth_minor: 820_000, put_in_minor: 765_000 },
      { on: '2026-12-16', worth_minor: 834_063, put_in_minor: 775_000 },
    ],
    holdings: [
      {
        ticker: 'VWRLa_EQ',
        symbol: 'VWRL',
        isin: 'IE00B3RBWM25',
        name: 'Vanguard FTSE All-World',
        quantity: '37.32',
        price: '135.504',
        price_currency: 'EUR',
        value_minor: 744_189,
        cost_minor: 704_110,
        held_since: '2026-02-05',
      },
      {
        ticker: 'AAPL_US_EQ',
        symbol: 'AAPL',
        isin: 'US0378331005',
        name: 'Apple',
        quantity: '3.5',
        price: '228.8',
        price_currency: 'USD',
        value_minor: 75_639,
        cost_minor: 71_240,
        held_since: '2026-03-12',
      },
    ],
    movements: [
      moved('w', {
        kind: 'withdrawal',
        amount_minor: -25_000,
        counts: 'taken_from_savings',
        other_account: 'Checking',
      }),
      moved('d', {
        kind: 'deposit',
        amount_minor: 10_000,
        counts: 'saving',
        other_account: 'Checking',
      }),
      moved('v', { kind: 'dividend', amount_minor: 1_847, name: 'Vanguard', quantity: '37.32' }),
      moved('u', { kind: 'deposit', amount_minor: 5_000, counts: 'unmatched' }),
      moved('t', { kind: 'transfer', amount_minor: 2_000, counts: 'transfer' }),
      moved('f', { kind: 'fee', amount_minor: -50 }),
    ],
    ...change,
  };
}

export const APPLE: HoldingHistory = {
  fills: Array.from({ length: 7 }, (_, i) => ({
    id: `f${i}`,
    at: `2026-0${9 - i}-12T10:00:00Z`,
    side: i === 0 ? ('sell' as const) : ('buy' as const),
    corporate: false,
    quantity: '0.5',
    price: '228.8',
    price_currency: 'USD',
    amount_minor: i === 0 ? 10_000 : -10_000 - i,
    fx_fee_minor: i === 1 ? 15 : 0,
    other_fees_minor: 0,
  })),
  dividends: [moved('a', { kind: 'dividend', amount_minor: 84, name: 'Apple', quantity: '1' })],
};

export function received(year: number): DividendYear {
  const now = year === 2026;
  return {
    year,
    years: [2026, 2025],
    currency: 'EUR',
    total_minor: now ? 2_109 : 0,
    holdings: now ? [{ name: 'Vanguard', symbol: 'VWRL', payments: 1, amount_minor: 1_847 }] : [],
    interest_minor: now ? 262 : 0,
    payments: now
      ? [
          moved('v', { kind: 'dividend', amount_minor: 1_847, name: 'Vanguard' }),
          moved('i', { kind: 'interest', amount_minor: 262 }),
        ]
      : [],
  };
}

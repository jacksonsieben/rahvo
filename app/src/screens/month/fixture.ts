/* An invented December for the tests: salary on 27 Nov, the next on 27 Dec. */
import type { Month, MonthItem, MonthTransaction } from '../../lib/api/client';

export const TODAY = '2026-12-18';

export function transaction(
  id: string,
  name: string,
  amount_minor: number,
  booked_on: string,
  main_income = false,
  change: Partial<MonthTransaction> = {},
): MonthTransaction {
  return {
    id,
    name,
    amount_minor,
    booked_on,
    account: 'Everyday',
    main_income,
    category: null,
    other_side: null,
    instalment: null,
    ...change,
  };
}

export function item(id: string, type: MonthItem['type'], rest: Partial<MonthItem>): MonthItem {
  return {
    id,
    type,
    name: id,
    planned_minor: 0,
    actual_minor: 0,
    counted_minor: 0,
    over_minor: 0,
    status: 'paid',
    due_on: null,
    last_payment_on: null,
    payments: [],
    ...rest,
  };
}

export function december(change: Partial<Month> = {}): Month {
  return {
    period: {
      start: '2026-11-27',
      end: '2026-12-26',
      month: '2026-12-01',
      ending: 'salary',
      days: 30,
      day: 22,
      days_left: 9,
      expected: { on: '2026-12-27', from: '2026-12-26', to: '2026-12-28', late: false },
      start_set: false,
    },
    previous: {
      start: '2026-10-27',
      end: '2026-11-26',
      month: '2026-11-01',
      result_minor: -8000,
      carry: { kind: 'all' },
    },
    next: null,
    just_closed: false,
    cascade: {
      income_minor: 300000,
      carried_minor: -8000,
      fixed_minor: 120000,
      instalments_minor: 0,
      saving_minor: 30000,
      taken_from_savings_minor: 0,
      variable_minor: 60000,
      free_to_spend_minor: 82000,
      unplanned_minor: 25030,
      overrun_minor: 2000,
      pending_minor: 0,
      pending_count: 0,
      free_now_minor: 54970,
      per_day_minor: 6107,
    },
    income: [transaction('salary', 'Acme Ltd', 300000, '2026-11-27', true)],
    instalments: [],
    committed_next: null,
    coming_next: [],
    items: [
      item('Rent', 'fixed', {
        planned_minor: 100000,
        actual_minor: 102000,
        counted_minor: 100000,
        over_minor: 2000,
        last_payment_on: '2026-12-01',
        due_on: '2026-12-01',
        payments: [transaction('rent', 'Landlord', -102000, '2026-12-01')],
      }),
      item('Phone', 'fixed', {
        planned_minor: 20000,
        counted_minor: 20000,
        status: 'due',
        due_on: '2026-12-22',
      }),
      item('Emergency fund', 'saving', {
        planned_minor: 30000,
        actual_minor: 30000,
        counted_minor: 30000,
        last_payment_on: '2026-11-28',
        payments: [transaction('jar', 'Savings jar', -30000, '2026-11-28')],
      }),
      item('Groceries', 'variable', {
        planned_minor: 60000,
        actual_minor: 41000,
        counted_minor: 60000,
        status: 'envelope',
        payments: [
          transaction('g1', 'Market', -9000, '2026-11-29'),
          transaction('g2', 'Bakery', -2000, '2026-12-03'),
          transaction('g3', 'Market', -12000, '2026-12-06'),
          transaction('g4', 'Grocer', -8000, '2026-12-10'),
          transaction('g5', 'Market', -10000, '2026-12-15'),
        ],
      }),
    ],
    other_saving: [],
    taken_from_savings: [],
    left_invested: [],
    unplanned: [transaction('shoes', 'Shoe Shop', -25030, '2026-12-12')],
    categories: [],
    signals: { heavier: null, missing: [], coming_up: [], suggestion: null, cards: [] },
    main_income: {
      payer: 'Acme Ltd',
      account: null,
      from_minor: 300000,
      to_minor: 300000,
      day: 27,
      arrived_on: ['2026-10-27', '2026-11-27'],
    },
    other_currencies: 0,
    gaps: [],
    ...change,
  };
}

/** November, closed: −€80.00. */
export function november(): Month {
  const month = december();
  return december({
    period: {
      ...month.period,
      start: '2026-10-27',
      end: '2026-11-26',
      month: '2026-11-01',
      ending: 'closed',
      days: 31,
      day: null,
      days_left: null,
      expected: null,
    },
    previous: null,
    next: { start: '2026-11-27', month: '2026-12-01' },
    cascade: {
      ...month.cascade,
      carried_minor: null,
      free_now_minor: -8000,
      per_day_minor: null,
    },
  });
}

/** December with the salary a few days overdue. */
export function lateDecember(change: Partial<Month> = {}): Month {
  const month = december();
  return december({
    period: {
      ...month.period,
      end: '2026-12-31',
      day: 35,
      days_left: null,
      expected: { on: '2026-12-27', from: '2026-12-26', to: '2026-12-28', late: true },
    },
    cascade: { ...month.cascade, per_day_minor: null },
    ...change,
  });
}

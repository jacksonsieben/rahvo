/* An invented December for the tests of analytics, 22 days in. */
import type { CategorySpending, MonthTransaction, Spending } from '../../lib/api/client';
import { december as month, transaction } from '../month/fixture';

export function category(
  id: string | null,
  name: string | null,
  transactions: MonthTransaction[],
  change: Partial<CategorySpending> = {},
): CategorySpending {
  const spent_minor = transactions.reduce((sum, tx) => sum - tx.amount_minor, 0);
  return {
    category: id,
    name,
    spent_minor,
    usual_minor: spent_minor,
    above_usual: false,
    parts: [],
    counterparties: transactions.map((tx) => ({ name: tx.name, amount_minor: -tx.amount_minor })),
    others_minor: null,
    recent_minor: [0, 0, 0, 0, 0, spent_minor],
    transactions,
    ...change,
  };
}

export function december(change: Partial<Spending> = {}): Spending {
  const starts = ['06-27', '07-27', '08-27', '09-27', '10-27', '11-27'];
  const recent = starts.map((start, i) => ({
    start: `2026-${start}`,
    month: `2026-${String(i + 7).padStart(2, '0')}-01`,
    partial: i === 0,
  }));
  return {
    period: month().period,
    partial: false,
    previous: { start: '2026-10-27', month: '2026-11-01' },
    next: null,
    periods: [...recent].reverse().map(({ start, month }) => ({ start, month })),
    came_in_minor: 304500,
    main_income_minor: 300000,
    other_income_minor: 4500,
    spent_minor: 120000,
    kept_minor: 30000,
    left_minor: 154500,
    usual_minor: 110000,
    usual_needs: 0,
    categories: [
      category(
        'housing',
        'Housing',
        [
          transaction('t1', 'Example Homes', -70000, '2026-12-01'),
          transaction('t2', 'City Utilities', -10000, '2026-12-03'),
        ],
        {
          parts: [
            { category: 'rent', name: 'Rent', own: false, spent_minor: 70000 },
            { category: 'housing', name: 'Housing', own: true, spent_minor: 10000 },
          ],
          others_minor: 1234,
          recent_minor: [40000, 80000, 80000, 80000, 80000, 80000],
        },
      ),
      category('groceries', 'Groceries', [
        transaction('t3', 'Corner Market', -20000, '2026-12-05'),
      ]),
      category('eating_out', 'Eating out', [transaction('t4', 'Blue Cafe', -15000, '2026-12-06')], {
        usual_minor: 8000,
        above_usual: true,
      }),
      category('health', 'Health', [transaction('t5', 'Pharmacy', -3000, '2026-12-08')]),
      category(null, null, [transaction('t6', 'Parking', -2000, '2026-12-09')]),
    ],
    recent,
    income: [
      transaction('i1', 'Northwind Ltd', 300000, '2026-11-27', true),
      transaction('i2', 'Marketplace sale', 4500, '2026-12-08'),
    ],
    kept: [{ name: 'Wise Jar', amount_minor: 30000 }],
    kept_transactions: [transaction('k1', 'Wise Jar', -30000, '2026-11-28')],
    left_out: [],
    ...change,
  };
}

export function november(change: Partial<Spending> = {}): Spending {
  const { expected, ...period } = month().period;
  return december({
    period: {
      ...period,
      start: '2026-10-27',
      end: '2026-11-26',
      month: '2026-11-01',
      ending: 'closed',
      days: 31,
      day: null,
      days_left: null,
      expected: expected && null,
    },
    previous: { start: '2026-09-27', month: '2026-10-01' },
    next: { start: '2026-11-27', month: '2026-12-01' },
    left_minor: -8000,
    ...change,
  });
}

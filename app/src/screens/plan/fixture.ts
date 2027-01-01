/* Invented plan items that don't come every month, seen from December 2026. */
import type {
  MonthItem,
  Occurrence,
  PlanItem,
  PlanItemOutlook,
  PlanItemVersion,
  PlanOutlook,
  Repeat,
} from '../../lib/api/client';
import { item } from '../month/fixture';

const MONTHS = Array.from({ length: 12 }, (_, at) => {
  const day = (month: number, date: number) =>
    new Date(Date.UTC(2026, month, date)).toISOString().slice(0, 10);
  return { start: day(10 + at, 27), month: day(11 + at, 1) };
});

/** No item but those of every month. */
export const NOTHING_AHEAD: PlanOutlook = { months: MONTHS, items: [], finished: [] };

function falls(
  month: number | null,
  on: string,
  until: string,
  amount_minor: number,
  rest: Partial<Occurrence> = {},
): Occurrence {
  return { month, due: { on, until }, amount_minor, paid: false, put_aside_minor: 0, ...rest };
}

const INSURANCE = falls(1, '2027-01-12', '2027-01-12', 42000, { put_aside_minor: 38500 });
const DENTIST = falls(0, '2026-12-21', '2026-12-21', 9000);
const BARBER = falls(2, '2027-01-27', '2027-02-10', 2200);

export const REPEATS = {
  insurance: { kind: 'every_months', every: 12, on: '2027-01-12' },
  barber: { kind: 'about_weeks', every: 6, to: 8, on: '2026-10-28' },
  dentist: { kind: 'once', on: '2026-12-21' },
} satisfies Record<string, Repeat>;

function ahead(
  id: string,
  repeat: Repeat,
  amount_minor: number,
  occurrences: Occurrence[],
  rest: Partial<PlanItemOutlook> = {},
): PlanItemOutlook {
  return {
    id,
    type: 'fixed',
    name: id,
    repeat,
    spread: false,
    amount_minor,
    last_paid_on: null,
    next: occurrences.find(({ paid }) => !paid) ?? null,
    occurrences,
    parts_minor: MONTHS.map(() => 0),
    ...rest,
  };
}

/** A yearly insurance, a barber paid in December, and a dentist once. */
export const AHEAD: PlanOutlook = {
  months: MONTHS,
  items: [
    ahead('Car insurance', REPEATS.insurance, 42000, [INSURANCE], {
      spread: true,
      parts_minor: MONTHS.map(() => 3500),
    }),
    ahead(
      'Barber',
      REPEATS.barber,
      2200,
      [
        falls(0, '2026-12-09', '2026-12-23', 2200, { paid: true }),
        BARBER,
        falls(4, '2027-03-17', '2027-03-31', 2200),
      ],
      { last_paid_on: '2026-12-16' },
    ),
    ahead('Dentist', REPEATS.dentist, 9000, [DENTIST]),
  ],
  finished: [],
};

function planned(name: string, amount_minor: number, repeat: Repeat, spread: boolean): PlanItem {
  const version: PlanItemVersion = {
    applies_from: '2026-08-27',
    name,
    amount_minor,
    due_day: null,
    active: true,
    categories: [],
    account_id: null,
    repeat,
    spread,
  };
  return { id: name, type: 'fixed', versions: [version] };
}

export const APART: PlanItem[] = [
  planned('Car insurance', 42000, REPEATS.insurance, true),
  planned('Barber', 2200, REPEATS.barber, false),
  planned('Dentist', 9000, REPEATS.dentist, false),
];

const NO_PART = { until: null, before_minor: 0, part: null, next: null, last_paid_on: null };

/** The same three in December's month. */
export const IN_DECEMBER: MonthItem[] = [
  item('Car insurance', 'fixed', {
    planned_minor: 3500,
    counted_minor: 3500,
    status: 'put_aside',
    due_on: '2027-01-12',
    rhythm: {
      ...NO_PART,
      repeat: REPEATS.insurance,
      amount_minor: 42000,
      part: { amount_minor: 3500, put_aside_minor: 38500, due: INSURANCE.due },
      next: INSURANCE.due,
    },
  }),
  item('Barber', 'fixed', {
    planned_minor: 2200,
    actual_minor: 2200,
    counted_minor: 2200,
    due_on: '2026-12-09',
    last_payment_on: '2026-12-16',
    payments: [],
    rhythm: {
      ...NO_PART,
      repeat: REPEATS.barber,
      amount_minor: 2200,
      until: '2026-12-23',
      next: BARBER.due,
      last_paid_on: '2026-12-16',
    },
  }),
  item('Dentist', 'fixed', {
    planned_minor: 9000,
    counted_minor: 9000,
    status: 'due',
    due_on: '2026-12-21',
    rhythm: {
      ...NO_PART,
      repeat: REPEATS.dentist,
      amount_minor: 9000,
      until: '2026-12-21',
    },
  }),
];

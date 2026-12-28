import { describe, expect, it } from 'vitest';
import type { Category, PlanItem } from './api/client';
import {
  categoryBody,
  countOf,
  coveredElsewhere,
  emptyCategory,
  totalOf,
  treeOf,
} from './categories';

const category = (id: string, rest: Partial<Category> = {}): Category => ({
  id,
  built_in: true,
  name: id,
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
const ALL = [
  category('leisure'),
  category('travel', { parent: 'leisure' }),
  category('films', { parent: 'leisure', built_in: false }),
  category('health'),
  category('salary', { kind: 'income' }),
];
const names = (categories: Category[], kind: 'expense' | 'income' = 'expense') =>
  treeOf(categories, kind).map(({ parent, children }) =>
    [parent.id, ...children.map(({ id }) => id)].join(' > '),
  );

describe('the categories to offer', () => {
  it('are of one kind, each with its children', () => {
    expect(names(ALL)).toEqual(['leisure > travel > films', 'health']);
    expect(names(ALL, 'income')).toEqual(['salary']);
  });

  it('leave out the hidden, archived and merged ones', () => {
    const away = [
      category('a', { hidden: true }),
      category('b', { archived_at: '2026-12-01T10:00:00Z' }),
      category('c', { archived_at: '2026-12-01T10:00:00Z', merged_into: 'health' }),
    ];
    expect(names([...ALL, ...away])).toEqual(names(ALL));
  });

  it('keep the person’s own ones when the category around them is hidden', () => {
    const hidden = ALL.map((one) =>
      one.id === 'leisure' || one.id === 'travel' ? { ...one, hidden: true } : one,
    );
    expect(names(hidden)).toEqual(['films', 'health']);
  });
});

it('a count has the children’s in it', () => {
  const used = ALL.map((one, i) => ({ ...one, transactions: i + 1 }));
  expect(countOf(used, 'leisure')).toBe(6);
  expect(countOf(used, 'health')).toBe(4);
});

it('a total has the children’s in it', () => {
  const month = {
    categories: [
      { category: 'leisure', total_minor: 100 },
      { category: 'travel', total_minor: 20 },
      { category: 'health', total_minor: 3 },
    ],
  };
  expect(totalOf(month, ALL, 'leisure')).toBe(120);
  expect(totalOf(month, ALL, 'travel')).toBe(20);
  expect(totalOf(null, ALL, 'travel')).toBe(0);
});

describe('covered by another plan item', () => {
  const item = (id: string, categories: string[], applies_from = '2026-08-27'): PlanItem => ({
    id,
    type: 'variable',
    versions: [
      {
        applies_from,
        name: id,
        amount_minor: 100,
        due_day: null,
        active: true,
        categories,
        account_id: null,
      },
    ],
  });
  const by = (id: string, items: PlanItem[], except: string | null = null) =>
    coveredElsewhere(id, except, items, ALL, '2026-11-27')?.id;

  it('by itself, through its parent or through a child', () => {
    const items = [item('fun', ['leisure'])];
    expect(by('leisure', items)).toBe('fun');
    expect(by('travel', items)).toBe('fun');
    expect(by('health', items)).toBeUndefined();
    expect(by('leisure', [item('trips', ['travel'])])).toBe('trips');
    // A sister is not in the way.
    expect(by('films', [item('trips', ['travel'])])).toBeUndefined();
  });

  it('not by the item itself, and also by one that starts next month', () => {
    expect(by('leisure', [item('fun', ['leisure'])], 'fun')).toBeUndefined();
    expect(by('leisure', [item('fun', ['leisure'], '2026-12-27')])).toBe('fun');
  });
});

it('a new category at the top level has no parent', () => {
  expect(categoryBody({ ...emptyCategory(), name: ' Pets ' })).toEqual({
    name: 'Pets',
    kind: 'expense',
    parent: null,
    mark: 'half',
  });
});

import { beforeEach, describe, expect, it } from 'vitest';
import type { PlanItem, PlanItemVersion, Transaction } from '../api/client';
import { setLocale } from '../i18n/index.svelte';
import {
  bodyOf,
  checkAccount,
  checkItem,
  checkTransaction,
  itemState,
  transactionBody,
  transactionDraft,
  withVersion,
  type TransactionDraft,
} from './draft';

const version = (applies_from: string, rest: Partial<PlanItemVersion> = {}): PlanItemVersion => ({
  applies_from,
  name: 'Item',
  amount_minor: 1000,
  due_day: null,
  active: true,
  ...rest,
});
const item = (id: string, type: PlanItem['type'], ...versions: PlanItemVersion[]): PlanItem => ({
  id,
  type,
  versions,
});
const ITEMS = [
  item('food', 'variable', version('2026-01-01')),
  item('fund', 'saving', version('2026-01-01')),
];
const DRAFT: TransactionDraft = {
  direction: 'out',
  amount: '12.50',
  name: ' Lunch ',
  what: 'none',
  date: '2026-12-16',
  account: 'cash',
};
const body = (change: Partial<TransactionDraft>) =>
  transactionBody({ ...DRAFT, ...change }, 'EUR', ITEMS);

beforeEach(() => setLocale('en'));

describe('a transaction', () => {
  it('has its sign from the direction and its flow from what it is for', () => {
    expect(body({})).toMatchObject({ amount_minor: -1250, description: 'Lunch', flow: 'expense' });
    expect(body({ direction: 'in' })).toMatchObject({ amount_minor: 1250, flow: 'income' });
    expect(body({ what: 'transfer' })).toMatchObject({ plan_item_id: null, flow: 'transfer' });
  });

  it('money back on an envelope is a spending undone, not an income', () => {
    expect(body({ direction: 'in', what: 'food' })).toMatchObject({
      amount_minor: 1250,
      plan_item_id: 'food',
      flow: 'expense',
    });
  });

  it('never asks for a saving: the server works it out', () => {
    expect(body({ what: 'fund' })).toMatchObject({ plan_item_id: 'fund', flow: null });
  });

  it('edited without a change stays the same', () => {
    const old: Transaction = {
      id: 'a',
      account_id: 'cash',
      manual: true,
      deleted: false,
      main_income: false,
      booked_on: '2026-12-16',
      amount_minor: -650,
      currency: 'EUR',
      description: 'POS 1234',
      counterparty_name: 'Parking',
      flow: 'expense',
      plan_item_id: null,
      transfer: null,
    };
    expect(transactionBody(transactionDraft(old), 'EUR', ITEMS, old)).toEqual(bodyOf(old));
  });

  it('needs an amount that isn’t zero, a name and a day that has come', () => {
    const check = (change: Partial<TransactionDraft>) =>
      Object.keys(checkTransaction({ ...DRAFT, ...change }, 'EUR', '2026-12-18'));
    expect(check({})).toEqual([]);
    for (const amount of ['', '0', '-5', 'ten']) expect(check({ amount })).toEqual(['amount']);
    expect(check({ name: ' ' })).toEqual(['name']);
    expect(check({ date: '' })).toEqual(['date']);
    expect(check({ date: '2026-12-19' })).toEqual(['date']);
  });
});

describe('a plan item', () => {
  it('is known by its version in the open month and the next change', () => {
    const now = version('2026-01-27');
    const next = version('2026-12-27', { active: false });
    expect(itemState(item('a', 'fixed', now, next), '2026-11-27')).toEqual({ now, next });
    expect(itemState(item('a', 'fixed', now, next), '2026-12-27')).toBeNull();
  });

  it('a version filed some days into the month holds for all of it', () => {
    const now = version('2026-12-01');
    expect(itemState(item('a', 'fixed', now), '2026-11-27')?.now).toEqual(now);
  });

  it('a new version replaces what was planned from its day on', () => {
    const [a, b, c] = [version('2026-01-01'), version('2026-11-27'), version('2026-12-27')];
    const changed = version('2026-11-27', { amount_minor: 5 });
    expect(withVersion([a, b, c] as PlanItemVersion[], changed)).toEqual([a, changed]);
  });

  it('takes a day from 1 to 31, or none', () => {
    const check = (due: string) =>
      checkItem({ kind: 'fixed', name: 'Rent', amount: '5', due, when: 'now' }, 'EUR', []).due;
    for (const due of ['', '1', '31']) expect(check(due)).toBeUndefined();
    for (const due of ['0', '32', 'first', '1.5']) expect(check(due)).toBeDefined();
  });
});

describe('an account', () => {
  it('may have no balance, but not a wrong one', () => {
    const check = (balance: string) =>
      checkAccount({ name: 'Cash', kind: 'checking', currency: 'EUR', balance }).balance;
    expect(check('')).toBeUndefined();
    expect(check('50')).toBeUndefined();
    expect(check('fifty')).toBeDefined();
  });
});

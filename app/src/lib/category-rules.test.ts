import { beforeEach, describe, expect, it } from 'vitest';
import type { NewCategoryRule, RuleConditions } from './api/client';
import {
  askedOf,
  categoryRuleBody,
  categoryRuleDraft,
  checkCategoryRule,
  closedText,
  conditionTexts,
  emptyCategoryRule,
  emptyOffer,
  offeredRule,
  ruleCount,
  saysEnough,
  suggestionText,
} from './category-rules';
import { setLocale } from './i18n/index.svelte';

const ANY: RuleConditions = {
  payee: null,
  description: null,
  counterparty_iban: null,
  account_id: null,
  side: null,
  amount: null,
  days: null,
};

const ACCOUNTS = [{ id: 'cash', name: 'Cash' }];

const said = (when: RuleConditions, kind: 'expense' | 'income' = 'expense', offered = false) =>
  conditionTexts(when, kind, ACCOUNTS, offered).map((one) => one.map(({ text }) => text).join(''));

beforeEach(() => setLocale('en'));

describe('a rule in words', () => {
  it('says every condition, with the payee standing out', () => {
    const when: RuleConditions = {
      ...ANY,
      payee: 'City Rides',
      account_id: 'cash',
      side: 'out',
      amount: { currency: 'EUR', above_minor: 1500, below_minor: 9000 },
      days: { from: 28, to: 5 },
    };
    expect(said(when)).toEqual([
      'payments to City Rides',
      'in the account Cash',
      'money out',
      'amount above €15.00',
      'amount below €90.00',
      'days 28 to 5 of the month',
    ]);
    expect(conditionTexts(when, 'expense', ACCOUNTS)[0]).toEqual([
      { text: 'payments to ', strong: false },
      { text: 'City Rides', strong: true },
    ]);
  });

  it('is about payments when offered, and money in comes from somebody', () => {
    const words = { ...ANY, description: 'monthly fee' };
    expect(said(words)).toEqual(['description contains “monthly fee”']);
    expect(said(words, 'expense', true)).toEqual(['payments that say “monthly fee”']);
    expect(said({ ...ANY, payee: 'Acme Ltd' }, 'income')).toEqual(['payments from Acme Ltd']);
  });

  it('that sets nothing says why', () => {
    const rule = { id: 'one', when: ANY, category: 'x', closed_transactions: 0 };
    expect(ruleCount({ ...rule, transactions: 0, overtaken: 0 })).toBe('It sets nothing yet');
    expect(ruleCount({ ...rule, transactions: 0, overtaken: 4 })).toBe(
      'It sets nothing: rules above decide the 4 transactions it fits. Move it up.',
    );
    expect(ruleCount({ ...rule, transactions: 9, closed_transactions: 2, overtaken: 4 })).toBe(
      '9 transactions · 2 in closed months',
    );
  });
});

describe('a suggestion', () => {
  const found = { category: 'x', confidence_pct: 80, accepted: false, similar: 1 } as const;

  it('says why and how sure it is', () => {
    expect(suggestionText({ ...found, reason: 'name' }, 'Groceries')).toBe(
      'Suggested: same name as 1 earlier payment that is Groceries · 80% sure.',
    );
    expect(suggestionText({ ...found, reason: 'iban', similar: 3, accepted: true }, 'Rent')).toBe(
      'Suggested and accepted on its own: same account number as 3 earlier payments that are Rent · 80% sure.',
    );
  });

  it('is asked about only while the transaction has no category', () => {
    const suggestion = { ...found, reason: 'name' } as const;
    expect(askedOf({ category: null, suggestion })).toBe(suggestion);
    expect(askedOf({ category: null, suggestion: null })).toBeNull();
    const accepted = { ...suggestion, accepted: true };
    expect(askedOf({ category: 'x', suggestion: accepted })).toBeNull();
  });
});

describe('an offered rule', () => {
  const offer = {
    ...emptyOffer(['one']),
    options: [
      { ...ANY, counterparty_iban: 'PT50000201231234567890154' },
      { ...ANY, payee: 'Corner Kiosk' },
      { ...ANY, description: 'kiosk' },
    ],
  };

  it('is the one chosen with what was typed, unless it is unticked', () => {
    expect(offeredRule(offer)).toBe(offer.options[0]);
    // Its number isn't typed.
    expect(offeredRule({ ...offer, text: 'x' })).toBe(offer.options[0]);
    expect(offeredRule({ ...offer, at: 1, text: ' Kiosk ' })).toEqual({ ...ANY, payee: 'Kiosk' });
    expect(offeredRule({ ...offer, keep: false })).toBeNull();
    expect(offeredRule(emptyOffer(['one']))).toBeNull();
  });

  it('needs a payee, or three letters of the description', () => {
    expect(saysEnough({ ...ANY, payee: '' })).toBe(false);
    expect(saysEnough({ ...ANY, payee: 'X' })).toBe(true);
    expect(saysEnough({ ...ANY, description: 'a-b' })).toBe(false);
    expect(saysEnough({ ...ANY, description: 'fee' })).toBe(true);
  });
});

describe('the form of a rule', () => {
  const rule: NewCategoryRule = {
    when: {
      ...ANY,
      payee: 'City Rides',
      amount: { currency: 'EUR', above_minor: 1500, below_minor: null },
      days: { from: 1, to: 5 },
    },
    category: 'food',
  };

  it('writes back the rule it was opened with', () => {
    const draft = categoryRuleDraft(rule, 'BRL');
    expect(draft.shown).toEqual(['payee', 'above', 'days']);
    expect(categoryRuleBody(draft)).toEqual(rule);
  });

  it('leaves out a condition that was removed', () => {
    const draft = { ...categoryRuleDraft(rule, 'EUR'), shown: ['payee' as const] };
    expect(categoryRuleBody(draft).when).toEqual({ ...ANY, payee: 'City Rides' });
  });

  it('says what is wrong with each condition', () => {
    const errors = checkCategoryRule({
      ...emptyCategoryRule(),
      shown: ['payee', 'above', 'below', 'days'],
      payee: ' ',
      above: 'abc',
      below: '10',
      from: '0',
    });
    expect(Object.keys(errors).sort()).toEqual(['above', 'days', 'payee']);
    expect(checkCategoryRule({ ...emptyCategoryRule(), shown: ['side'] }).shown).toBeTruthy();
    expect(checkCategoryRule(categoryRuleDraft(rule, 'EUR'))).toEqual({});
  });
});

it('names the closed months a change touches', () => {
  const month = (name: string, transactions: number) => ({
    month: name,
    transactions,
    result_before_minor: 0,
    result_after_minor: 0,
  });
  const closed = [month('2026-10-01', 3), month('2026-11-01', 5), month('2026-12-01', 0)];
  expect(closedText({ closed })).toBe('8 of them in closed months: October and November.');
  expect(closedText({ closed: [] })).toBe('');
});

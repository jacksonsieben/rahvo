import { describe, expect, it } from 'vitest';
import type { PairChoice, ReviewTransaction } from './api/client';
import { betweenOf, namedAccount, namedChoices } from './review';

const ACCOUNTS = [
  { id: 'main', name: 'Everyday', by_hand: false },
  { id: 'wallet', name: 'Wallet', by_hand: false },
  { id: 'poupeup', name: 'PoupeUp', by_hand: true },
  { id: 'car', name: 'PoupeUp Carro', by_hand: true },
  { id: 'cash', name: 'Caixinha São João', by_hand: true },
];

function side(id: string, account_id: string, amount_minor: number, description = '') {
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

function choice(debit: ReviewTransaction, credit: ReviewTransaction): PairChoice {
  return {
    pairs: [{ debit_transaction_id: debit.id, credit_transaction_id: credit.id }],
    debit,
    credit,
    confidence_pct: 70,
    days_apart: 3,
    signals: [],
    rule: null,
  };
}

const said = (description: string, counterparty_name: string | null = null) => ({
  ...side('x', 'main', -100, description),
  counterparty_name,
});

describe('the account a transaction names', () => {
  it('is one kept by hand, its whole name in the words', () => {
    expect(namedAccount(said('TRF P PoupeUp Ferias'), ACCOUNTS)).toBe('poupeup');
    expect(namedAccount(said('trf p poupeup'), ACCOUNTS)).toBe('poupeup');
    expect(namedAccount(said('PIX', 'Caixinha Sao Joao'), ACCOUNTS)).toBe('cash');
    // Synced accounts, a name inside another word and the account itself are not.
    expect(namedAccount(said('Top-up Wallet'), ACCOUNTS)).toBeNull();
    expect(namedAccount(said('TRF PoupeUpCarro'), ACCOUNTS)).toBeNull();
    expect(namedAccount({ ...said('PoupeUp'), account_id: 'poupeup' }, ACCOUNTS)).toBeNull();
  });

  it('is the longest name that fits, and none when two fit as well', () => {
    expect(namedAccount(said('TRF P PoupeUp Carro 0042'), ACCOUNTS)).toBe('car');
    const twins = [...ACCOUNTS, { id: 'other', name: 'Ferias', by_hand: true }];
    expect(namedAccount(said('TRF P PoupeUp Ferias'), twins)).toBeNull();
  });
});

describe('another of my accounts, of a pair question', () => {
  const aside = side('aside', 'main', -30000, 'TRF P PoupeUp Ferias');
  const deposit = side('deposit', 'wallet', 30000, 'Deposit');

  it('is about the side every choice shares, and says no to its pairs', () => {
    const other = side('other', 'wallet', 30000);
    const question = { choices: [choice(aside, deposit), choice(aside, other)], none: [] };
    expect(betweenOf(question, ACCOUNTS)).toEqual({
      tx: aside,
      not: [
        { debit_transaction_id: 'aside', credit_transaction_id: 'deposit' },
        { debit_transaction_id: 'aside', credit_transaction_id: 'other' },
      ],
    });
    const came = side('came', 'wallet', 500);
    const sent = [side('a', 'main', -500), side('b', 'main', -500)];
    const into = { choices: sent.map((one) => choice(one, came)), none: [] };
    expect(betweenOf(into, ACCOUNTS)?.tx).toBe(came);
  });

  it('with one choice, the side that names an account kept by hand, else the money out', () => {
    const plain = side('plain', 'main', -2000, 'Groceries');
    const back = side('back', 'wallet', 2000, 'TRF DE PoupeUp');
    expect(betweenOf({ choices: [choice(plain, back)], none: [] }, ACCOUNTS)?.tx).toBe(back);
    expect(betweenOf({ choices: [choice(aside, deposit)], none: [] }, ACCOUNTS)?.tx).toBe(aside);
    const quiet = side('quiet', 'wallet', 2000);
    expect(betweenOf({ choices: [choice(plain, quiet)], none: [] }, ACCOUNTS)?.tx).toBe(plain);
  });

  it('leaves out the pairs of other transactions and says each no once', () => {
    const twin = { debit_transaction_id: 'later', credit_transaction_id: 'deposit2' };
    const own = { debit_transaction_id: 'aside', credit_transaction_id: 'deposit' };
    const question = { choices: [choice(aside, deposit)], none: [own, twin] };
    expect(betweenOf(question, ACCOUNTS)?.not).toEqual([own]);
    expect(betweenOf({ choices: [], none: [] }, ACCOUNTS)).toBeNull();
  });
});

describe('the choices that name an account of their own', () => {
  const hand = [
    { id: 'jar', name: 'Mealheiro', by_hand: true },
    { id: 'emergency', name: 'Fundo de Emergência', by_hand: true },
  ];
  const deposit = side('deposit', 'broker', 50000, 'Deposit');
  const jar = side('to-jar', 'main', -50000, 'TRF P PoupeUp - Mealheiro');
  const fund = side('to-fund', 'main', -50000, 'TRF P PoupeUp - Fundo de Emergencia');
  const question = { choices: [choice(jar, deposit), choice(fund, deposit)], none: [] };

  it('are the sides that differ, each with its account and its own pairs', () => {
    expect(namedChoices(question, hand)).toEqual([
      {
        tx: jar,
        account: 'jar',
        not: [{ debit_transaction_id: 'to-jar', credit_transaction_id: 'deposit' }],
      },
      {
        tx: fund,
        account: 'emergency',
        not: [{ debit_transaction_id: 'to-fund', credit_transaction_id: 'deposit' }],
      },
    ]);
    // "Another of my accounts…" stays for the deposit both share.
    expect(betweenOf(question, hand)?.tx).toBe(deposit);
  });

  it('are money in when the debit is shared', () => {
    const out = side('out', 'main', -50000, 'Transfer');
    const back = side('back', 'wallet', 50000, 'TRF DE Mealheiro');
    const other = side('other', 'wallet', 50000, 'Refund');
    const named = namedChoices(
      { choices: [choice(out, back), choice(out, other)], none: [] },
      hand,
    );
    expect(named.map((one) => one && [one.tx.id, one.account])).toEqual([['back', 'jar'], null]);
  });

  it('are none with one choice, or when nothing differs by side', () => {
    expect(namedChoices({ choices: [choice(jar, deposit)], none: [] }, hand)).toEqual([null]);
    const other = side('other', 'wallet', 50000, 'Deposit');
    const apart = { choices: [choice(jar, deposit), choice(fund, other)], none: [] };
    expect(namedChoices(apart, hand)).toEqual([null, null]);
    expect(namedChoices({ choices: [], none: [] }, hand)).toEqual([]);
  });
});

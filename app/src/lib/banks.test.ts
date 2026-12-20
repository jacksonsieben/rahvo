import { describe, expect, it } from 'vitest';
import { bankReturn, chip, countryName, initials, matches } from './banks';

describe('banks', () => {
  it('stand for two letters', () => {
    expect(initials('Banco BPI')).toBe('BB');
    expect(initials('Wise')).toBe('WI');
    expect(initials('ActivoBank')).toBe('AC');
    expect(initials('N26')).toBe('N2');
    expect(initials('')).toBe('?');
  });

  it('match a search without case nor accents', () => {
    expect(matches('Crédito Agrícola', 'agricola')).toBe(true);
    expect(matches('Banco BPI', ' bpi ')).toBe(true);
    expect(matches('Banco BPI', 'wise')).toBe(false);
  });

  it('name their country in the language on screen', () => {
    expect(countryName('PT', 'en')).toBe('Portugal');
    expect(countryName('DE', 'pt-BR')).toBe('Alemanha');
  });

  it('wear a chip for their status', () => {
    expect(chip('active')).toBe('ok');
    expect(chip('expiring')).toBe('warn');
    expect(chip('expired')).toBe('bad');
    expect(chip('revoked')).toBe('bad');
    expect(chip('error')).toBe('bad');
  });
});

describe('the return from the bank', () => {
  it('names the connection made', () => {
    expect(bankReturn('?connected=abc')).toEqual({ connected: 'abc' });
  });

  it('says why it failed, as one of the known codes', () => {
    expect(bankReturn('?bank_error=cancelled')).toEqual({ failed: 'cancelled', reason: null });
    expect(bankReturn('?bank_error=refused&reason=WRONG_AUTH_CODE')).toEqual({
      failed: 'refused',
      reason: 'WRONG_AUTH_CODE',
    });
    expect(bankReturn('?bank_error=<script>')).toEqual({ failed: 'server', reason: null });
  });

  it('is nothing on an ordinary visit', () => {
    expect(bankReturn('')).toBeNull();
    expect(bankReturn('?d=a')).toBeNull();
  });
});

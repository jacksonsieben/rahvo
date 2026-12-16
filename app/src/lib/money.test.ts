import { beforeEach, describe, expect, it } from 'vitest';
import { setLocale } from './i18n/index.svelte';
import { money, moneyParts, parseMoney, typedMoney } from './money';

beforeEach(() => setLocale('en'));

describe('money', () => {
  it('writes a real minus, and a plus only when asked', () => {
    expect(money(-123240, 'EUR')).toBe('−€1,232.40');
    expect(money(4500, 'EUR', { sign: true })).toBe('+€45.00');
    expect(money(4500, 'EUR')).toBe('€45.00');
    expect(money(0, 'EUR', { sign: true })).toBe('€0.00');
  });

  it('follows the decimals of the currency', () => {
    expect(money(1200, 'JPY')).toBe('¥1,200');
    expect(moneyParts(1200, 'JPY')).toMatchObject({ units: '1,200', decimals: '' });
    expect(moneyParts(-8005, 'EUR')).toEqual({
      sign: '−',
      currency: '€',
      units: '80',
      decimals: '.05',
    });
  });

  it('reads what people type', () => {
    for (const text of ['1234.56', '1,234.56', '1.234,56', ' 1 234,56']) {
      expect(parseMoney(text, 'EUR')).toBe(123456);
    }
    expect(parseMoney('40', 'EUR')).toBe(4000);
    expect(parseMoney('40,5', 'EUR')).toBe(4050);
    for (const text of ['', '-3', 'ten', '.']) expect(parseMoney(text, 'EUR')).toBeNull();
  });

  it('reads back what it puts in a field', () => {
    for (const language of ['en', 'pt-BR'] as const) {
      setLocale(language);
      expect(parseMoney(typedMoney(123456, 'EUR'), 'EUR')).toBe(123456);
    }
  });
});

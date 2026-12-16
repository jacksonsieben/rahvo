import { beforeEach, describe, expect, it } from 'vitest';
import { addDays, dayRange, daysBetween, isoDay, monthName, nextMonth, ordinal } from './dates';
import { setLocale, tn } from './i18n/index.svelte';

beforeEach(() => setLocale('en'));

describe('days', () => {
  it('are counted without a clock', () => {
    expect(isoDay(new Date(2026, 0, 5, 23, 59))).toBe('2026-01-05');
    expect(addDays('2026-12-31', 1)).toBe('2027-01-01');
    expect(daysBetween('2026-03-01', '2026-04-01')).toBe(31);
    expect(nextMonth('2026-12-01')).toBe('2027-01-01');
  });

  it('are written short', () => {
    expect(dayRange('2026-12-26', '2026-12-28')).toBe('26–28 Dec');
    expect(dayRange('2026-11-27', '2026-12-26')).toBe('27 Nov – 26 Dec');
    expect(dayRange('2026-12-27', '2026-12-27')).toBe('27 Dec');
  });

  it('follow the language', () => {
    expect([1, 2, 3, 11, 22].map(ordinal)).toEqual(['1st', '2nd', '3rd', '11th', '22nd']);
    setLocale('pt-BR');
    expect([1, 22].map(ordinal)).toEqual(['1º', '22']);
    expect(monthName('2026-12-01')).toBe('dezembro');
    expect(dayRange('2026-11-27', '2026-12-26')).toBe('27 nov – 26 dez');
  });

  it('have a singular', () => {
    expect([1, 2].map((days) => tn('month.days', days))).toEqual(['1 day', '2 days']);
    setLocale('pt-BR');
    expect([1, 2].map((days) => tn('month.days', days))).toEqual(['1 dia', '2 dias']);
  });
});

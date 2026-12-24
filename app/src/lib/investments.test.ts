import { beforeEach, describe, expect, it } from 'vitest';
import type { WorthPoint } from './api/client';
import { setLocale } from './i18n/index.svelte';
import { axisLabel, currencyName, price, quantity, times, worthChart } from './investments';
import { setHideAmounts } from './prefs.svelte';

beforeEach(() => {
  setLocale('en');
  setHideAmounts(false);
});

const week = (n: number, worth_minor: number | null, put_in_minor: number): WorthPoint => ({
  on: `2026-12-${String(n).padStart(2, '0')}`,
  worth_minor,
  put_in_minor,
});
const count = (svg: string, what: string) => svg.split(what).length - 1;

describe('figures', () => {
  it('writes decimals as the language does, without losing any', () => {
    expect(quantity('0.12345678')).toBe('0.12345678');
    expect(price('135.504', 'EUR')).toBe('€135.504');
    expect(price('228.8', 'USD')).toBe('$228.80');
    expect(currencyName('EUR')).toBe('euros');
    setLocale('pt-BR');
    expect(quantity('37.32')).toBe('37,32');
  });

  it('hides how many, not the price', () => {
    setHideAmounts(true);
    expect(times('3.5', '228.8', 'USD')).toBe('•••• × $228.80');
    expect(axisLabel(800_000, 'EUR', 100)).toBe('••••');
  });
});

describe('worthChart', () => {
  it('fits a round axis, and draws a line a week', () => {
    const chart = worthChart([week(9, 500_000, 400_000), week(16, 640_000, 400_000)], 100, null);
    expect(chart.axis).toEqual([800_000, 400_000, 0]);
    expect(count(chart.svg, '<rect')).toBe(2);
    expect(count(chart.svg, 'var(--ink)"')).toBe(1);
    expect(chart.before).toBe(38);
  });

  it('leaves out the value of a week in which nothing was read', () => {
    const { svg } = worthChart([week(9, null, 400_000)], 100, null);
    expect(svg).not.toContain('var(--c-green)');
    expect(count(svg, '<rect')).toBe(1);
  });

  it('shows a year at most, and none before it', () => {
    const year = Array.from({ length: 60 }, () => week(1, 100, 100));
    const chart = worthChart(year, 100, () => 'tip');
    expect(chart.before).toBe(0);
    expect(count(chart.svg, '<title>')).toBe(52);
  });

  it('keeps an account with more taken out than put in on the chart', () => {
    const { svg } = worthChart([week(9, 100_000, -50_000)], 100, null);
    expect(svg).not.toMatch(/ y="-\d*\.?\d*" width="\.96"/);
  });
});

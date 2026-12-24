import { describe, expect, it } from 'vitest';
import { december, item } from '../../screens/month/fixture';
import { envelopeCells, LINES, lineValue, waterfall, type LineKey } from './cascade';

const { cascade } = december();

describe('the cascade', () => {
  it('signs the steps so that they add up to the results', () => {
    const sum = (...keys: LineKey[]) =>
      keys.reduce((total, key) => total + (lineValue(key, cascade) ?? 0), 0);
    expect(sum('income', 'carried', 'fixed', 'saving', 'variable')).toBe(sum('free_to_spend'));
    expect(sum('free_to_spend', 'unplanned', 'overrun')).toBe(sum('free_now'));
  });

  it('a line with nothing is 0, never −0', () => {
    expect(Object.is(lineValue('overrun', { ...cascade, overrun_minor: 0 }), 0)).toBe(true);
  });

  it('draws every line in at most 33 cells, in a round unit', () => {
    const drawn = waterfall(cascade);
    expect(drawn.unit).toBe(10000);
    for (const line of LINES) {
      const width = Number(/viewBox="0 -0.2 (\d+)/.exec(drawn.cells[line.key])?.[1]);
      expect(width).toBeLessThanOrEqual(33);
    }
  });

  it('draws nothing where there is nothing to carry from', () => {
    expect(waterfall({ ...cascade, carried_minor: null }).cells.carried).toBe('');
  });

  it('a Saving line that gives back starts where the line above ends, and goes up', () => {
    const cascade = { ...december().cascade, saving_minor: -30000 };
    expect(lineValue('saving', cascade)).toBe(30000);
    expect(waterfall(cascade).cells.saving).toContain('var(--c-blue)');
  });

  it('marks zero only when something goes below it', () => {
    const zero = /<rect [^>]*height="1.4"/;
    expect(waterfall(cascade).cells.income).not.toMatch(zero);
    const over = waterfall({ ...cascade, unplanned_minor: 100000, free_now_minor: -20000 });
    expect(over.cells.income).toMatch(zero);
  });
});

it('an envelope grows past its 20 cells when it is over', () => {
  const width = (svg: string) => Number(/viewBox="0 0 (\d+)/.exec(svg)?.[1]);
  const half = item('Food', 'variable', { planned_minor: 100, actual_minor: 50 });
  expect(width(envelopeCells(half))).toBe(20);
  expect(width(envelopeCells({ ...half, actual_minor: 125, over_minor: 25 }))).toBe(25);
});

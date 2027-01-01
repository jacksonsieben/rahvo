/*
 * The cascade as the screen draws it. Every figure comes from the API; this
 * only decides signs and shapes, and where each line's cells go.
 */
import type { Cascade, MonthItem } from '../api/client';
import { cell, TINT, type Shape } from '../dm';

export type LineKey =
  | 'income'
  | 'carried'
  | 'fixed'
  | 'saving'
  | 'variable'
  | 'free_to_spend'
  | 'unplanned'
  | 'overrun'
  | 'free_now';

export interface Line {
  key: LineKey;
  op: '' | '±' | '−' | '=';
  shape: Shape;
  /** A result of the lines above it, not a step. */
  result?: 'sub' | 'total';
}

/* Shapes keep their meaning from the approved charts: ● in, ■ fixed, ▮ put
   away, ▲ variable, ◔ outside the plan, ◆ over, ◗ what is left. */
export const LINES: readonly Line[] = [
  { key: 'income', op: '', shape: 'circle' },
  { key: 'carried', op: '±', shape: 'bar' },
  { key: 'fixed', op: '−', shape: 'square' },
  { key: 'saving', op: '−', shape: 'vbar' },
  { key: 'variable', op: '−', shape: 'triangle' },
  { key: 'free_to_spend', op: '=', shape: 'half', result: 'sub' },
  { key: 'unplanned', op: '−', shape: 'quarter' },
  { key: 'overrun', op: '−', shape: 'diamond' },
  { key: 'free_now', op: '=', shape: 'half', result: 'total' },
];

/** What the line adds or takes away; null when there is nothing to carry from. */
export function lineValue(key: LineKey, cascade: Cascade): number | null {
  switch (key) {
    case 'income':
      return cascade.income_minor;
    case 'carried':
      return cascade.carried_minor;
    case 'free_to_spend':
      return cascade.free_to_spend_minor;
    case 'free_now':
      return cascade.free_now_minor;
    default:
      // `0 - 0` and not `-0`, which would print as a minus.
      return 0 - cascade[`${key}_minor`];
  }
}

export interface Waterfall {
  /** What one cell stands for, in minor units. */
  unit: number;
  /** The SVG of each line's cells; empty for a line with no value. */
  cells: Record<LineKey, string>;
}

const MAX_CELLS = 32;
const UNLIT = 'var(--dot)';

/** A faint dot where no cell is lit. */
function dot(x: number): string {
  return cell('circle', x, 0, UNLIT).replace('r=".42"', 'r=".14"');
}

/** A round amount (1, 2 or 5 × 10ⁿ) that fits `span` in the row. */
function unitFor(span: number, perUnit: number): number {
  for (let ten = perUnit; ; ten *= 10) {
    for (const step of [1, 2, 5]) {
      if (span / (ten * step) <= MAX_CELLS) return ten * step;
    }
  }
}

/**
 * One row of cells per line: each step starts where the one above it leaves
 * off. Below zero the results turn to ◆, and a mark shows where zero is.
 */
export function waterfall(cascade: Cascade, perUnit = 100): Waterfall {
  let run = 0;
  let low = 0;
  let high = 0;
  const spans = LINES.map((line) => {
    const value = lineValue(line.key, cascade);
    if (value === null) return null;
    const start = line.result ? 0 : run;
    run = start + value;
    const span = { from: Math.min(start, run), to: Math.max(start, run), value };
    low = Math.min(low, span.from);
    high = Math.max(high, span.to);
    return span;
  });

  const unit = unitFor(high - low, perUnit);
  const column = (value: number) => Math.round((value - low) / unit);
  const width = column(high) + 1;
  const zero = column(0);

  const cells = {} as Record<LineKey, string>;
  LINES.forEach((line, i) => {
    const span = spans[i];
    if (!span) {
      cells[line.key] = '';
      return;
    }
    let from = column(span.from);
    let to = column(span.to);
    // A small amount still shows: one cell.
    if (from === to && span.value !== 0) {
      if (span.to <= 0 && from > 0) from -= 1;
      else to += 1;
    }
    const shape: Shape = line.key === 'carried' && span.value > 0 ? 'circle' : line.shape;
    let body = '';
    for (let x = 0; x < width; x++) {
      const drawn = line.result && x < zero ? 'diamond' : shape;
      body += x >= from && x < to ? cell(drawn, x, 0, TINT[drawn]) : dot(x);
    }
    if (low < 0) {
      body += `<rect x="${zero - 0.04}" y="-0.2" width="0.08" height="1.4" fill="var(--ink-2)"/>`;
    }
    cells[line.key] =
      `<svg class="cz__cells" viewBox="0 -0.2 ${width} 1.4" aria-hidden="true">${body}</svg>`;
  });
  return { unit, cells };
}

/** One shape on its own, as a row's mark. */
export function mark(shape: Shape, fill = 'currentColor'): string {
  return `<svg class="dm" viewBox="0 0 1 1" style="height:16px;width:16px" aria-hidden="true">${cell(shape, 0, 0, fill)}</svg>`;
}

/** A part put aside, in a table: a small dot. */
export function partMark(): string {
  return mark('circle', 'var(--ink-3)').replace('r=".42"', 'r=".18"');
}

const PARTS = 12;

/** What was put aside of an amount, in 12 cells: ■ put aside, ○ still to put. */
export function putCells(put: number, whole: number): string {
  const share = whole > 0 ? Math.min(Math.max(put / whole, 0), 1) : 0;
  let lit = Math.round(share * PARTS);
  // All of it is only drawn when all of it is there, and a little still shows.
  if (share > 0 && share < 1) lit = Math.min(PARTS - 1, Math.max(1, lit));
  let body = '';
  for (let x = 0; x < PARTS; x++)
    body += x < lit ? cell('square', x, 0, TINT.square) : cell('ring', x, 0, 'var(--ink-3)');
  return `<svg class="cd-inst" viewBox="0 0 ${PARTS} 1" style="width:${PARTS * 12}px" aria-hidden="true">${body}</svg>`;
}

const ENVELOPE = 20;

/** An envelope in 20 cells: ■ spent, ○ left, and ◆ for what went over. */
export function envelopeCells(item: MonthItem): string {
  const used = item.planned_minor > 0 ? item.actual_minor / item.planned_minor : 0;
  const spent = Math.round(Math.min(Math.max(used, 0), 1) * ENVELOPE);
  const over =
    item.over_minor > 0 ? Math.min(ENVELOPE, Math.max(1, Math.round((used - 1) * ENVELOPE))) : 0;
  let body = '';
  for (let x = 0; x < ENVELOPE + over; x++) {
    if (x >= ENVELOPE) body += cell('diamond', x, 0, TINT.diamond);
    else if (x < spent) body += cell('square', x, 0, TINT.square);
    else body += cell('ring', x, 0, UNLIT);
  }
  const width = ENVELOPE + over;
  return `<svg class="mo-budget" viewBox="0 0 ${width} 1" style="width:${width * 9}px" aria-hidden="true">${body}</svg>`;
}

/** The period, one cell a day: ■ paid, ○ to come, ◆ missing, and where today is. */
export function dayStrip(
  days: number,
  today: number,
  marks: { day: number; status: 'paid' | 'due' | 'missing' }[],
): string {
  const length = Math.max(days, today);
  // On a day with several, the one that needs a look wins.
  const rank = { missing: 2, due: 1, paid: 0 };
  const byDay: Record<number, 'paid' | 'due' | 'missing'> = {};
  for (const { day, status } of marks) {
    const there = byDay[day];
    if (!there || rank[status] > rank[there]) byDay[day] = status;
  }
  let body = '';
  for (let day = 1; day <= length; day++) {
    const status = byDay[day];
    if (status === 'paid') body += cell('square', day - 1, 0, TINT.square);
    else if (status === 'missing') body += cell('diamond', day - 1, 0, TINT.diamond);
    else if (status === 'due') body += cell('ring', day - 1, 0, TINT.square);
    else body += dot(day - 1);
  }
  body += `<rect x="${today - 0.06}" y="-0.15" width="0.12" height="1.3" fill="var(--ink)"/>`;
  return `<svg viewBox="-0.1 -0.2 ${length + 0.2} 1.4" aria-hidden="true">${body}</svg>`;
}

/*
 * The dot matrix of direction B ("Piste"), drawn for Rahvo and ported from the
 * approved design (docs/design/shell, assets/dotmatrix.js and mockup.js).
 *
 * A 5×7 grid per character. Each lit cell is a geometric shape: square,
 * circle, diamond, triangle, bar, upright bar, half-moon, quarter-circle or
 * ring. Every function returns an inline SVG string coloured with
 * currentColor (or with the shape colours, `tint`). It is decoration: callers
 * keep the real text for screen readers. The strings are built only from the
 * tables below, never from what a user typed, so they are safe for {@html}.
 */

export type Shape =
  'square' | 'circle' | 'diamond' | 'triangle' | 'half' | 'bar' | 'quarter' | 'ring' | 'vbar';

const G: Record<string, string[]> = {
  '0': ['01110', '10001', '10011', '10101', '11001', '10001', '01110'],
  '1': ['00100', '01100', '00100', '00100', '00100', '00100', '01110'],
  '2': ['01110', '10001', '00001', '00010', '00100', '01000', '11111'],
  '3': ['11111', '00010', '00100', '00010', '00001', '10001', '01110'],
  '4': ['00010', '00110', '01010', '10010', '11111', '00010', '00010'],
  '5': ['11111', '10000', '11110', '00001', '00001', '10001', '01110'],
  '6': ['00110', '01000', '10000', '11110', '10001', '10001', '01110'],
  '7': ['11111', '00001', '00010', '00100', '01000', '01000', '01000'],
  '8': ['01110', '10001', '10001', '01110', '10001', '10001', '01110'],
  '9': ['01110', '10001', '10001', '01111', '00001', '00010', '01100'],
  A: ['01110', '10001', '10001', '11111', '10001', '10001', '10001'],
  B: ['11110', '10001', '10001', '11110', '10001', '10001', '11110'],
  C: ['01110', '10001', '10000', '10000', '10000', '10001', '01110'],
  D: ['11100', '10010', '10001', '10001', '10001', '10010', '11100'],
  E: ['11111', '10000', '10000', '11110', '10000', '10000', '11111'],
  F: ['11111', '10000', '10000', '11110', '10000', '10000', '10000'],
  G: ['01110', '10001', '10000', '10111', '10001', '10001', '01111'],
  H: ['10001', '10001', '10001', '11111', '10001', '10001', '10001'],
  I: ['111', '010', '010', '010', '010', '010', '111'],
  J: ['00111', '00010', '00010', '00010', '00010', '10010', '01100'],
  K: ['10001', '10010', '10100', '11000', '10100', '10010', '10001'],
  L: ['10000', '10000', '10000', '10000', '10000', '10000', '11111'],
  M: ['10001', '11011', '10101', '10101', '10001', '10001', '10001'],
  N: ['10001', '10001', '11001', '10101', '10011', '10001', '10001'],
  O: ['01110', '10001', '10001', '10001', '10001', '10001', '01110'],
  P: ['11110', '10001', '10001', '11110', '10000', '10000', '10000'],
  Q: ['01110', '10001', '10001', '10001', '10101', '10010', '01101'],
  R: ['11110', '10001', '10001', '11110', '10100', '10010', '10001'],
  S: ['01111', '10000', '10000', '01110', '00001', '00001', '11110'],
  T: ['11111', '00100', '00100', '00100', '00100', '00100', '00100'],
  U: ['10001', '10001', '10001', '10001', '10001', '10001', '01110'],
  V: ['10001', '10001', '10001', '10001', '10001', '01010', '00100'],
  W: ['10001', '10001', '10001', '10101', '10101', '10101', '01010'],
  X: ['10001', '10001', '01010', '00100', '01010', '10001', '10001'],
  Y: ['10001', '10001', '10001', '01010', '00100', '00100', '00100'],
  Z: ['11111', '00001', '00010', '00100', '01000', '10000', '11111'],
  '€': ['00111', '01000', '11110', '01000', '11110', '01000', '00111'],
  '−': ['0000', '0000', '0000', '1111', '0000', '0000', '0000'],
  '-': ['000', '000', '000', '111', '000', '000', '000'],
  '—': ['00000', '00000', '00000', '11111', '00000', '00000', '00000'],
  '+': ['00000', '00100', '00100', '11111', '00100', '00100', '00000'],
  '.': ['0', '0', '0', '0', '0', '0', '1'],
  ',': ['0', '0', '0', '0', '0', '1', '1'],
  ':': ['0', '0', '1', '0', '1', '0', '0'],
  '·': ['0', '0', '0', '1', '0', '0', '0'],
  '/': ['00001', '00010', '00010', '00100', '01000', '01000', '10000'],
  ' ': ['000', '000', '000', '000', '000', '000', '000'],
};

const SHAPES: Shape[] = [
  'square',
  'circle',
  'diamond',
  'triangle',
  'half',
  'bar',
  'quarter',
  'ring',
  'vbar',
];
const CORE: Shape[] = ['square', 'circle', 'diamond', 'triangle'];

/** Each shape has its colour in direction B (the palette is in piste.css). */
export const TINT: Record<Shape, string> = {
  square: 'var(--c-blue)',
  circle: 'var(--c-green)',
  diamond: 'var(--c-red)',
  triangle: 'var(--c-orange)',
  half: 'var(--c-yellow)',
  bar: 'var(--ink)',
  vbar: 'var(--c-blue)',
  quarter: 'var(--c-orange)',
  ring: 'var(--c-green)',
};

function n(v: number): number {
  return Math.round(v * 1000) / 1000;
}

/** One cell of the grid, at column `x` and row `y`. */
export function cell(shape: Shape, x: number, y: number, fill?: string | null): string {
  const cx = x + 0.5;
  const cy = y + 0.5;
  const f = fill ? ` fill="${fill}"` : '';
  switch (shape) {
    case 'circle':
      return `<circle cx="${cx}" cy="${cy}" r=".42"${f}/>`;
    case 'diamond':
      return `<path d="M${cx} ${n(cy - 0.52)}L${n(cx + 0.52)} ${cy}L${cx} ${n(cy + 0.52)}L${n(cx - 0.52)} ${cy}Z"${f}/>`;
    case 'triangle':
      return `<path d="M${cx} ${n(cy - 0.46)}L${n(cx + 0.48)} ${n(cy + 0.4)}L${n(cx - 0.48)} ${n(cy + 0.4)}Z"${f}/>`;
    case 'half':
      return `<path d="M${n(x + 0.06)} ${n(y + 0.74)}A.44 .44 0 0 1 ${n(x + 0.94)} ${n(y + 0.74)}Z"${f}/>`;
    case 'bar':
      return `<rect x="${n(x + 0.02)}" y="${n(y + 0.32)}" width=".96" height=".36"${f}/>`;
    case 'vbar':
      return `<rect x="${n(x + 0.32)}" y="${n(y + 0.02)}" width=".36" height=".96"${f}/>`;
    case 'quarter':
      return `<path d="M${n(x + 0.1)} ${n(y + 0.9)}V${n(y + 0.1)}A.8 .8 0 0 1 ${n(x + 0.9)} ${n(y + 0.9)}Z"${f}/>`;
    case 'ring':
      return `<path fill-rule="evenodd" d="M${n(cx - 0.42)} ${cy}a.42 .42 0 1 0 .84 0a.42 .42 0 1 0-.84 0M${n(cx - 0.2)} ${cy}a.2 .2 0 1 0 .4 0a.2 .2 0 1 0-.4 0"${f}/>`;
    default:
      return `<rect x="${n(x + 0.1)}" y="${n(y + 0.1)}" width=".8" height=".8"${f}/>`;
  }
}

export interface DmOptions {
  /** A shape for every cell; `mix` and `core` step through the set. */
  shape?: Shape | 'mix' | 'core' | 'perglyph';
  /** With `perglyph`: the shapes the letters take in turn. */
  glyphShapes?: Shape[];
  /** Draw the unlit cells faintly, like a display. */
  ghost?: boolean;
  ghostShape?: Shape;
  ghostOpacity?: string;
  /** Colour each cell by its shape. */
  tint?: boolean;
  /** CSS height of the drawing; the width follows. */
  height?: string;
  /** Extra classes on the <svg>, after `dm`. */
  className?: string;
  preserveAspectRatio?: string;
}

function shapeAt(opts: DmOptions, x: number, y: number): Shape {
  if (opts.shape === 'mix') return SHAPES[(x + 2 * y) % SHAPES.length] ?? 'square';
  if (opts.shape === 'core') return CORE[(x + 2 * y) % 4] ?? 'square';
  if (!opts.shape || opts.shape === 'perglyph') return 'square';
  return opts.shape;
}

function wrap(w: number, h: number, body: string, opts: DmOptions, off: string): string {
  const height = opts.height ?? '1em';
  const cls = opts.className ? `dm ${opts.className}` : 'dm';
  const par = opts.preserveAspectRatio ? ` preserveAspectRatio="${opts.preserveAspectRatio}"` : '';
  return (
    `<svg class="${cls}"${par} viewBox="0 0 ${w} ${h}" style="height:${height};width:calc(${height} * ${(w / h).toFixed(4)})" fill="currentColor" aria-hidden="true">` +
    (off ? `<g opacity="${opts.ghostOpacity ?? '.13'}" fill="currentColor">${off}</g>` : '') +
    body +
    '</svg>'
  );
}

/* Art letters: one shape per cell. */
const LETTER: Record<string, Shape> = {
  s: 'square',
  c: 'circle',
  d: 'diamond',
  t: 'triangle',
  h: 'half',
  b: 'bar',
  v: 'vbar',
  q: 'quarter',
  r: 'ring',
};

/**
 * Any bitmap (rows of "0"/"1") to SVG. Rows can also hold letters for a shape
 * per cell: s square, c circle, d diamond, t triangle, h half-moon, b bar,
 * v upright bar, q quarter, r ring.
 */
export function bitmap(rows: string[], opts: DmOptions = {}): string {
  const h = rows.length;
  const w = rows[0]?.length ?? 0;
  let on = '';
  let off = '';
  for (let y = 0; y < h; y++) {
    const row = rows[y] ?? '';
    for (let x = 0; x < w; x++) {
      const ch = row[x] ?? '0';
      const shape = LETTER[ch] ?? shapeAt(opts, x, y);
      if (ch !== '0' && ch !== '.') on += cell(shape, x, y, opts.tint ? TINT[shape] : null);
      else if (opts.ghost) off += cell(opts.ghostShape ?? shapeAt(opts, x, y), x, y);
    }
  }
  return wrap(w, h, on, opts, off);
}

/**
 * The matrix has no accents: "Configurações" is drawn as CONFIGURACOES (the
 * screen reader still gets the real word).
 */
export function matrixText(str: string): string {
  return str.normalize('NFD').replace(/\p{M}/gu, '').toUpperCase();
}

/** A string: glyphs side by side, one empty column between them. */
export function text(str: string, opts: DmOptions = {}): string {
  const chars = [...matrixText(str)];
  const rows = ['', '', '', '', '', '', ''];
  const glyphShapes = opts.glyphShapes ?? CORE;
  const shapes: Shape[] = [];
  chars.forEach((c, i) => {
    const g = G[c] ?? G[' '] ?? [];
    const gap = i < chars.length - 1 ? '0' : '';
    for (let r = 0; r < 7; r++) rows[r] += (g[r] ?? '') + gap;
    const width = (g[0]?.length ?? 0) + gap.length;
    for (let k = 0; k < width; k++) shapes.push(glyphShapes[i % glyphShapes.length] ?? 'square');
  });
  if (opts.shape !== 'perglyph') return bitmap(rows, opts);
  // One shape per letter: the wordmark and the titles.
  const w = rows[0]?.length ?? 0;
  let on = '';
  let off = '';
  for (let y = 0; y < 7; y++) {
    for (let x = 0; x < w; x++) {
      const shape = shapes[x] ?? 'square';
      if (rows[y]?.[x] === '1') on += cell(shape, x, y, opts.tint ? TINT[shape] : null);
      else if (opts.ghost) off += cell(shape, x, y);
    }
  }
  return wrap(w, 7, on, opts, off);
}

/** Icons: geometric, 7×7, built from the same cells. */
const ICONS = {
  month: ['bbbbbbb', '0000000', 'bbbbb00', '0000000', 'bbb0000', '0000000', 'h000000'],
  txs: ['c0bbbbb', '0000000', 'c0bbbbb', '0000000', 'c0bbbbb', '0000000', 'c0bbbbb'],
  review: ['0001000', '0010100', '0100010', '1000001', '0100010', '0010100', '0001000'],
  accounts: ['sss0ccc', 'sss0ccc', 'sss0ccc', '0000000', 'ttt0ddd', 'ttt0ddd', 'ttt0ddd'],
  settings: ['0v00000', '0v00000', '0vbbbbb', '0v00000', '00000v0', 'bbbbbv0', '00000v0'],
  plus: ['0001000', '0001000', '0001000', '1111111', '0001000', '0001000', '0001000'],
  chevron: ['0100000', '0010000', '0001000', '0000100', '0001000', '0010000', '0100000'],
  info: ['0001000', '0000000', '0011000', '0001000', '0001000', '0001000', '0011100'],
  check: ['0000000', '0000001', '0000010', '1000100', '0101000', '0010000', '0000000'],
  lock: ['0011100', '0100010', '0100010', '1111111', '1110111', '1110111', '1111111'],
} as const;
export type DmIcon = keyof typeof ICONS;

const ICON_SHAPE: Record<DmIcon, Shape> = {
  month: 'square',
  txs: 'square',
  review: 'diamond',
  accounts: 'square',
  settings: 'square',
  plus: 'square',
  chevron: 'square',
  info: 'square',
  check: 'square',
  lock: 'square',
};

export function isDmIcon(name: string): name is DmIcon {
  return name in ICONS;
}

export function icon(name: DmIcon, opts: DmOptions = {}): string {
  return bitmap([...ICONS[name]], {
    ...opts,
    shape: ICON_SHAPE[name],
    height: opts.height ?? '1em',
  });
}

/** Empty-state art: small compositions of mixed shapes, each in its colour. */
export const ART = {
  bank: [
    '000000h000000',
    '0000ttttt0000',
    '00ttttttttt00',
    '0000000000000',
    '00v0v0c0v0v00',
    '00v0v000v0v00',
    '00v0v0s0v0v00',
    '0bbbbbbbbbbb0',
  ],
  plan: ['sssssssss0000', '0000000000000', 'tttttt0000000', '0000000000000', 'hhh0000000000'],
  list: [
    'c0bbbbbbbbb00',
    '0000000000000',
    's0bbbbbbb0000',
    '0000000000000',
    't0bbbbbbbbbb0',
    '0000000000000',
    'h0bbbbb000000',
  ],
  pair: [
    'sss0000000ccc',
    'sss000d000ccc',
    'sss0000d00ccc',
    '000bbbbbbt000',
    'sss0000d00ccc',
    'sss000d000ccc',
    'sss0000000ccc',
  ],
} as const;
export type ArtName = keyof typeof ART;

export function art(name: ArtName, height = '84px'): string {
  return bitmap([...ART[name]], { shape: 'core', ghost: true, tint: true, height });
}

/** The logo: two waves and a yellow point, on a dark tile. */
const LOGO_ROWS = [
  '.oo..oo..',
  'o..oo..oo',
  '.........',
  '.oo..oo..',
  'o..oo..oo',
  '.........',
  '.......y.',
];

export function logoMark(): string {
  let body = '';
  LOGO_ROWS.forEach((r, y) => {
    [...r].forEach((ch, x) => {
      if (ch === 'o') body += cell('circle', x, y, 'var(--ink)');
      else if (ch === 'y') body += cell('circle', x, y, 'var(--c-yellow)');
    });
  });
  return `<svg class="dm" viewBox="0 0 9 7" aria-hidden="true">${body}</svg>`;
}

/** A divider: a strip of every shape in its colour. */
export function rule(seq = 'scdthbqrv', cells = 72): string {
  let row = '';
  for (let x = 0; x < cells; x++) row += seq[x % seq.length];
  return bitmap([row], { tint: true, height: '10px' });
}

/** The steps of the cascade, each with its shape. */
export const CASCADE_STEPS = [
  { key: 'in', shape: 'circle' },
  { key: 'fixed', shape: 'square' },
  { key: 'spending', shape: 'triangle' },
  { key: 'free', shape: 'half' },
] as const;

/** One unlit row of the cascade: what the month shows before any bank. */
export function unlitRow(shape: Shape, cols = 16): string {
  return bitmap(['0'.repeat(cols)], {
    tint: true,
    ghost: true,
    ghostShape: shape,
    ghostOpacity: '.16',
    height: '14px',
    className: 'dmc__bar',
    preserveAspectRatio: 'xMinYMid meet',
  });
}

/** The titles: each letter takes the next shape, so a word shows the set. */
export const TITLE_SHAPES: Shape[] = ['square', 'circle', 'diamond', 'triangle'];

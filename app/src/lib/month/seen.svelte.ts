/*
 * What was said of the next month and closed with a tap: kept on this device,
 * by item and date, so that the next time is said again.
 */
import type { ComingUp } from '../api/client';

const KEY = 'rahvo-coming-seen';
/** The oldest are forgotten: their dates have passed. */
const MOST = 50;

function read(): string[] {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(KEY) ?? '[]');
    return Array.isArray(value) ? value.filter((one) => typeof one === 'string') : [];
  } catch {
    return [];
  }
}

const state = $state({ seen: read() });

const keyOf = ({ id, due }: ComingUp) => `${id}/${due.on}`;

export function wasSeen(one: ComingUp): boolean {
  return state.seen.includes(keyOf(one));
}

export function setSeen(one: ComingUp): void {
  state.seen = [...state.seen.filter((key) => key !== keyOf(one)), keyOf(one)].slice(-MOST);
  try {
    localStorage.setItem(KEY, JSON.stringify(state.seen));
  } catch {
    // Private mode: it lasts until the page closes.
  }
}

/* Credit cards in words and cells (docs/spec/07-credit-cards.md). */
import type { Account, Statement, StatementLine } from './api/client';
import { dayRange, monthName, shortDay } from './dates';
import { cell, TINT, type Shape } from './dm';
import { t, tn, type MessageKey } from './i18n/index.svelte';
import { mark } from './month/cascade';
import { amount } from './month/text';

const CELLS = 40;

/** How much of the limit is owed, in 40 cells. */
export function limitCells(owed: number, limit: number): string {
  const used = Math.round(Math.min(Math.max(owed / limit, 0), 1) * CELLS);
  let body = '';
  for (let x = 0; x < CELLS; x++) {
    body +=
      x < used
        ? cell('square', x, 0, 'var(--ink)')
        : cell('circle', x, 0, 'var(--dot)').replace('r=".42"', 'r=".18"');
  }
  return `<svg class="cd-limit" viewBox="0 0 ${CELLS} 1" aria-hidden="true">${body}</svg>`;
}

/** What is owed on a card; below zero it is in credit. Null when not known. */
export function owedOn(card: Account): number | null {
  // `0 - 0` and not `-0`, which would print as a minus.
  return card.balance_minor === null ? null : 0 - card.balance_minor;
}

/** The limit of a card: what the person typed, else what the bank says. */
export function limitOf({ card }: Account): number | null {
  // Zero is no limit to show.
  return (card?.settings.credit_limit_minor ?? card?.bank_limit_minor) || null;
}

/** Whether a card has what its statements are worked out from. */
export function hasDays({ card }: Account): boolean {
  return card !== null && card.settings.closing_day !== null && card.settings.due_day !== null;
}

/** "December statement" */
export function statementTitle({ month }: Statement): string {
  return t('cards.statement_title', { month: monthName(month) });
}

/** The chip a statement wears. `paidOn`: the day it was paid, when known. */
export function statusChip(
  statement: Statement,
  paidOn: string | null = null,
): { kind: 'brand' | 'warn' | 'ok' | 'bad'; text: string } {
  const day = shortDay(statement.due_on);
  switch (statement.status) {
    case 'open':
      return { kind: 'brand', text: t('cards.open') };
    case 'due':
      return { kind: 'warn', text: t('cards.due', { day }) };
    case 'partly_paid':
      return { kind: 'warn', text: t('cards.partly_paid') };
    case 'paid':
      return {
        kind: 'ok',
        text: paidOn ? t('cards.paid_on', { day: shortDay(paidOn) }) : t('cards.paid'),
      };
    case 'overdue':
      return { kind: 'bad', text: t('cards.overdue', { day }) };
  }
}

/** The days of a statement, and how much is on it. */
export function statementMeta(statement: Statement): string {
  return [
    dayRange(statement.from, statement.closes_on),
    statement.status === 'open' && t('cards.so_far'),
    // Only instalments: no need to say that nothing else was bought.
    (statement.purchases > 0 || statement.instalments === 0) &&
      tn('cards.purchases_count', statement.purchases),
    statement.instalments > 0 && tn('cards.instalments_count', statement.instalments),
  ]
    .filter(Boolean)
    .join(' · ');
}

/** A card in the list of accounts: where its statement stands. */
export function cardMeta(card: Account, statement: Statement | null | undefined): string {
  const kept: MessageKey = card.by_hand ? 'cards.by_hand' : 'cards.synced';
  const parts = [t(kept)];
  if (card.by_hand && card.card?.settings.entry === 'statements') parts.push(t('cards.one_line'));
  if (!hasDays(card)) parts.push(t('cards.no_days'));
  else if (statement) {
    const month = monthName(statement.month);
    const total = amount(statement.total_minor, card.currency);
    const left = amount(statement.left_minor, card.currency);
    if (statement.status === 'open') {
      parts.push(t('cards.closes', { month, day: shortDay(statement.closes_on) }));
      parts.push(t('cards.amount_so_far', { amount: total }));
    } else {
      const key = statement.status === 'overdue' ? 'cards.left_overdue' : 'cards.left_due';
      parts.push(t(key, { month, amount: left, day: shortDay(statement.due_on) }));
    }
  }
  return parts.join(' · ');
}

/** Where a purchase counts in the month, as its shape. */
export function lineMark(line: StatementLine, type: string | undefined): string {
  let shape: Shape = 'quarter';
  if (line.amount_minor > 0) shape = 'circle';
  else if (line.instalment || type === 'fixed') shape = 'square';
  else if (type === 'variable') shape = 'triangle';
  return mark(shape, TINT[shape]);
}

/** Lines by the day of the purchase, as they come: newest first. */
export function byDay(lines: readonly StatementLine[]): { day: string; lines: StatementLine[] }[] {
  const days: { day: string; lines: StatementLine[] }[] = [];
  for (const line of lines) {
    const last = days.at(-1);
    if (last?.day === line.on) last.lines.push(line);
    else days.push({ day: line.on, lines: [line] });
  }
  return days;
}

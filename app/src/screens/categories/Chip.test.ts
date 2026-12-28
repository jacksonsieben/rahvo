/* The chip of a transaction's category, and the red mark of one without. */
import { render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it } from 'vitest';
import type { Category } from '../../lib/api/client';
import { MARKS, markOf, noneMark } from '../../lib/categories';
import { TINT } from '../../lib/dm';
import { setLocale } from '../../lib/i18n/index.svelte';
import Chip from './Chip.svelte';

const groceries = {
  id: 'c1',
  name: 'Groceries',
  mark: 'square',
  archived_at: null,
} as unknown as Category;

describe('Chip', () => {
  afterEach(() => setLocale('en'));

  it('marks a transaction without a category in red, with its own label', () => {
    const { container } = render(Chip, { category: undefined });
    const chip = screen.getByRole('img', { name: 'Uncategorised' });
    expect(chip).toHaveClass('ca-chip--none');
    const mark = container.querySelector('.ca-none-mark');
    expect(mark).not.toBeNull();
    expect(mark?.getAttribute('stroke')).toBe('var(--neg)');
  });

  it('says it in Portuguese too', () => {
    setLocale('pt-BR');
    render(Chip, { category: undefined });
    expect(screen.getByRole('img', { name: 'Sem categoria' })).toBeInTheDocument();
  });

  it('shows a category with its own mark, never the red one', () => {
    const { container } = render(Chip, { category: groceries });
    expect(screen.getByText('Groceries')).toBeInTheDocument();
    expect(container.querySelector('.ca-none-mark')).toBeNull();
  });

  it('is a mark no category can choose, in a red no category uses', () => {
    for (const mark of MARKS) {
      expect(markOf({ mark })).not.toBe(noneMark());
      expect(TINT[mark]).not.toBe('var(--neg)');
    }
  });
});

/*
 * Categories as the screens use them: which ones to offer, how they are drawn,
 * and what is typed about one. No state and no requests here: see
 * entry/desk.svelte.ts.
 */
import type {
  Category,
  CategoryKind,
  CategoryMark,
  Month,
  NewCategory,
  PlanItem,
  Transaction,
} from './api/client';
import { cell, TINT } from './dm';
import { itemState } from './entry/draft';

/** The marks there are, in the order the form shows them. */
export const MARKS: readonly CategoryMark[] = [
  'square',
  'triangle',
  'quarter',
  'vbar',
  'circle',
  'half',
  'ring',
  'bar',
];

/** A category's shape in its colour. */
export function markOf({ mark }: Pick<Category, 'mark'>, size = 16, fill: string = TINT[mark]) {
  return `<svg class="dm" viewBox="0 0 1 1" style="height:${size}px;width:${size}px" aria-hidden="true">${cell(mark, 0, 0, fill)}</svg>`;
}

/**
 * The mark of a transaction without a category: a red ring with "!". Not one of
 * MARKS, so no category can take it, and drawn in --neg, the alert red no
 * category colour uses.
 */
export function noneMark(size = 16) {
  return `<svg class="ca-none-mark" viewBox="0 0 16 16" style="height:${size}px;width:${size}px" aria-hidden="true" fill="none" stroke="var(--neg)" stroke-width="2" stroke-linecap="round"><circle cx="8" cy="8" r="7"/><path d="M8 4.5v4.5"/><path d="M8 11.8v.01" stroke-width="2.4"/></svg>`;
}

/** Whether the pickers have it: not archived, merged away or hidden. */
export function isOffered(category: Category): boolean {
  return !category.hidden && category.archived_at === null && category.merged_into === null;
}

export interface Branch {
  parent: Category;
  children: Category[];
}

/** The categories the pickers have, each top-level one with its children. */
export function treeOf(categories: readonly Category[], kind: CategoryKind): Branch[] {
  const offered = categories.filter((one) => one.kind === kind && isOffered(one));
  const known = new Set(offered.map(({ id }) => id));
  // One the user put inside a built-in category they hid later still shows.
  const isTop = ({ parent }: Category) => parent === null || !known.has(parent);
  return offered.filter(isTop).map((parent) => ({
    parent,
    children: offered.filter((one) => one.parent === parent.id),
  }));
}

/** A category with its children: what its total and its list are made of. */
export function familyOf(categories: readonly Category[], id: string): string[] {
  return [id, ...categories.filter((one) => one.parent === id).map((one) => one.id)];
}

/** What a category amounts to in a month, with its children. */
export function totalOf(
  month: Pick<Month, 'categories'> | null | undefined,
  categories: readonly Category[],
  id: string,
): number {
  const family = familyOf(categories, id);
  return (month?.categories ?? [])
    .filter(({ category }) => family.includes(category))
    .reduce((sum, { total_minor }) => sum + total_minor, 0);
}

/** How many transactions have a category or one of its children. */
export function countOf(categories: readonly Category[], id: string): number {
  const family = familyOf(categories, id);
  return categories
    .filter((one) => family.includes(one.id))
    .reduce((sum, { transactions }) => sum + transactions, 0);
}

/** The kind of category a transaction takes; null when it takes none. */
export function kindFor({ flow }: Pick<Transaction, 'flow'>): CategoryKind | null {
  return flow === 'expense' || flow === 'income' ? flow : null;
}

/**
 * The plan item, other than `except`, that covers a category already: by
 * itself, through its parent, or through one of its children.
 */
export function coveredElsewhere(
  id: string,
  except: string | null,
  items: readonly PlanItem[],
  categories: readonly Category[],
  start: string,
): PlanItem | undefined {
  const parent = categories.find((one) => one.id === id)?.parent;
  const meets = new Set([...familyOf(categories, id), ...(parent ? [parent] : [])]);
  return items.find((item) => {
    if (item.id === except) return false;
    const state = itemState(item, start);
    return [state?.now, state?.next].some(
      (version) => version?.active && version.categories.some((one) => meets.has(one)),
    );
  });
}

/* -------------------------------------------------------------- the form */

export interface CategoryDraft {
  name: string;
  kind: CategoryKind;
  /** Empty for the top level: a select has no null. */
  parent: string;
  mark: CategoryMark;
}

export function emptyCategory(kind: CategoryKind = 'expense', parent = ''): CategoryDraft {
  return { name: '', kind, parent, mark: 'half' };
}

export function categoryDraft({ name, kind, parent, mark }: Category): CategoryDraft {
  return { name, kind, parent: parent ?? '', mark };
}

export function categoryBody(draft: CategoryDraft): NewCategory {
  const { name, kind, parent, mark } = draft;
  return { name: name.trim(), kind, parent: parent || null, mark };
}

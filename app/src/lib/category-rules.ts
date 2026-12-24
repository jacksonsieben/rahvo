/*
 * Rules about categories, and why a transaction has the one it has (spec 05),
 * in words and as they are typed. No state and no requests here: see
 * entry/desk.svelte.ts.
 */
import type {
  CategoryKind,
  CategoryMove,
  CategoryQuestion,
  CategoryRule,
  CategoryRulePreview,
  CategorySuggestion,
  NewCategoryRule,
  RuleConditions,
  Transaction,
} from './api/client';
import { listOf, monthName } from './dates';
import type { Errors } from './entry/draft';
import { t, tn } from './i18n/index.svelte';
import { parseMoney, typedMoney } from './money';
import { amount } from './month/text';
import { shortIban } from './review';

type Named = readonly { id: string; name: string }[];

/** A piece of a sentence; what tells it from another is strong. */
export interface Piece {
  text: string;
  strong: boolean;
}

/** A sentence cut around its `{what}`, which is the strong piece. */
function pieces(template: string, what: string): Piece[] {
  return template
    .split(/(\{what\})/)
    .filter(Boolean)
    .map((text) => (text === '{what}' ? { text: what, strong: true } : { text, strong: false }));
}

/**
 * What a rule fits, a sentence for each condition. `offered`: said of the
 * payments themselves ("payments that say…"), not as a list of conditions.
 */
export function conditionTexts(
  when: RuleConditions,
  kind: CategoryKind,
  accounts: Named,
  offered = false,
): Piece[][] {
  const way = when.side ?? (kind === 'income' ? 'in' : 'out');
  const said: Piece[][] = [];
  const say = (template: string, what = '') => said.push(pieces(template, what));
  if (when.payee) say(t(`crules.when_payee_${way}`), when.payee);
  if (when.counterparty_iban) say(t(`crules.when_iban_${way}`), shortIban(when.counterparty_iban));
  if (when.description) {
    const quoted = t('crules.quoted', { text: when.description });
    say(t(offered ? 'crules.when_says' : 'crules.when_description'), quoted);
  }
  if (when.account_id) {
    const account = accounts.find(({ id }) => id === when.account_id)?.name ?? '—';
    say(t('crules.when_account'), account);
  }
  // Who it is to or from says it already.
  if (when.side && !(offered && (when.payee || when.counterparty_iban)))
    say(t(`crules.when_side_${when.side}`));
  const { amount: limits, days } = when;
  if (limits && limits.above_minor !== null)
    say(t('crules.when_above'), amount(limits.above_minor, limits.currency));
  if (limits && limits.below_minor !== null)
    say(t('crules.when_below'), amount(limits.below_minor, limits.currency));
  if (days) say(t('crules.when_days'), t('crules.day_range', { from: days.from, to: days.to }));
  return said;
}

/** What a rule set, under it in the list; for one that sets nothing, why. */
export function ruleCount(rule: CategoryRule): string {
  if (rule.transactions === 0) {
    return rule.overtaken > 0 ? tn('crules.overtaken', rule.overtaken) : t('crules.sets_none');
  }
  const closed = rule.closed_transactions;
  return [
    tn('categories.count', rule.transactions),
    closed > 0 && t('crules.in_closed', { count: closed }),
  ]
    .filter(Boolean)
    .join(' · ');
}

/** Why Rahvo thinks of a category, and how sure it is. */
export function suggestionText(found: CategorySuggestion, name: string): string {
  const { reason, similar } = found;
  const why =
    reason === 'merchant_code'
      ? t('category.why_merchant_code', { name })
      : tn(`category.why_${reason}`, similar, { name });
  const said = `${why} · ${t('category.sure', { percent: found.confidence_pct })}.`;
  return t(found.accepted ? 'category.suggested_auto' : 'category.suggested', { why: said });
}

/** The category Rahvo only asks about, on what has none. */
export function askedOf(tx: Pick<Transaction, 'category' | 'suggestion'>) {
  return tx.category === null && tx.suggestion && !tx.suggestion.accepted ? tx.suggestion : null;
}

/** What the chip says when the person didn't choose the category: "auto" or "rule". */
export function setBy(tx: Pick<Transaction, 'category' | 'category_rule_id' | 'suggestion'>) {
  if (tx.category === null) return '';
  if (tx.suggestion?.accepted) return t('category.auto_tag');
  return tx.category_rule_id ? t('category.rule_tag') : '';
}

/** "3 payments to Corner Kiosk" */
export function groupTitle({ transactions }: CategoryQuestion): string {
  const [newest] = transactions;
  const name = newest?.counterparty_name || newest?.description || '—';
  const way = (newest?.amount_minor ?? 0) < 0 ? 'to' : 'from';
  return tn(`groups.${way}`, transactions.length, { name });
}

/** "35 transactions change from Transport to Eating out" */
export function moveText(
  { from, to, transactions }: CategoryMove,
  nameOf: (category: string | null) => string,
): string {
  return tn('crules.move', transactions, { from: nameOf(from), to: nameOf(to) });
}

/** "8 of them in closed months: October and November."; empty when none is. */
export function closedText({ closed }: Pick<CategoryRulePreview, 'closed'>): string {
  const touched = closed.filter(({ transactions }) => transactions > 0);
  if (touched.length === 0) return '';
  const count = touched.reduce((sum, { transactions }) => sum + transactions, 0);
  const months = listOf(touched.map(({ month }) => monthName(month)));
  return t(touched.length === 1 ? 'offer.closed_one' : 'offer.closed_other', { count, months });
}

/* ------------------------------------------------------------- the offer */

/** A category for one or several transactions, and the rule offered with it. */
export interface Offer {
  ids: string[];
  /** Empty until one is chosen. */
  category: string;
  /** The ways to know the next one like them, the surest first. */
  options: RuleConditions[];
  /** Which of them. */
  at: number;
  /** What was typed in place of the payee or the words; null keeps them. */
  text: string | null;
  /** The rule is kept. */
  keep: boolean;
}

export function emptyOffer(ids: string[] = []): Offer {
  return { ids, category: '', options: [], at: 0, text: null, keep: true };
}

/** The rule of an offer, as it was typed; null when there is none to keep. */
export function offeredRule({ options, at, text, keep }: Offer): RuleConditions | null {
  const option = options[at];
  if (!keep || !option) return null;
  const by = byOf(option);
  return text === null || by === 'counterparty_iban' ? option : { ...option, [by]: text.trim() };
}

/** What an offered rule can know the next payment by. */
export type By = 'payee' | 'counterparty_iban' | 'description';

/** Which one these conditions go by. */
export function byOf(when: RuleConditions): By {
  if (when.counterparty_iban !== null) return 'counterparty_iban';
  return when.payee !== null ? 'payee' : 'description';
}

/** Whether it says enough to be a rule: the API refuses less. */
export function saysEnough(when: RuleConditions): boolean {
  const said = (text: string | null) => text?.match(/[\p{L}\p{N}]/gu)?.length ?? 0;
  if (when.payee !== null) return said(when.payee) > 0;
  return when.description === null || said(when.description) >= 3;
}

/* -------------------------------------------------------------- the form */

/** The conditions a rule can have, in the order the form shows them. */
export const CONDITIONS = [
  'payee',
  'iban',
  'description',
  'account',
  'side',
  'above',
  'below',
  'days',
] as const;
export type Condition = (typeof CONDITIONS)[number];

export interface CategoryRuleDraft {
  /** The conditions on the form. */
  shown: Condition[];
  payee: string;
  iban: string;
  description: string;
  account: string;
  side: 'out' | 'in';
  currency: string;
  above: string;
  below: string;
  from: string;
  to: string;
  category: string;
  /** The rule as it was goes on, for what this one no longer fits. */
  keepRest: boolean;
}

export function emptyCategoryRule(): CategoryRuleDraft {
  return {
    shown: [],
    payee: '',
    iban: '',
    description: '',
    account: '',
    side: 'out',
    currency: 'EUR',
    above: '',
    below: '',
    from: '1',
    to: '31',
    category: '',
    keepRest: true,
  };
}

/** `currency` is the one of an amount to add. */
export function categoryRuleDraft(
  { when, category }: NewCategoryRule,
  currency: string,
): CategoryRuleDraft {
  const { payee, counterparty_iban: iban, description, account_id, side, amount, days } = when;
  const above = amount?.above_minor ?? null;
  const below = amount?.below_minor ?? null;
  const has: Record<Condition, unknown> = {
    payee,
    iban,
    description,
    account: account_id,
    side,
    above,
    below,
    days,
  };
  const inCurrency = amount?.currency ?? currency;
  const typed = (minor: number | null) => (minor === null ? '' : typedMoney(minor, inCurrency));
  return {
    shown: CONDITIONS.filter((one) => has[one] !== null),
    payee: payee ?? '',
    iban: iban ?? '',
    description: description ?? '',
    account: account_id ?? '',
    side: side ?? 'out',
    currency: inCurrency,
    above: typed(above),
    below: typed(below),
    from: String(days?.from ?? 1),
    to: String(days?.to ?? 31),
    category,
    keepRest: true,
  };
}

export function categoryRuleBody(draft: CategoryRuleDraft): NewCategoryRule {
  const has = (one: Condition) => draft.shown.includes(one);
  const text = (one: 'payee' | 'iban' | 'description' | 'account') =>
    has(one) ? draft[one].trim() || null : null;
  const limit = (one: 'above' | 'below') =>
    has(one) ? parseMoney(draft[one], draft.currency) : null;
  const above_minor = limit('above');
  const below_minor = limit('below');
  const limited = above_minor !== null || below_minor !== null;
  return {
    when: {
      payee: text('payee'),
      description: text('description'),
      counterparty_iban: text('iban'),
      account_id: text('account'),
      side: has('side') ? draft.side : null,
      amount: limited ? { currency: draft.currency, above_minor, below_minor } : null,
      days: has('days') ? { from: Number(draft.from), to: Number(draft.to) } : null,
    },
    category: draft.category,
  };
}

/** What is wrong with a rule, by condition. */
export function checkCategoryRule(draft: CategoryRuleDraft): Errors {
  const errors: Errors = {};
  const isDay = (typed: string) => {
    const day = typed.trim();
    return /^\d{1,2}$/.test(day) && Number(day) >= 1 && Number(day) <= 31;
  };
  for (const one of draft.shown) {
    if (one === 'side') continue;
    if (one === 'days') {
      if (!isDay(draft.from) || !isDay(draft.to)) errors.days = t('crules.day_wrong');
    } else if (!draft[one].trim()) {
      errors[one] = t('crules.condition_missing');
    } else if (one === 'above' || one === 'below') {
      if (parseMoney(draft[one], draft.currency) === null)
        errors[one] = t('entry.amount_signed', { example: typedMoney(1500, draft.currency) });
    }
  }
  if (draft.shown.every((one) => one === 'side')) errors.shown = t('crules.none_left');
  return errors;
}

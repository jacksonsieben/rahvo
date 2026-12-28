/* The words of the review queue and of the rules its answers make (spec 03). */
import type {
  MoneySide,
  NewRule,
  PairChoice,
  RejectedTransfer,
  ReviewTransaction,
  Rule,
  TransferPair,
  TransferSignal,
} from './api/client';
import { shortDay } from './dates';
import { t, tn, type MessageKey } from './i18n/index.svelte';
import { amount } from './month/text';

/** What a rule does with the money it knows: an account's id, or this. */
export const NEVER = 'never';

export interface RuleDraft {
  account: string;
  /** Whether the money leaves that account or arrives in it. */
  way: MoneySide;
  by: 'iban' | 'description';
  text: string;
  /** The account on the other side, or `NEVER` a transfer. */
  to: string;
}

type Named = readonly { id: string; name: string }[];

const nameIn = (accounts: Named, id: string) => accounts.find((one) => one.id === id)?.name ?? '—';

export function emptyRule(): RuleDraft {
  return { account: '', way: 'out', by: 'description', text: '', to: NEVER };
}

export function ruleDraft(rule: Rule | NewRule): RuleDraft {
  return {
    account: rule.account_id,
    way: rule.way,
    by: rule.counterparty_iban ? 'iban' : 'description',
    text: rule.counterparty_iban ?? rule.description ?? '',
    to: rule.to_account_id ?? NEVER,
  };
}

export function ruleBody({ account, way, by, text, to }: RuleDraft): NewRule {
  const said = text.trim();
  return {
    account_id: account,
    way,
    counterparty_iban: by === 'iban' ? said : null,
    description: by === 'description' ? said : null,
    to_account_id: to === NEVER ? null : to,
  };
}

/** "PT50…1234" */
export function shortIban(iban: string): string {
  const plain = iban.replace(/\s/g, '');
  return plain.length > 10 ? `${plain.slice(0, 4)}…${plain.slice(-4)}` : plain;
}

/** A rule as a sentence: what it does from now on. */
export function ruleText(rule: Rule | NewRule, accounts: Named): string {
  const values = {
    from: nameIn(accounts, rule.account_id),
    what: rule.counterparty_iban ? shortIban(rule.counterparty_iban) : (rule.description ?? ''),
  };
  const by = rule.counterparty_iban ? 'iban' : 'text';
  return rule.to_account_id
    ? t(`rules.${by}_transfer_${rule.way}`, {
        ...values,
        to: nameIn(accounts, rule.to_account_id),
      })
    : t(`rules.${by}_never_${rule.way}`, values);
}

/** Whether the words of a rule are enough to try it: the API asks for as many. */
export function wordsSayEnough(words: string): boolean {
  return words.split('*').some((part) => (part.match(/[\p{L}\p{N}]/gu)?.length ?? 0) >= 3);
}

/** What a side of a question says under its amount. */
export function sideText(tx: ReviewTransaction): string {
  const parts = [tx.description, tx.counterparty_name];
  if (tx.counterparty_iban) parts.push(shortIban(tx.counterparty_iban));
  return [...new Set(parts.filter(Boolean))].join(' · ') || t('review.no_text');
}

export function sideAmount(tx: ReviewTransaction): string {
  return amount(tx.amount_minor, tx.currency, { sign: true });
}

const SIGNALS: Record<TransferSignal, MessageKey | null> = {
  // Said by the amount and the days.
  converted: null,
  same_amount: null,
  days_apart: null,
  debit_iban: 'review.why_debit_iban',
  credit_iban: 'review.why_credit_iban',
  other_iban: 'review.why_other_iban',
  reference: 'review.why_reference',
  own_name: 'review.why_own_name',
  wording: 'review.why_wording',
  pays_card: 'review.why_pays_card',
  statement_total: 'review.why_statement_total',
};

/** Why Rahvo thinks so, and how sure it is. */
export function whyText(choice: PairChoice): string {
  const signals = choice.signals.map((signal) => SIGNALS[signal]).filter((key) => key !== null);
  return [
    t(choice.signals.includes('converted') ? 'review.why_converted' : 'review.why_amount'),
    choice.days_apart === 0 ? t('review.why_same_day') : tn('review.why_days', choice.days_apart),
    ...signals.map((key) => t(key)),
    t('review.why_sure', { percent: choice.confidence_pct }),
  ].join(' · ');
}

/** What was said to be no transfer, in a line. */
export function rejectedText(no: RejectedTransfer, accounts: Named): string {
  if (no.iban) return t('review.no_own_account', { iban: shortIban(no.iban) });
  const side = (tx: ReviewTransaction) =>
    `${nameIn(accounts, tx.account_id)} ${sideAmount(tx)} (${shortDay(tx.booked_on)})`;
  const missing = no.account_id ? nameIn(accounts, no.account_id) : '—';
  return t('review.no_pair', {
    from: no.debit ? side(no.debit) : missing,
    to: no.credit ? side(no.credit) : missing,
  });
}

/** The words of a text, without case nor accents. */
function wordsOf(text: string): string[] {
  return (
    text
      .normalize('NFD')
      .replace(/\p{M}/gu, '')
      .toLowerCase()
      .match(/[\p{L}\p{N}]+/gu) ?? []
  );
}

/**
 * The account kept by hand whose name is in what a transaction says, word for
 * word; the one with the longest name when several are. None when two tie.
 */
export function namedAccount(
  tx: Pick<ReviewTransaction, 'description' | 'counterparty_name' | 'account_id'>,
  accounts: readonly { id: string; name: string; by_hand: boolean }[],
): string | null {
  const said = ` ${wordsOf(`${tx.description} ${tx.counterparty_name ?? ''}`).join(' ')} `;
  let best: { id: string; size: number } | null = null;
  let tie = false;
  for (const account of accounts) {
    if (!account.by_hand || account.id === tx.account_id) continue;
    const name = wordsOf(account.name);
    if (name.length === 0 || !said.includes(` ${name.join(' ')} `)) continue;
    if (best && name.length === best.size) tie = true;
    else if (!best || name.length > best.size) {
      best = { id: account.id, size: name.length };
      tie = false;
    }
  }
  return best && !tie ? best.id : null;
}

/**
 * "Another of my accounts…": the transaction of a pair question whose other
 * side isn't any offered, and the pairs that then say no. The side every choice
 * shares; with one choice, the one that names an account kept by hand, else
 * the money out.
 */
export function betweenOf(
  question: { choices: PairChoice[]; none: TransferPair[] },
  accounts: readonly { id: string; name: string; by_hand: boolean }[],
): { tx: ReviewTransaction; not: TransferPair[] } | null {
  const [first] = question.choices;
  if (!first) return null;
  const all = (pick: (choice: PairChoice) => string, id: string) =>
    question.choices.every((choice) => pick(choice) === id);
  const debits = all(({ debit }) => debit.id, first.debit.id);
  const credits = all(({ credit }) => credit.id, first.credit.id);
  let tx = first.debit;
  if (credits && !debits) tx = first.credit;
  else if (credits && debits && !namedAccount(first.debit, accounts)) {
    if (namedAccount(first.credit, accounts)) tx = first.credit;
  }
  return { tx, not: pairsOf(question, tx.id) };
}

/** The pairs offered with a transaction on one side, each once. */
function pairsOf(
  question: { choices: PairChoice[]; none: TransferPair[] },
  id: string,
): TransferPair[] {
  const seen = new Set<string>();
  return [...question.choices.flatMap(({ pairs }) => pairs), ...question.none].filter((pair) => {
    const key = `${pair.debit_transaction_id} ${pair.credit_transaction_id}`;
    const about = pair.debit_transaction_id === id || pair.credit_transaction_id === id;
    if (!about || seen.has(key)) return false;
    seen.add(key);
    return true;
  });
}

/** "Went to Savings": a choice's own transaction, said of the account it names. */
export interface NamedChoice {
  tx: ReviewTransaction;
  /** The account kept by hand it names. */
  account: string;
  /** The pairs offered with it, which it then is not. */
  not: TransferPair[];
}

/**
 * For each choice of a pair question, the side that differs from the other
 * choices when it names an account kept by hand: two transfers out to "TRF P
 * Savings" and "TRF P Holidays" offered against one deposit went each to its
 * own account. Null for a choice that names none, and for every choice when
 * there is one choice or no side differs.
 */
export function namedChoices(
  question: { choices: PairChoice[]; none: TransferPair[] },
  accounts: readonly { id: string; name: string; by_hand: boolean }[],
): (NamedChoice | null)[] {
  const { choices } = question;
  const [first] = choices;
  const none = choices.map(() => null);
  if (!first || choices.length < 2) return none;
  const same = (pick: (choice: PairChoice) => string) =>
    choices.every((choice) => pick(choice) === pick(first));
  const debits = same(({ debit }) => debit.id);
  const credits = same(({ credit }) => credit.id);
  if (debits === credits) return none;
  return choices.map((choice) => {
    const tx = debits ? choice.credit : choice.debit;
    const account = namedAccount(tx, accounts);
    return account ? { tx, account, not: pairsOf(question, tx.id) } : null;
  });
}

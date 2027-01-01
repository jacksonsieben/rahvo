import { tick } from 'svelte';
import {
  ApiError,
  type Account,
  type Api,
  type Categorised,
  type Category,
  type CategoryKind,
  type CategoryQuestion,
  type CategoryRule,
  type CategoryRuleChange,
  type Change,
  type ChildrenGo,
  type DeclinedInstalment,
  type Flow,
  type InstalmentCorrection,
  type InstalmentPlan,
  type InstalmentsEnd,
  type MonthItem,
  type NewPlanItem,
  type NewRule,
  type NewTransaction,
  type PlanItem,
  type PlanItemVersion,
  type PlanOutlook,
  type RejectedTransfer,
  type ReviewAnswer,
  type ReviewQuestion,
  type Rule,
  type Statement,
  type Transaction,
  type TransferPair,
} from '../api/client';
import { addDays, monthName, nextMonth } from '../dates';
import { errorText } from '../errors';
import {
  categoryBody,
  categoryDraft,
  coveredElsewhere,
  emptyCategory,
  kindFor,
  type CategoryDraft,
} from '../categories';
import {
  categoryRuleBody,
  categoryRuleDraft,
  checkCategoryRule,
  emptyCategoryRule,
  emptyOffer,
  offeredRule,
  saysEnough,
  type CategoryRuleDraft,
  type Offer,
} from '../category-rules';
import { locale, t, tn } from '../i18n/index.svelte';
import { isSplit, toCome } from '../instalments';
import { parseMoney, typedMoney } from '../money';
import type { MonthData } from '../month/data.svelte';
import { amount, recognises } from '../month/text';
import { maySkip, skipWords } from '../rhythm';
import {
  accountBody,
  bodyOf,
  byHand,
  cardBody,
  cardDraft,
  cardSettings,
  checkAccount,
  checkCard,
  checkItem,
  checkCorrection,
  checkSplit,
  correctionBody,
  correctionDraft,
  correctionOf,
  checkTransaction,
  emptyCard,
  emptyCorrection,
  emptySplit,
  itemBody,
  itemDraft,
  itemState,
  isCorrected,
  splitBody,
  splitOf,
  transactionBody,
  transactionDraft,
  versionOf,
  withVersion,
  type AccountDraft,
  type CardDraft,
  type Errors,
  type ItemDraft,
  type CorrectionDraft,
  type SplitDraft,
  type TransactionDraft,
} from './draft';
import {
  emptyRule,
  namedAccount,
  NEVER,
  ruleBody,
  ruleDraft,
  wordsSayEnough,
  type RuleDraft,
} from '../review';
import { checkRepeat, emptyRepeat, suggestedRepeat, type RepeatChoice } from './repeat';
import { editable } from './text';

export type Mode =
  | 'new-tx'
  | 'edit-tx'
  | 'tx'
  | 'pick-category'
  | 'offer-category'
  | 'pick-for-several'
  | 'category-group'
  | 'edit-category-rule'
  | 'delete-tx'
  | 'ignore-tx'
  | 'refund-tx'
  | 'between-tx'
  | 'undo-transfer'
  | 'split-tx'
  | 'plan'
  | 'end-plan'
  | 'correct-instalment'
  | 'new-rule'
  | 'edit-rule'
  | 'new-item'
  | 'edit-item'
  | 'delete-item'
  | 'skip-item'
  | 'new-account'
  | 'new-card'
  | 'edit-card'
  | 'new-category'
  | 'edit-category'
  | 'merge-category'
  | 'archive-category'
  | 'delete-category';

/** Where the focus goes when the panel changes. */
export type Focus = 'field' | 'panel' | 'error';

/** Payments that repeat, which Review suggests a plan item for. */
export type Suggested = Extract<ReviewQuestion, { question: 'plan_item' }>;

/** "Between my accounts", of the open transaction. */
export interface BetweenDraft {
  /** The account on the other side. */
  account: string;
  /** The rule for the next ones like it, still without that account. */
  rule: NewRule | null;
  keep: boolean;
  /** What the description must say, for a rule that goes by it. */
  words: string;
  /** The pairs a review question offered it in: saying this says no to them. */
  not: TransferPair[];
  /** Opened from a review question, where it goes back to. */
  review: boolean;
}

/**
 * Everything written by hand passes here: the accounts, transactions and plan
 * items loaded, the form that is open, what it saves and how to undo it. It
 * lives above the screens because the top bar opens forms too.
 */
export class Desk {
  accounts = $state.raw<Account[]>([]);
  transactions = $state.raw<Transaction[]>([]);
  items = $state.raw<PlanItem[]>([]);
  /** When the items that don't come every month fall; null until it is known. */
  outlook = $state.raw<PlanOutlook | null>(null);
  categories = $state.raw<Category[]>([]);
  /** The expenses and income without a category. */
  uncategorised = $state.raw<Transaction[]>([]);
  /** What the list of transactions shows: 'all', 'none' (no category) or a category. */
  filter = $state('all');
  /** The transactions of the category filtered by; null until they are known. */
  inCategory = $state.raw<Transaction[] | null>(null);
  /** The rules about categories, in the order they apply. */
  categoryRules = $state.raw<CategoryRule[]>([]);
  /** What has no category, by payee. */
  groups = $state.raw<CategoryQuestion[]>([]);
  /** The transactions ticked to be categorised at once; null when not selecting. */
  picked = $state.raw<string[] | null>(null);
  /** The card purchases paid in instalments. */
  plans = $state.raw<InstalmentPlan[]>([]);
  /** The lines that read like an instalment and were said not to be. */
  declined = $state.raw<DeclinedInstalment[]>([]);
  loaded = $state(false);
  error = $state<unknown>(null);

  /** What waits for an answer; null until it is known. */
  questions = $state.raw<ReviewQuestion[] | null>(null);
  rules = $state.raw<Rule[]>([]);
  rejected = $state.raw<RejectedTransfer[]>([]);
  reviewError = $state<unknown>(null);

  mode = $state<Mode | null>(null);
  /** The transaction or plan item the panel is about. */
  id = $state<string | null>(null);
  tx = $state<TransactionDraft>(emptyTransaction('', ''));
  item = $state<ItemDraft>(emptyItem());
  /** A payment of the ones the new item was suggested from: it answers Review. */
  suggested = $state<string | null>(null);
  account = $state<AccountDraft>(emptyAccount());
  card = $state<CardDraft>(emptyCard('EUR'));
  category = $state<CategoryDraft>(emptyCategory());
  merge = $state<{ into: string; children: ChildrenGo }>({ into: '', children: 'top_level' });
  split = $state<SplitDraft>(emptySplit());
  /** What is said of one instalment of the open plan. */
  correction = $state<CorrectionDraft>(emptyCorrection());
  /** How the open plan ends, and on which statement. */
  end = $state<InstalmentsEnd>({ month: '', why: 'paid_off' });
  rule = $state<RuleDraft>(emptyRule());
  between = $state<BetweenDraft>({
    account: '',
    rule: null,
    keep: true,
    words: '',
    not: [],
    review: false,
  });
  /** The transaction a review question is about, when the list doesn't have it. */
  #reviewed = $state.raw<Transaction | null>(null);
  /** The category chosen for one or a group, and the rule that goes with it. */
  offer = $state<Offer>(emptyOffer());
  categoryRule = $state<CategoryRuleDraft>(emptyCategoryRule());
  errors = $state.raw<Errors>({});
  /** Why the last request failed, with what was typed still there. */
  failed = $state('');
  /** It asked whether to leave what is typed. */
  leaving = $state(false);
  busy = $state(false);
  focus = $state.raw<{ on: Focus } | null>(null);
  toast = $state.raw<{ text: string; undo: (() => Promise<unknown>) | null } | null>(null);

  #was = '';
  #opener: HTMLElement | null = null;
  #asked = 0;
  #reviewAsked = 0;

  constructor(
    private readonly api: () => Api,
    private readonly month: MonthData,
    /** The day it is for the person. */
    readonly today: () => string,
  ) {}

  /* ------------------------------------------------------- what is there */

  /** Whether the open month is known, even if there is none yet. */
  get ready(): boolean {
    return this.month.view !== null;
  }
  get open() {
    return this.month.view?.month ?? null;
  }
  /** The currency of the month and the plan. */
  get currency(): string {
    return this.month.view?.currency ?? 'EUR';
  }
  /** The first day of the open period. */
  get start(): string {
    return this.open?.period.start ?? `${this.today().slice(0, 7)}-01`;
  }
  /** The first day of the period after it. */
  get nextStart(): string {
    return this.open ? addDays(this.open.period.end, 1) : nextMonth(this.today());
  }
  get monthName(): string {
    return monthName(this.open?.period.month ?? this.today());
  }
  get nextName(): string {
    return monthName(nextMonth(this.open?.period.month ?? this.today()));
  }
  get yesterday(): string {
    return addDays(this.today(), -1);
  }
  get handAccounts(): Account[] {
    return byHand(this.accounts);
  }
  /** The fixed items and envelopes in the plan, now or from next month. */
  get planItems(): PlanItem[] {
    return this.items.filter(
      (item) => editable(item) && itemState(item, this.start) && !this.isFinished(item.id),
    );
  }
  /** A one-off item that was paid, or won't happen: it has left the plan. */
  isFinished(id: string): boolean {
    return this.outlook?.finished.includes(id) ?? false;
  }
  /** When an item that doesn't come every month comes next. */
  aheadOf(id: string | null) {
    return this.outlook?.items.find((item) => item.id === id);
  }
  /** What the Plan screen shows: those and the savings. */
  get planned(): PlanItem[] {
    return this.items.filter(
      (item) =>
        (item.type === 'saving' || editable(item)) &&
        itemState(item, this.start) &&
        // It stays in the month it was paid in.
        (!this.isFinished(item.id) || this.itemInMonth(item.id)),
    );
  }
  /**
   * Where a saving can go: a savings account, or an investment account the
   * month follows (what moves into it counts as Saving).
   */
  get savingAccounts(): Account[] {
    return this.accounts.filter(
      ({ kind, tracked }) => kind === 'savings' || (kind === 'investment' && tracked),
    );
  }
  accountOf(id: string): Account | undefined {
    return this.accounts.find((account) => account.id === id);
  }
  get transaction(): Transaction | undefined {
    const wanted = ({ id }: Transaction) => id === this.id;
    const reviewed = this.#reviewed;
    return (
      this.transactions.find(wanted) ??
      this.listed.find(wanted) ??
      (reviewed && wanted(reviewed) ? reviewed : undefined)
    );
  }
  get planItem(): PlanItem | undefined {
    return this.items.find(({ id }) => id === this.id);
  }
  /** The transactions the filter leaves; none while they load. */
  get listed(): Transaction[] {
    if (this.filter === 'all') return this.transactions;
    return this.filter === 'none' ? this.uncategorised : (this.inCategory ?? []);
  }
  categoryOf(id: string | null): Category | undefined {
    return this.categories.find((category) => category.id === id);
  }
  /** The category the panel is about. */
  get openCategory(): Category | undefined {
    return this.categoryOf(this.id);
  }
  /** The plan item that covers a category in the open month. */
  itemOfCategory(id: string | null): string | null {
    return this.categoryOf(id)?.plan_item_id ?? null;
  }
  /** The plan item the transaction form counts against. */
  get draftItem(): string | null {
    const { what, category } = this.tx;
    if (category === 'transfer' || what === 'none') return null;
    return what ?? this.itemOfCategory(category);
  }
  /** The plan the panel is about. */
  get plan(): InstalmentPlan | undefined {
    return this.plans.find(({ id }) => id === this.id);
  }
  get openRule(): Rule | undefined {
    return this.rules.find(({ id }) => id === this.id);
  }
  /** The group of transactions the panel asks about: known by its newest one. */
  get openGroup(): CategoryQuestion | undefined {
    return this.groups.find(({ transactions }) => transactions[0]?.id === this.id);
  }
  get openCategoryRule(): CategoryRule | undefined {
    return this.categoryRules.find(({ id }) => id === this.id);
  }
  /** The kinds of money ticked: more than one can't take the same category. */
  get pickedKinds(): CategoryKind[] {
    const kinds = this.listed.filter(({ id }) => this.picked?.includes(id)).map(kindFor);
    return (['expense', 'income'] as const).filter((kind) => kinds.includes(kind));
  }
  /** The open plan item as the month counts it. */
  get monthItem(): MonthItem | undefined {
    return this.itemInMonth(this.id);
  }
  itemInMonth(id: string | null): MonthItem | undefined {
    return this.open?.items.find((item) => item.id === id);
  }
  /** The currency of the account chosen in the transaction form. */
  get txCurrency(): string {
    return this.accountOf(this.tx.account)?.currency ?? this.currency;
  }
  /** The form writes on a credit card. */
  get onCard(): boolean {
    return this.accountOf(this.tx.account)?.kind === 'credit_card';
  }
  /** A fixed item still to come can be left out of this month. */
  get canSkip(): boolean {
    return maySkip(this.monthItem);
  }

  async load(): Promise<void> {
    const asked = ++this.#asked;
    const api = this.api();
    const { filter } = this;
    try {
      const [
        accounts,
        transactions,
        items,
        categories,
        uncategorised,
        categoryRules,
        groups,
        inCategory,
        { plans, declined },
        outlook,
      ] = await Promise.all([
        api.accounts(),
        api.transactions(),
        api.planItems(),
        api.categories(locale(), this.today()),
        api.transactionsIn('none'),
        api.categoryRules(this.today()),
        api.categoryQuestions(),
        filter === 'all' || filter === 'none' ? null : api.transactionsIn(filter),
        api.instalments(this.today()),
        api.planOutlook(this.today()),
      ]);
      if (asked !== this.#asked) return;
      this.plans = plans;
      this.declined = declined;
      this.categories = categories;
      this.uncategorised = uncategorised;
      this.categoryRules = categoryRules;
      this.groups = groups;
      if (filter === this.filter) this.inCategory = inCategory;
      this.accounts = accounts;
      this.transactions = transactions;
      this.items = items;
      this.outlook = outlook;
      this.error = null;
      this.loaded = true;
    } catch (error) {
      if (asked === this.#asked) this.error = error;
    }
  }

  /** Shows the transactions of a category, 'none' of any, or 'all'. */
  async showOnly(filter: string): Promise<void> {
    this.filter = filter;
    this.inCategory = null;
    // What is ticked is on the list it was ticked in.
    if (this.picked) this.picked = [];
    if (filter === 'all' || filter === 'none') return;
    try {
      const found = await this.api().transactionsIn(filter);
      if (filter === this.filter) this.inCategory = found;
    } catch (error) {
      if (filter === this.filter) this.error = error;
    }
  }

  /** Reads the review queue, and what was answered before. */
  async loadReview(): Promise<void> {
    const asked = ++this.#reviewAsked;
    const api = this.api();
    try {
      const [questions, rules, rejected] = await Promise.all([
        api.review(),
        api.rules(),
        api.rejectedTransfers(),
      ]);
      if (asked !== this.#reviewAsked) return;
      this.questions = questions;
      this.rules = rules;
      this.rejected = rejected;
      this.reviewError = null;
    } catch (error) {
      if (asked === this.#reviewAsked) this.reviewError = error;
    }
  }

  /** Forgets everything: someone else may sign in. */
  clear(): void {
    this.#asked++;
    this.#reviewAsked++;
    this.questions = null;
    this.rules = [];
    this.rejected = [];
    this.reviewError = null;
    this.accounts = [];
    this.transactions = [];
    this.items = [];
    this.outlook = null;
    this.plans = [];
    this.declined = [];
    this.categories = [];
    this.uncategorised = [];
    this.categoryRules = [];
    this.groups = [];
    this.picked = null;
    this.filter = 'all';
    this.inCategory = null;
    this.loaded = false;
    this.error = null;
    this.mode = null;
    this.toast = null;
  }

  /* ----------------------------------------------------------- the panel */

  get dirty(): boolean {
    return this.mode !== null && this.#typed() !== this.#was;
  }

  #typed(): string {
    switch (this.mode) {
      case 'new-tx':
      case 'edit-tx':
        return JSON.stringify(this.tx);
      case 'new-item':
      case 'edit-item':
        return JSON.stringify(this.item);
      case 'new-account':
        return JSON.stringify(this.account);
      case 'new-card':
      case 'edit-card':
        return JSON.stringify(this.card);
      case 'new-rule':
      case 'edit-rule':
        return JSON.stringify(this.rule);
      case 'between-tx':
        return JSON.stringify(this.between);
      case 'split-tx':
        return JSON.stringify(this.split);
      case 'correct-instalment':
        return JSON.stringify(this.correction);
      case 'edit-category-rule':
        return JSON.stringify(this.categoryRule);
      case 'offer-category':
      case 'category-group':
        return JSON.stringify(this.offer);
      case 'new-category':
      case 'edit-category':
        return JSON.stringify(this.category);
      default:
        return '';
    }
  }

  /** Opens a panel, unless there is something typed to ask about first. */
  show(
    mode: Mode,
    id: string | null = null,
    kind: ItemDraft['kind'] = 'fixed',
    repeat: RepeatChoice = 'month',
  ): void {
    if (this.busy) return;
    if (this.dirty) {
      this.leaving = true;
      return;
    }
    this.toast = null;
    if (this.mode === null) {
      const active = document.activeElement;
      this.#opener = active instanceof HTMLElement && active !== document.body ? active : null;
    }
    const before = this.id;
    this.id = id;
    this.suggested = null;
    if (mode === 'new-tx') {
      this.tx = emptyTransaction(this.today(), this.handAccounts[0]?.id ?? '');
    } else if (mode === 'edit-tx' && this.transaction) {
      this.tx = transactionDraft(this.transaction);
    } else if (mode === 'new-item') {
      const account = kind === 'saving' ? (this.savingAccounts[0]?.id ?? '') : '';
      this.item = { ...emptyItem(), kind, account, repeat: emptyRepeat(repeat) };
    } else if (mode === 'edit-item' && this.planItem) {
      this.item = itemDraft(this.planItem, this.start, this.currency, this.aheadOf(this.id));
    } else if (mode === 'delete-item' && this.planItem) {
      // Its payments would fall outside the plan: by default it ends after them.
      const paid = (this.monthItem?.payments.length ?? 0) > 0;
      const later = itemState(this.planItem, this.start)?.now == null;
      this.item = { ...this.item, when: paid || later ? 'next' : 'now' };
    } else if (mode === 'new-rule') {
      // What the bank fills in is what a rule reads.
      const from = this.accounts.find((account) => !account.by_hand) ?? this.accounts[0];
      const to = this.accounts.find((account) => account !== from);
      this.rule = { ...emptyRule(), account: from?.id ?? '', to: to?.id ?? NEVER };
    } else if (mode === 'edit-rule' && this.openRule) {
      this.rule = ruleDraft(this.openRule);
    } else if (mode === 'category-group' && this.openGroup) {
      const { transactions, suggestion, rules } = this.openGroup;
      this.offer = {
        ...emptyOffer(transactions.map((one) => one.id)),
        category: suggestion?.category ?? '',
        options: rules,
      };
    } else if (mode === 'edit-category-rule' && this.openCategoryRule) {
      this.categoryRule = categoryRuleDraft(this.openCategoryRule, this.currency);
    } else if (mode === 'new-account') {
      this.account = emptyAccount(this.currency);
    } else if (mode === 'new-card') {
      this.card = emptyCard(emptyAccount(this.currency).currency);
    } else if (mode === 'edit-card' && id) {
      const account = this.accountOf(id);
      if (account) this.card = cardDraft(account);
    } else if (mode === 'new-category') {
      this.category = emptyCategory();
    } else if (mode === 'edit-category' && this.openCategory) {
      this.category = categoryDraft(this.openCategory);
    } else if (mode === 'merge-category') {
      this.merge = { into: '', children: 'top_level' };
    }
    this.#enter(mode, /^(new|edit)-/.test(mode) && before !== id ? 'field' : 'panel');
    if (mode === 'edit-tx' || mode === 'pick-category' || mode === 'pick-for-several')
      this.focus = { on: 'field' };
  }

  /** A new transaction starts in this account, with what is known of it. */
  startIn(account: string, known: Partial<TransactionDraft> = {}): void {
    this.tx = { ...this.tx, ...known, account };
    this.#was = this.#typed();
  }

  /** A new plan item, filled in from payments that repeat. */
  startSuggested({ payments, name, amount_minor, repeat, due_day }: Suggested): void {
    const [newest] = payments;
    if (!newest) return;
    this.show('new-item');
    if (this.mode !== 'new-item' || this.leaving) return;
    this.suggested = newest.id;
    this.item = {
      ...emptyItem(),
      name: name.slice(0, NAME_MAX),
      amount: typedMoney(amount_minor, this.currency),
      repeat: suggestedRepeat(repeat),
      due: due_day === null ? '' : String(due_day),
    };
    this.#was = this.#typed();
  }

  /** A new category of this kind, inside another one or at the top level. */
  addCategory(kind: CategoryDraft['kind'], parent = ''): void {
    this.show('new-category');
    if (this.mode !== 'new-category') return;
    this.category = emptyCategory(kind, parent);
    this.#was = this.#typed();
  }

  /** Splits a purchase the bank booked whole; `of` is what the form shows of it. */
  startSplit(of: Pick<SplitDraft, 'id' | 'account' | 'name' | 'on' | 'minor' | 'currency'>): void {
    this.show('split-tx', of.id);
    if (this.mode !== 'split-tx' || this.leaving) return;
    this.split = { ...emptySplit(), ...of };
    this.#was = this.#typed();
    this.focus = { on: 'field' };
  }

  /** Corrects one instalment of the open plan. */
  startCorrection(number: number): void {
    const { plan } = this;
    const one = plan?.instalments.find((other) => other.number === number);
    if (!plan || !one) return;
    this.show('correct-instalment', plan.id);
    this.correction = correctionDraft(one, this.#currencyOf(plan));
    this.#was = this.#typed();
  }

  #currencyOf(plan: InstalmentPlan): string {
    return this.accountOf(plan.account_id)?.currency ?? this.currency;
  }

  /** What was left of the open plan is on one statement: the open one at first. */
  startEnd(why: InstalmentsEnd['why']): void {
    const { plan } = this;
    if (!plan) return;
    const next = plan.instalments.find(({ state }) => state === 'open') ?? toCome(plan)[0];
    this.show('end-plan', plan.id);
    this.end = { month: next?.month ?? '', why };
  }

  #enter(mode: Mode, focus: Focus): void {
    this.mode = mode;
    this.errors = {};
    this.failed = '';
    this.leaving = false;
    this.#was = this.#typed();
    this.focus = { on: mode.startsWith('new-') ? 'field' : focus };
  }

  /** Closes the panel; asks first when something typed would be lost. */
  leave(): void {
    if (this.busy) return;
    if (this.dirty && !this.leaving) this.leaving = true;
    else this.shut();
  }

  /** Whether the person may go to another screen now; asks if not. */
  mayLeave(): boolean {
    if (!this.dirty) return true;
    this.leaving = true;
    return false;
  }

  shut(): void {
    const id = this.id;
    this.mode = null;
    this.id = null;
    this.errors = {};
    this.failed = '';
    this.leaving = false;
    const opener = this.#opener;
    this.#opener = null;
    void tick().then(() => {
      // The row may be gone, or be drawn anew after an edit.
      const row = id && document.querySelector<HTMLElement>(`[data-row="${id}"]`);
      const back = opener?.isConnected ? opener : row || null;
      back?.focus();
    });
  }

  /** For another screen: nothing open, and no message from the last one. */
  close(): void {
    this.#opener = null;
    this.id = null;
    this.mode = null;
    this.leaving = false;
    this.toast = null;
    this.picked = null;
  }

  /* -------------------------------------------------- several at once */

  /** Starts ticking transactions, or stops. */
  select(on: boolean): void {
    if (!this.mayLeave()) return;
    if (this.mode !== null) this.shut();
    this.toast = null;
    this.picked = on ? [] : null;
  }

  tick(id: string): void {
    if (!this.picked) return;
    this.picked = this.picked.includes(id)
      ? this.picked.filter((one) => one !== id)
      : [...this.picked, id];
  }

  /* ------------------------------------------------ what it would change */

  /** The change the open form describes, to preview; null while there is none. */
  get change(): Change | null {
    switch (this.mode) {
      case 'new-tx':
      case 'edit-tx': {
        const { date } = this.tx;
        if (!parseMoney(this.tx.amount, this.txCurrency) || !date) return null;
        if (date < this.start || date > this.today() || !this.tx.account) return null;
        if (this.txCurrency !== this.currency) return null;
        const old = this.mode === 'edit-tx' ? (this.transaction ?? null) : null;
        // The name changes no figure, and may not be there yet.
        const draft = { ...this.tx, name: '—' };
        const transaction = this.#body(draft, old);
        return old
          ? { change: 'edit_transaction', id: old.id, transaction }
          : { change: 'add_transaction', transaction };
      }
      case 'delete-tx': {
        const tx = this.transaction;
        if (!tx || tx.booked_on < this.start || tx.currency !== this.currency) return null;
        return { change: 'delete_transaction', id: tx.id };
      }
      case 'ignore-tx': {
        const tx = this.transaction;
        if (!tx || tx.booked_on < this.start || tx.currency !== this.currency) return null;
        return { change: 'set_flow', id: tx.id, flow: this.#flipped(tx) };
      }
      case 'between-tx': {
        // A rule still being typed is left out.
        const typing = this.betweenRule?.description;
        const answer = this.#betweenAnswer(typing == null || wordsSayEnough(typing));
        return answer && { change: 'answer_review', answer };
      }
      case 'undo-transfer':
        return this.transaction ? { change: 'undo_transfer', id: this.transaction.id } : null;
      case 'new-item':
      case 'edit-item': {
        const { when, since } = this.item;
        if (!parseMoney(this.item.amount, this.currency)) return null;
        if (Object.keys(checkRepeat(this.item.repeat, this.today())).length > 0) return null;
        // From next month on, only the months before the plan can change now.
        if (when === 'next' && !since) return null;
        const from = when === 'next' ? this.nextStart : this.start;
        const body = { ...itemBody(this.item, from, this.currency), name: '—' };
        if (this.mode === 'new-item')
          return this.suggested
            ? { change: 'answer_review', answer: suggestedAs(this.suggested, body) }
            : { change: 'add_plan_item', item: body };
        const old = this.planItem;
        if (!old) return null;
        const versions = withVersion(old.versions, versionFrom(body));
        return {
          change: 'set_plan_item_versions',
          id: old.id,
          versions,
          ...(since && { history_from: since }),
        };
      }
      case 'delete-item': {
        const old = this.planItem;
        if (!old || this.item.when === 'next') return null;
        return { change: 'set_plan_item_versions', id: old.id, versions: this.#ended(old) };
      }
      case 'skip-item': {
        const now = this.monthItem;
        if (!now) return null;
        const change = now.status === 'skipped' ? 'unskip_plan_item' : 'skip_plan_item';
        return { change, id: now.id, day: this.start };
      }
      case 'split-tx': {
        const split = splitBody(this.split);
        const fits = split && Object.keys(checkSplit(this.split)).length === 0;
        if (!fits || this.split.currency !== this.currency) return null;
        return { change: 'split_purchase', split };
      }
      case 'end-plan': {
        const { id, end } = this;
        return id && end.month ? { change: 'end_instalments', id, end: { ...end } } : null;
      }
      default:
        return null;
    }
  }

  /** The versions of an item that ends with the month chosen in the form. */
  #ended(item: PlanItem): PlanItemVersion[] {
    const last = versionOf(item, this.start);
    return withVersion(item.versions, {
      applies_from: this.item.when === 'now' ? this.start : this.nextStart,
      name: last?.name ?? '',
      amount_minor: last?.amount_minor ?? 0,
      due_day: last?.due_day ?? null,
      active: false,
      categories: [],
      account_id: last?.account_id ?? null,
    });
  }

  #body(draft: TransactionDraft, old: Transaction | null): NewTransaction {
    return transactionBody(draft, this.txCurrency, this.items, old, this.categories, this.onCard);
  }

  /* ------------------------------------------------------------- saving */

  /**
   * Runs one request at a time and loads the month again after it. What was
   * typed stays when it fails.
   */
  async #run<T>(request: (api: Api) => Promise<T>): Promise<{ done: T } | null> {
    if (this.busy) return null;
    this.busy = true;
    this.failed = '';
    try {
      const done = await request(this.api());
      await this.#refresh();
      return { done };
    } catch (error) {
      const lost = error instanceof ApiError && (error.status === undefined || error.status >= 500);
      this.failed = lost ? t('entry.no_answer') : errorText(error);
      // What is wrong with the name goes under it, not above the form.
      const named = this.mode === 'new-category' || this.mode === 'edit-category';
      if (named && error instanceof ApiError && error.code === 'category_name_taken') {
        this.#valid({ name: this.failed });
        this.failed = '';
      }
      // Signed out: asking for the month again leads to the sign-in.
      if (error instanceof ApiError && error.status === 401) await this.#refresh();
      // Changed on another device: there are other questions or rules by now.
      const stale = error instanceof ApiError && STALE.includes(error.code ?? '');
      if (stale) await this.#refresh();
      return null;
    } finally {
      this.busy = false;
    }
  }

  async #refresh(): Promise<void> {
    await Promise.all([
      this.load(),
      this.loadReview(),
      this.month.load(this.api(), this.today(), null),
    ]);
  }

  #say(text: string, undo: ((api: Api) => Promise<unknown>) | null, free = true): void {
    const now = this.open;
    const figure = now ? amount(now.cascade.free_now_minor, this.currency) : '';
    this.toast = {
      text: free && figure ? `${text} ${t('entry.free_now', { amount: figure })}` : text,
      undo: undo && (() => this.#undo(undo)),
    };
  }

  async #undo(undo: (api: Api) => Promise<unknown>): Promise<void> {
    if (this.busy) return;
    if (this.dirty) {
      this.leaving = true;
      return;
    }
    if (this.mode !== null) this.shut();
    const said = this.toast;
    this.toast = null;
    if (await this.#run(undo)) return;
    this.toast = said && { text: `${t('entry.not_undone')} ${this.failed}`, undo: said.undo };
    this.failed = '';
  }

  #valid(errors: Errors): boolean {
    this.leaving = false;
    this.errors = errors;
    if (Object.keys(errors).length === 0) return true;
    this.focus = { on: 'error' };
    return false;
  }

  /**
   * `then`: "another" opens an empty form again, on the same day and account;
   * "split" goes on to its instalments.
   */
  async saveTransaction(then: 'another' | 'split' | null = null): Promise<void> {
    const currency = this.txCurrency;
    if (!this.#valid(checkTransaction(this.tx, currency, this.today()))) return;
    const { date, account } = this.tx;
    const old = this.mode === 'edit-tx' ? this.transaction : undefined;
    const body = this.#body(this.tx, old ?? null);
    const saved = await this.#run((api) =>
      old ? api.editTransaction(old.id, body) : api.addTransaction(body),
    );
    if (!saved) return;
    const { id } = saved.done;
    if (old) {
      this.#say(t('entry.saved'), (api) =>
        api.editTransaction(id, bodyOf(old, body.category !== undefined)),
      );
      this.id = id;
      this.#enter('tx', 'panel');
      return;
    }
    this.#say(t('entry.added'), (api) => api.deleteTransaction(id));
    if (then === 'another') {
      this.tx = { ...emptyTransaction(date, account) };
      this.#enter('new-tx', 'field');
    } else if (then === 'split') {
      const { toast } = this;
      this.#enter('tx', 'panel');
      const { amount_minor, description, booked_on } = body;
      const of = { account, name: description, on: booked_on, currency };
      this.startSplit({ id, minor: 0 - amount_minor, ...of });
      // It was added, and that can be undone, whatever comes of the split.
      this.toast = toast;
    } else {
      this.shut();
    }
  }

  async deleteTransaction(): Promise<void> {
    const old = this.transaction;
    if (!old || !(await this.#run((api) => api.deleteTransaction(old.id)))) return;
    this.#say(t('entry.deleted'), (api) => api.restoreTransaction(old.id));
    this.shut();
  }

  async restoreTransaction(): Promise<void> {
    const old = this.transaction;
    const saved = old && (await this.#run((api) => api.restoreTransaction(old.id)));
    if (!saved) return;
    const { id } = saved.done;
    this.#say(t('entry.restored'), (api) => api.deleteTransaction(id));
    this.id = id;
    this.#enter('tx', 'panel');
  }

  /** What ignoring a transaction, or counting it again, makes it. */
  #flipped(tx: Transaction): Flow {
    if (tx.flow !== 'ignored') return 'ignored';
    return tx.amount_minor > 0 ? 'income' : 'expense';
  }

  /** Leaves one from the bank out of the month, or counts it again. */
  async toggleIgnored(): Promise<void> {
    const old = this.transaction;
    if (!old) return;
    const { id } = old;
    const ignore = old.flow !== 'ignored';
    const flow = this.#flipped(old);
    if (!(await this.#run((api) => api.setFlow(id, flow)))) return;
    const back = old.flow;
    this.#say(t(ignore ? 'entry.ignored' : 'entry.counts_again'), (api) => api.setFlow(id, back));
    this.#enter('tx', 'panel');
  }

  /** Money in on a card that pays its statement: it counts nowhere. */
  async markPayment(id: string | null = this.id): Promise<boolean> {
    const old = this.transactions.find((tx) => tx.id === id) ?? this.transaction;
    if (!old || old.flow === 'saving') return false;
    const { id: paid, flow: back } = old;
    if (!(await this.#run((api) => api.setFlow(paid, 'transfer')))) return false;
    this.#say(t('cards.payment_set'), (api) => api.setFlow(paid, back));
    if (this.mode === 'tx') this.#enter('tx', 'panel');
    return true;
  }

  /**
   * "This is my salary": the payer of this credit is the main income, and
   * months start on its arrivals. Undo gives back the salary there was, or
   * calendar months when there was none.
   */
  async confirmSalary(): Promise<void> {
    const old = this.transaction;
    if (!old) return;
    const { id } = old;
    const was = this.transactions.find((one) => one.main_income && one.id !== id);
    const none = !this.open?.main_income;
    if (!(await this.#run((api) => api.confirmMainIncome(id)))) return;
    let undo: ((api: Api) => Promise<unknown>) | null = null;
    if (none) undo = (api) => api.forgetMainIncome();
    else if (was) undo = (api) => api.confirmMainIncome(was.id);
    // What the next one has to look like, now that the month knows it.
    const income = this.open?.main_income;
    const said = income
      ? `${t('entry.salary_set')} ${recognises(income, this.currency)}`
      : t('entry.salary_set');
    this.#say(said, undo, false);
    this.focus = { on: 'panel' };
  }

  /**
   * Gives the open transaction a category in one tap, or takes away the one
   * the person chose. No rule is offered: see `offerCategory`.
   */
  async setCategory(category: string | null): Promise<void> {
    const old = this.transaction;
    if (!old) return;
    const { id } = old;
    const saved = await this.#run((api) => api.setCategory(id, category));
    if (!saved) return;
    const name = this.categoryOf(category)?.name;
    this.#say(
      name ? t('category.said_kept', { name }) : t('category.said_none'),
      (api) => api.undoCategorised(saved.done),
      false,
    );
    this.#enter('tx', 'panel');
  }

  /**
   * A category picked for the open transaction: saved with the rule for the
   * next ones like it, which can be left out. With nothing to know them by, it
   * is saved at once.
   */
  async offerCategory(category: string): Promise<void> {
    const { id } = this;
    if (!id || this.busy) return;
    this.busy = true;
    this.failed = '';
    let options;
    try {
      options = await this.api().ruleOffers(id);
    } catch (error) {
      this.failed = errorText(error);
      return;
    } finally {
      this.busy = false;
    }
    // The panel was closed, or is about something else by now.
    if (this.id !== id || this.mode !== 'pick-category') return;
    this.offer = { ...emptyOffer([id]), category, options };
    if (options.length === 0) await this.saveOffer();
    else this.#enter('offer-category', 'panel');
  }

  /** "Pick another": nothing of the offer was saved. */
  pickAgain(): void {
    if (!this.busy) this.#enter('pick-category', 'field');
  }

  /** What the offer would do, to preview; null while there is no rule in it. */
  get offerChange(): CategoryRuleChange | null {
    const { ids, category } = this.offer;
    const rule = offeredRule(this.offer);
    if (!category || !rule || !saysEnough(rule)) return null;
    return { change: 'categorise', transaction_ids: ids, category, rule };
  }

  /** Saves the category of the open transaction or group, and the rule if it is kept. */
  async saveOffer(): Promise<void> {
    const { ids, category } = this.offer;
    const [first] = ids;
    if (!first || !category) return;
    const rule = offeredRule(this.offer);
    const enough = rule === null || saysEnough(rule);
    if (!this.#valid(enough ? {} : { text: t('offer.too_short') })) return;
    const group = this.mode === 'category-group';
    const saved = await this.#run((api) =>
      group ? api.categorise(ids, category, rule) : api.setCategory(first, category, rule),
    );
    if (!saved) return;
    const name = this.categoryOf(category)?.name ?? '';
    const said = group ? tn('groups.said', ids.length, { name }) : t('category.said', { name });
    this.#sayCategorised(said, saved.done);
    if (group) this.shut();
    else this.#enter('tx', 'panel');
  }

  /** One category for all that is ticked, or none. */
  async categorisePicked(category: string | null): Promise<void> {
    const ids = this.picked ?? [];
    if (ids.length === 0) return;
    const saved = await this.#run((api) => api.categorise(ids, category));
    if (!saved) return;
    const name = this.categoryOf(category)?.name;
    this.#sayCategorised(
      name ? tn('category.bulk_said', ids.length, { name }) : tn('category.bulk_none', ids.length),
      saved.done,
    );
    this.picked = null;
    this.shut();
  }

  #sayCategorised(said: string, done: Categorised): void {
    const { rule, others } = done;
    const kept = others > 0 ? tn('category.said_rule', others) : t('category.said_rule_kept');
    this.#say(rule ? `${said} ${kept}` : said, (api) => api.undoCategorised(done), false);
  }

  /** What the open rule form would do, to preview; null while there is nothing to try. */
  get categoryRuleChange(): CategoryRuleChange | null {
    const old = this.openCategoryRule;
    if (!old || this.mode !== 'edit-category-rule') return null;
    if (Object.keys(checkCategoryRule(this.categoryRule)).length > 0) return null;
    const rule = categoryRuleBody(this.categoryRule);
    const before = categoryRuleBody(categoryRuleDraft(old, this.currency));
    if (JSON.stringify(rule) === JSON.stringify(before)) return null;
    return { change: 'change', id: old.id, rule, keep_rest: this.categoryRule.keepRest };
  }

  async saveCategoryRule(): Promise<void> {
    const old = this.openCategoryRule;
    if (!old || !this.#valid(checkCategoryRule(this.categoryRule))) return;
    const change = this.categoryRuleChange;
    if (change?.change !== 'change') {
      this.shut();
      return;
    }
    const { id, when, category } = old;
    const saved = await this.#run((api) =>
      api.changeCategoryRule(id, change.rule, change.keep_rest),
    );
    if (!saved) return;
    const rest = saved.done.rest_id;
    this.#say(t('crules.saved'), async (api) => {
      // The one kept below says what this one said: it goes first.
      if (rest) await api.deleteCategoryRule(rest);
      await api.changeCategoryRule(id, { when, category });
    });
    this.shut();
  }

  async deleteCategoryRule(): Promise<void> {
    const old = this.openCategoryRule;
    if (!old) return;
    const { id, when, category } = old;
    const at = this.categoryRules.indexOf(old);
    if (!(await this.#run((api) => api.deleteCategoryRule(id)))) return;
    this.#say(t('crules.deleted'), (api) => api.addCategoryRule({ when, category }, at));
    this.shut();
  }

  /** Moves a rule one place up (-1) or down (1). */
  async moveCategoryRule(id: string, by: -1 | 1): Promise<void> {
    if (!this.mayLeave()) return;
    const before = this.categoryRules.map((rule) => rule.id);
    const at = before.indexOf(id);
    const other = before[at + by];
    if (at < 0 || other === undefined) return;
    const after = [...before];
    after[at] = other;
    after[at + by] = id;
    if (!(await this.#run((api) => api.orderCategoryRules(after)))) return;
    this.#say(t('crules.ordered'), (api) => api.orderCategoryRules(before));
  }

  /**
   * Money back on a plan item, or on something outside the plan (`item`
   * null): it lowers that line instead of adding to the income.
   */
  async markRefund(item: string | null): Promise<void> {
    await this.#reflow(item, 'expense', t('entry.refund_set'));
  }

  /** It is income after all, on no plan item. */
  async markIncome(): Promise<void> {
    await this.#reflow(null, 'income', t('entry.income_set'));
  }

  async #reflow(item: string | null, flow: 'income' | 'expense', said: string): Promise<void> {
    const old = this.transaction;
    if (!old || old.flow === 'saving') return;
    const { id, flow: back, plan_item_id: was } = old;
    const set = (api: Api, link: string | null, outside: boolean, to: typeof back) =>
      api.linkPlanItem(id, link, outside).then(() => api.setFlow(id, to));
    // "Outside the plan" has to say so when its category would put it in.
    const covered = this.itemOfCategory(old.category ?? old.idle_category) !== null;
    const outside = flow === 'expense' && item === null && covered;
    if (!(await this.#run((api) => set(api, item, outside, flow)))) return;
    this.#say(said, (api) => set(api, was, old.outside_plan, back));
    this.id = id;
    this.#enter('tx', 'panel');
  }

  /** Answers a question of the review queue. Says whether it was kept. */
  async answer(body: ReviewAnswer): Promise<boolean> {
    const saved = await this.#run((api) => api.answerReview(body));
    if (!saved) return false;
    this.#say(t(`review.said_${body.answer}`), (api) => api.undoAnswer(saved.done));
    return true;
  }

  /* -------------------------------------------------------- instalments */

  async saveSplit(): Promise<void> {
    if (!this.#valid(checkSplit(this.split))) return;
    const body = splitBody(this.split);
    if (!body) return;
    const saved = await this.#run((api) => api.splitPurchase(this.today(), body));
    if (!saved) return;
    const { id } = saved.done;
    this.#say(t('cards.split_done', { count: body.count }), (api) => api.undoInstalments(id));
    this.id = id;
    this.#enter('plan', 'panel');
  }

  /** Undoes the open plan: its purchase counts as the bank booked it. */
  async undoPlan(): Promise<void> {
    const old = this.plan;
    if (!old || !(await this.#run((api) => api.undoInstalments(old.id)))) return;
    this.#say(
      t(isSplit(old) ? 'cards.unsplit_done' : 'cards.not_instalments_done'),
      async (api) => {
        const { transaction_id, ended } = old;
        const today = this.today();
        const id = isSplit(old)
          ? (await api.splitPurchase(today, splitOf(old))).id
          : (await api.answerReview({ answer: 'instalments', transaction_id })).instalment_plan_id;
        if (!id) return;
        for (const one of old.instalments.filter(isCorrected))
          await api.correctInstalment(today, id, one.number, correctionOf(one));
        if (ended) await api.endInstalments(today, id, ended);
      },
    );
    this.shut();
  }

  async saveCorrection(): Promise<void> {
    const { plan } = this;
    const { number } = this.correction;
    const old = plan?.instalments.find((other) => other.number === number);
    if (!plan || !old) return;
    const currency = this.#currencyOf(plan);
    if (!this.#valid(checkCorrection(this.correction, currency))) return;
    const body = correctionBody(this.correction, old, currency);
    const save = (api: Api, said: InstalmentCorrection) =>
      api.correctInstalment(this.today(), plan.id, number, said);
    if (!(await this.#run((api) => save(api, body)))) return;
    this.#say(t('cards.correct_done'), (api) => save(api, correctionOf(old)));
    this.#enter('plan', 'panel');
  }

  async endPlan(): Promise<void> {
    const old = this.plan;
    if (!old || !this.end.month) return;
    const { id } = old;
    const end = { ...this.end };
    if (!(await this.#run((api) => api.endInstalments(this.today(), id, end)))) return;
    this.#say(t('cards.end_done'), (api) => api.resumeInstalments(id));
    this.#enter('plan', 'panel');
  }

  async resumePlan(): Promise<void> {
    const old = this.plan;
    if (!old?.ended) return;
    const { id, ended } = old;
    if (!(await this.#run((api) => api.resumeInstalments(id)))) return;
    this.#say(t('cards.end_undone'), (api) => api.endInstalments(this.today(), id, ended));
    this.#enter('plan', 'panel');
  }

  /** A line said not to be an instalment is one after all. */
  async acceptInstalment(transaction_id: string): Promise<void> {
    const saved = await this.#run((api) =>
      api.answerReview({ answer: 'instalments', transaction_id }),
    );
    if (!saved) return;
    const plan = saved.done.instalment_plan_id;
    // Taking the plan away says again that they are not.
    this.#say(t('review.said_instalments'), plan ? (api) => api.undoInstalments(plan) : null);
    this.#enter('tx', 'panel');
  }

  /** The rule offered with "between my accounts", as the form has it. */
  get betweenRule(): NewRule | null {
    const { account, rule, words } = this.between;
    if (!rule || !account) return null;
    const description = rule.description === null ? null : words.trim();
    return { ...rule, description, to_account_id: account };
  }

  #betweenAnswer(ruled: boolean): ReviewAnswer | null {
    const { id } = this;
    const { account, keep, not } = this.between;
    if (!id || !account) return null;
    const rule = keep && ruled ? this.betweenRule : null;
    return { answer: 'transfer', transaction_id: id, account_id: account, rule, not_pairs: not };
  }

  /** "Between my accounts": asks which one is on the other side. */
  async startBetween(): Promise<void> {
    const { transaction: tx } = this;
    if (!tx || this.busy) return;
    const still = () => this.id === tx.id && this.mode === 'tx';
    const rule = await this.#ask((api) => api.transferRule(tx.id));
    // The panel was closed, or is about something else by now.
    if (rule === undefined || !still()) return;
    this.#openBetween(tx, rule, [], false);
  }

  /**
   * "Another of my accounts…" of a review question: the same, of the transaction
   * whose other side the question didn't offer, or "Went to Savings" of one of
   * its choices, with that account chosen. It says no to what it offered.
   */
  async startBetweenOf(
    id: string,
    booked_on: string,
    not: TransferPair[],
    account?: string,
  ): Promise<void> {
    if (this.busy) return;
    if (this.dirty) {
      this.leaving = true;
      return;
    }
    const opener = document.activeElement;
    const found = await this.#ask(async (api) => {
      const known = this.transactions.find((tx) => tx.id === id);
      const tx = known ?? (await api.transactionsOn(booked_on)).find((one) => one.id === id);
      return tx ? { tx, rule: await api.transferRule(id) } : null;
    });
    if (found === null) this.failed = t('error.question_gone');
    if (!found || this.dirty) return;
    if (this.mode === null)
      this.#opener = opener instanceof HTMLElement && opener !== document.body ? opener : null;
    this.#reviewed = found.tx;
    this.id = id;
    this.#openBetween(found.tx, found.rule, not, true, account);
  }

  /** What a request answers; undefined when it failed, which it says. */
  async #ask<T>(request: (api: Api) => Promise<T>): Promise<T | undefined> {
    this.busy = true;
    this.failed = '';
    try {
      return await request(this.api());
    } catch (error) {
      this.failed = errorText(error);
      return undefined;
    } finally {
      this.busy = false;
    }
  }

  #openBetween(
    tx: Transaction,
    rule: NewRule | null,
    not: TransferPair[],
    review: boolean,
    chosen?: string,
  ) {
    const others = this.accounts.filter(({ id }) => id !== tx.account_id);
    const only = others.length === 1 ? (others[0]?.id ?? '') : '';
    const account = chosen || only || (namedAccount(tx, this.accounts) ?? '');
    this.between = { account, rule, keep: true, words: rule?.description ?? '', not, review };
    this.toast = null;
    this.#enter('between-tx', 'panel');
  }

  async saveBetween(): Promise<void> {
    const old = this.transaction;
    const { account, keep } = this.between;
    const words = keep ? this.betweenRule?.description : null;
    const errors: Errors = {};
    if (!account) errors.account = t('between.missing');
    if (words != null && !wordsSayEnough(words)) errors.text = t('rules.text_missing');
    if (!old || !this.#valid(errors)) return;
    const answer = this.#betweenAnswer(true);
    const saved = answer && (await this.#run((api) => api.answerReview(answer)));
    if (!saved) return;
    const { id, flow, plan_item_id: item, outside_plan: outside } = old;
    const { review } = this.between;
    // A refund is what the person said it was.
    const card = this.accountOf(old.account_id)?.kind === 'credit_card';
    const refund = flow === 'expense' && old.amount_minor > 0 && !card;
    const rule = this.rules.find((one) => one.id === saved.done.rule_id);
    const said = t('review.said_transfer');
    this.#say(rule ? `${said} ${tn('rules.also', rule.transfers)}` : said, async (api) => {
      await api.undoAnswer(saved.done);
      if (item || outside) await api.linkPlanItem(id, item, outside);
      if (refund) await api.setFlow(id, 'expense');
    });
    if (review) this.shut();
    else this.#enter('tx', 'panel');
  }

  /** "Not a transfer", of the transaction that is open. */
  async undoTransfer(): Promise<void> {
    const old = this.transaction;
    if (!old?.transfer) return;
    const { id, amount_minor, transfer } = old;
    const other = transfer.transaction_id;
    const saved = await this.#run((api) => api.undoTransfer(id));
    if (!saved) return;
    const rejection = saved.done.rejection_id;
    let undo: ((api: Api) => Promise<unknown>) | null = null;
    if (rejection) {
      undo = (api) => api.forgetRejected(rejection);
    } else if (other) {
      const [debit, credit] = amount_minor < 0 ? [id, other] : [other, id];
      const pairs = [{ debit_transaction_id: debit, credit_transaction_id: credit }];
      undo = (api) => api.answerReview({ answer: 'pair', pairs, rule: null });
    } else if (!transfer.auto) {
      const { account_id } = transfer;
      undo = (api) =>
        api.answerReview({
          answer: 'transfer',
          transaction_id: id,
          account_id,
          rule: null,
          not_pairs: [],
        });
    }
    this.#say(t('review.undone'), undo);
    this.#enter('tx', 'panel');
  }

  /** Takes back a "no" said before. */
  async forgetRejected(id: string): Promise<void> {
    if (await this.#run((api) => api.forgetRejected(id))) this.#say(t('review.forgotten'), null);
  }

  async saveRule(): Promise<void> {
    const old = this.mode === 'edit-rule' ? this.openRule : undefined;
    if (!old && this.mode !== 'new-rule') return;
    const { by, text } = this.rule;
    const enough = by === 'iban' ? text.trim() !== '' : wordsSayEnough(text);
    if (!this.#valid(enough ? {} : { text: t('rules.text_missing') })) return;
    const body = ruleBody(this.rule);
    const saved = await this.#run((api) =>
      old ? api.changeRule(old.id, body) : api.addRule(body),
    );
    if (!saved) return;
    const { id, transfers } = saved.done;
    const said = t('rules.saved');
    this.#say(body.to_account_id ? `${said} ${tn('rules.matched', transfers)}` : said, (api) =>
      old ? api.changeRule(id, ruleBody(ruleDraft(old))) : api.deleteRule(id),
    );
    this.shut();
  }

  async deleteRule(): Promise<void> {
    const old = this.openRule;
    if (!old || !(await this.#run((api) => api.deleteRule(old.id)))) return;
    this.#say(t('rules.deleted'), (api) => api.addRule(ruleBody(ruleDraft(old))));
    this.shut();
  }

  /** Whether the plan item form can be saved; it says what is wrong with it. */
  itemValid(): boolean {
    const except = this.mode === 'edit-item' ? this.id : null;
    const taken = this.planned
      .filter(({ id }) => id !== except && !this.isFinished(id))
      .map((item) => versionOf(item, this.start)?.name ?? '');
    return this.#valid(checkItem(this.item, this.currency, taken, this.today()));
  }

  async saveItem(): Promise<void> {
    const old = this.mode === 'edit-item' ? this.planItem : undefined;
    if (!this.itemValid()) return;
    const today = this.today();
    const { since } = this.item;
    const later = this.item.when === 'next';
    const body = itemBody(this.item, later ? this.nextStart : this.start, this.currency);
    const said = (text: string) =>
      [text, later && t('plan.applies', { month: this.nextName }), since && t('plan.history_done')]
        .filter(Boolean)
        .join(' ');
    if (old) {
      const versions = withVersion(old.versions, versionFrom(body));
      const save = (api: Api) => api.setPlanItemVersions(today, old.id, versions, since);
      if (!(await this.#run(save))) return;
      this.#say(
        said(t('plan.saved')),
        (api) => api.setPlanItemVersions(today, old.id, old.versions),
        !later,
      );
    } else if (this.suggested) {
      const answer = suggestedAs(this.suggested, body);
      const saved = await this.#run((api) => api.answerReview(answer));
      if (!saved) return;
      this.#say(said(t('plan.added')), (api) => api.undoAnswer(saved.done), !later);
    } else {
      const saved = await this.#run((api) => api.addPlanItem(today, body));
      if (!saved) return;
      const { id } = saved.done;
      this.#say(said(t('plan.added')), (api) => api.deletePlanItem(id), !later);
    }
    this.shut();
  }

  async deleteItem(): Promise<void> {
    const old = this.planItem;
    if (!old) return;
    const ends = this.item.when === 'next' && itemState(old, this.start)?.now != null;
    const versions = this.#ended(old);
    const today = this.today();
    if (!(await this.#run((api) => api.setPlanItemVersions(today, old.id, versions)))) return;
    this.#say(ends ? t('plan.it_ends', { month: this.monthName }) : t('plan.deleted'), (api) =>
      api.setPlanItemVersions(today, old.id, old.versions),
    );
    this.shut();
  }

  /** Leaves a fixed item out of this month, or expects it again. */
  async toggleSkip(): Promise<void> {
    const now = this.monthItem;
    if (!now) return;
    const { id } = now;
    const { start } = this;
    const today = this.today();
    const skip = (api: Api) => api.skipPlanItem(today, id, start);
    const expect = (api: Api) => api.unskipPlanItem(today, id, start);
    const skipped = now.status === 'skipped';
    const { done } = skipWords(now, now.name, this.monthName);
    if (!(await this.#run(skipped ? expect : skip))) return;
    this.#say(skipped ? t('plan.expected_again') : done, skipped ? skip : expect);
    this.shut();
  }

  /** What stops the plan item form from covering a category; null if nothing does. */
  coverRefused(id: string): string | null {
    const except = this.mode === 'edit-item' ? this.id : null;
    const other = coveredElsewhere(id, except, this.items, this.categories, this.start);
    if (!other) return null;
    return t('plan.covered', {
      category: this.categoryOf(id)?.name ?? '',
      item: versionOf(other, this.start)?.name ?? '',
    });
  }

  async saveCategory(): Promise<void> {
    const old = this.mode === 'edit-category' ? this.openCategory : undefined;
    const body = categoryBody(this.category);
    if (!this.#valid(body.name ? {} : { name: t('plan.name_missing') })) return;
    const language = locale();
    // A child is drawn with its parent's mark: what it had of its own stays.
    const changes = (one: typeof body) => ({
      name: one.name,
      parent: one.parent,
      ...(one.parent === null && { mark: one.mark }),
    });
    if (old) {
      const { id } = old;
      const before = categoryBody(categoryDraft(old));
      if (!(await this.#run((api) => api.changeCategory(language, id, changes(body))))) return;
      this.#say(
        t('categories.saved'),
        (api) => api.changeCategory(language, id, changes(before)),
        false,
      );
    } else {
      const saved = await this.#run((api) => api.addCategory(language, body));
      if (!saved) return;
      const { id } = saved.done;
      this.#say(t('categories.added'), (api) => api.deleteCategory(id), false);
    }
    this.shut();
  }

  /**
   * Takes the open category out of the pickers, or brings it back: archived if
   * it is the person's own, hidden if it is Rahvo's.
   */
  async putAway(away: boolean): Promise<void> {
    const old = this.openCategory;
    if (!old) return;
    const { id, built_in } = old;
    const send = (api: Api, out: boolean) => {
      if (built_in) return out ? api.hideCategory(id) : api.unhideCategory(id);
      return out ? api.archiveCategory(id) : api.unarchiveCategory(id);
    };
    if (!(await this.#run((api) => send(api, away)))) return;
    const said = built_in
      ? away
        ? 'categories.hidden'
        : 'categories.shown'
      : away
        ? 'categories.archived'
        : 'categories.unarchived';
    // Bringing back a merged one takes the merge back: archiving isn't its undo.
    const undo = old.merged_into === null ? (api: Api) => send(api, !away) : null;
    this.#say(t(said), undo, false);
    this.shut();
  }

  async mergeCategory(): Promise<void> {
    const old = this.openCategory;
    const { into, children } = this.merge;
    const target = this.categoryOf(into);
    if (!old || !this.#valid(target ? {} : { into: t('categories.into_missing') })) return;
    const { id, name } = old;
    if (!(await this.#run((api) => api.mergeCategory(id, { into, children })))) return;
    const values = { name, into: target?.name ?? '' };
    this.#say(t('categories.merged', values), (api) => api.unarchiveCategory(id), false);
    this.shut();
  }

  async deleteCategory(): Promise<void> {
    const old = this.openCategory;
    if (!old || !(await this.#run((api) => api.deleteCategory(old.id)))) return;
    const body = categoryBody(categoryDraft(old));
    this.#say(t('categories.deleted'), (api) => api.addCategory(locale(), body), false);
    this.shut();
  }

  async saveAccount(): Promise<void> {
    if (!this.#valid(checkAccount(this.account))) return;
    const body = accountBody(this.account);
    if (!(await this.#run((api) => api.addAccount(this.today(), body)))) return;
    this.#say(t('accounts.added'), null, false);
    this.shut();
  }

  /** A new card kept by hand, or what the person says of one there is. */
  async saveCard(): Promise<void> {
    const old = this.mode === 'edit-card' ? this.accountOf(this.id ?? '') : undefined;
    if (!this.#valid(checkCard(this.card))) return;
    if (!old) {
      const body = cardBody(this.card);
      if (!(await this.#run((api) => api.addAccount(this.today(), body)))) return;
      this.#say(t('cards.added'), null, false);
    } else {
      const { id } = old;
      const before = cardSettings(cardDraft(old));
      const now = cardSettings(this.card);
      if (!(await this.#run((api) => api.changeCard(id, now)))) return;
      this.#say(t('cards.saved'), (api) => api.changeCard(id, before), false);
    }
    this.shut();
  }

  /** A statement closed on another day than it does. Says whether it was kept. */
  async moveClosing(card: string, statement: Statement, day: string): Promise<boolean> {
    const { month, closes_on: was } = statement;
    const today = this.today();
    if (!(await this.#run((api) => api.moveClosing(today, card, month, day)))) return false;
    this.#say(t('cards.moved'), (api) => api.moveClosing(today, card, month, was), false);
    return true;
  }
}

function emptyTransaction(date: string, account: string): TransactionDraft {
  return { direction: 'out', amount: '', name: '', category: 'none', what: null, date, account };
}

function emptyItem(): ItemDraft {
  return {
    kind: 'fixed',
    name: '',
    amount: '',
    repeat: emptyRepeat(),
    due: '',
    when: 'now',
    since: '',
    categories: [],
    account: '',
  };
}

/** The longest name the form of a plan item takes. */
const NAME_MAX = 80;

/** "Add to the plan", of payments that repeat. */
function suggestedAs(transaction_id: string, item: NewPlanItem): ReviewAnswer {
  return { answer: 'plan_item', transaction_id, item };
}

/** Refused because what is on screen changed meanwhile. */
const STALE = ['question_gone', 'rules_changed'];

/** The currencies an account kept by hand can be in. */
export const CURRENCIES = ['EUR', 'BRL', 'USD'] as const;

function emptyAccount(currency = 'EUR'): AccountDraft {
  const known = CURRENCIES.some((code) => code === currency);
  return { name: '', kind: 'checking', currency: known ? currency : 'EUR', balance: '' };
}

function versionFrom(body: ReturnType<typeof itemBody>): PlanItemVersion {
  const { applies_from, name, amount_minor, due_day, categories, account_id, repeat, spread } =
    body;
  return {
    applies_from,
    name,
    amount_minor,
    due_day,
    active: true,
    categories,
    account_id,
    ...(repeat && { repeat }),
    ...(spread !== undefined && { spread }),
  };
}

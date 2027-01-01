import type { Account } from './generated/Account';
import type { AccountGap } from './generated/AccountGap';
import type { AccountKind } from './generated/AccountKind';
import type { AccountMerge } from './generated/AccountMerge';
import type { AccountUpdate } from './generated/AccountUpdate';
import type { Bank } from './generated/Bank';
import type { CardEntry } from './generated/CardEntry';
import type { CardOwed } from './generated/CardOwed';
import type { CardSettings } from './generated/CardSettings';
import type { CardSignal } from './generated/CardSignal';
import type { CardSummary } from './generated/CardSummary';
import type { CardView } from './generated/CardView';
import type { ClosingDate } from './generated/ClosingDate';
import type { ClosingPreview } from './generated/ClosingPreview';
import type { Statement } from './generated/Statement';
import type { StatementDetail } from './generated/StatementDetail';
import type { StatementLine } from './generated/StatementLine';
import type { StatementStatus } from './generated/StatementStatus';
import type { Connection } from './generated/Connection';
import type { ConnectionProvider } from './generated/ConnectionProvider';
import type { ConnectionStarted } from './generated/ConnectionStarted';
import type { EdenredCardAccount } from './generated/EdenredCardAccount';
import type { EdenredCode } from './generated/EdenredCode';
import type { EdenredConnected } from './generated/EdenredConnected';
import type { EdenredPin } from './generated/EdenredPin';
import type { EdenredSetupStarted } from './generated/EdenredSetupStarted';
import type { NewEdenredSetup } from './generated/NewEdenredSetup';
import type { ConnectionStatus } from './generated/ConnectionStatus';
import type { FirstSync } from './generated/FirstSync';
import type { FirstSyncStep } from './generated/FirstSyncStep';
import type { CashChange } from './generated/CashChange';
import type { CashCheck } from './generated/CashCheck';
import type { DividendYear } from './generated/DividendYear';
import type { Fill } from './generated/Fill';
import type { Holding } from './generated/Holding';
import type { HoldingHistory } from './generated/HoldingHistory';
import type { InvestmentAccount } from './generated/InvestmentAccount';
import type { InvestmentMovement } from './generated/InvestmentMovement';
import type { InvestmentValue } from './generated/InvestmentValue';
import type { MovementKind } from './generated/MovementKind';
import type { OtherSide } from './generated/OtherSide';
import type { WorthPoint } from './generated/WorthPoint';
import type { NewConnection } from './generated/NewConnection';
import type { NewTrading212Connection } from './generated/NewTrading212Connection';
import type { SyncRun } from './generated/SyncRun';
import type { SyncTrigger } from './generated/SyncTrigger';
import type { Category } from './generated/Category';
import type { CategoryKind } from './generated/CategoryKind';
import type { CategoryMark } from './generated/CategoryMark';
import type { CategoryMerged } from './generated/CategoryMerged';
import type { CategoryTotal } from './generated/CategoryTotal';
import type { CategoryUpdate } from './generated/CategoryUpdate';
import type { Categorised } from './generated/Categorised';
import type { CategoriseRequest } from './generated/CategoriseRequest';
import type { CategoryMove } from './generated/CategoryMove';
import type { CategoryQuestion } from './generated/CategoryQuestion';
import type { CategoryRule } from './generated/CategoryRule';
import type { CategoryRuleChange } from './generated/CategoryRuleChange';
import type { CategoryRuleOrder } from './generated/CategoryRuleOrder';
import type { CategoryRulePreview } from './generated/CategoryRulePreview';
import type { CategoryRuleSaved } from './generated/CategoryRuleSaved';
import type { CategoryRuleUpdate } from './generated/CategoryRuleUpdate';
import type { CategorySuggestion } from './generated/CategorySuggestion';
import type { NewCategoryRule } from './generated/NewCategoryRule';
import type { RuleConditions } from './generated/RuleConditions';
import type { ChildrenGo } from './generated/ChildrenGo';
import type { MergeCategory } from './generated/MergeCategory';
import type { NewCategory } from './generated/NewCategory';
import type { TransactionCategoryRequest } from './generated/TransactionCategoryRequest';
import type { CategorySpending } from './generated/CategorySpending';
import type { ProjectionView } from './generated/ProjectionView';
import type { ProjectedClose } from './generated/ProjectedClose';
import type { Projection } from './generated/Projection';
import type { TrendsView } from './generated/TrendsView';
import type { PeriodRef } from './generated/PeriodRef';
import type { Spending } from './generated/Spending';
import type { SpendingView } from './generated/SpendingView';
import type { Trading212Environment } from './generated/Trading212Environment';
import type { Trading212Key } from './generated/Trading212Key';
import type { ValuesRefreshed } from './generated/ValuesRefreshed';
import type { Change } from './generated/Change';
import type { ClosedMonthPreview } from './generated/ClosedMonthPreview';
import type { Flow } from './generated/Flow';
import type { FlowRequest } from './generated/FlowRequest';
import type { MonthPreview } from './generated/MonthPreview';
import type { NewAccount } from './generated/NewAccount';
import type { NewPlanItem } from './generated/NewPlanItem';
import type { NewTransaction } from './generated/NewTransaction';
import type { PlanHistory } from './generated/PlanHistory';
import type { PlanItem } from './generated/PlanItem';
import type { PlanItemOutlook } from './generated/PlanItemOutlook';
import type { PlanItemType } from './generated/PlanItemType';
import type { PlanItemVersion } from './generated/PlanItemVersion';
import type { PlanItemVersions } from './generated/PlanItemVersions';
import type { PlanOutlook } from './generated/PlanOutlook';
import type { ComingUp } from './generated/ComingUp';
import type { Occurrence } from './generated/Occurrence';
import type { Repeat } from './generated/Repeat';
import type { Window } from './generated/Window';
import type { Transaction } from './generated/Transaction';
import type { TransactionEvent } from './generated/TransactionEvent';
import type { Carry } from './generated/Carry';
import type { Cascade } from './generated/Cascade';
import type { ClosedPeriod } from './generated/ClosedPeriod';
import type { ErrorBody } from './generated/ErrorBody';
import type { Health } from './generated/Health';
import type { MainIncomeRequest } from './generated/MainIncomeRequest';
import type { EmailChange } from './generated/EmailChange';
import type { EmailCode } from './generated/EmailCode';
import type { EmailConfirmation } from './generated/EmailConfirmation';
import type { Me } from './generated/Me';
import type { Month } from './generated/Month';
import type { MonthGap } from './generated/MonthGap';
import type { MonthItem } from './generated/MonthItem';
import type { MonthTransaction } from './generated/MonthTransaction';
import type { MoneySide } from './generated/MoneySide';
import type { MonthView } from './generated/MonthView';
import type { OpenBankingStatus } from './generated/OpenBankingStatus';
import type { PeriodStartRequest } from './generated/PeriodStartRequest';
import type { PlanItemLinkRequest } from './generated/PlanItemLinkRequest';
import type { PasswordChange } from './generated/PasswordChange';
import type { AccessToken } from './generated/AccessToken';
import type { AccessTokenCreated } from './generated/AccessTokenCreated';
import type { AccessTokenStatus } from './generated/AccessTokenStatus';
import type { AccessTokenUse } from './generated/AccessTokenUse';
import type { NewAccessToken } from './generated/NewAccessToken';
import type { ProfileUpdate } from './generated/ProfileUpdate';
import type { SetupRequest } from './generated/SetupRequest';
import type { SetupStatus } from './generated/SetupStatus';
import type { SignInProvider } from './generated/SignInProvider';
import type { SignInRequest } from './generated/SignInRequest';
import type { SignUpRequest } from './generated/SignUpRequest';
import type { Answered } from './generated/Answered';
import type { NewRule } from './generated/NewRule';
import type { PairChoice } from './generated/PairChoice';
import type { RejectedTransfer } from './generated/RejectedTransfer';
import type { ReviewAnswer } from './generated/ReviewAnswer';
import type { ReviewQuestion } from './generated/ReviewQuestion';
import type { ReviewTransaction } from './generated/ReviewTransaction';
import type { Rule } from './generated/Rule';
import type { TransferPair } from './generated/TransferPair';
import type { TransferSignal } from './generated/TransferSignal';
import type { TransferUndone } from './generated/TransferUndone';
import type { CommittedNext } from './generated/CommittedNext';
import type { DeclinedInstalment } from './generated/DeclinedInstalment';
import type { Instalment } from './generated/Instalment';
import type { InstalmentCharge } from './generated/InstalmentCharge';
import type { InstalmentCorrection } from './generated/InstalmentCorrection';
import type { InstalmentInterest } from './generated/InstalmentInterest';
import type { InstalmentPlan } from './generated/InstalmentPlan';
import type { InstalmentPlans } from './generated/InstalmentPlans';
import type { InstalmentState } from './generated/InstalmentState';
import type { InstalmentsEnd } from './generated/InstalmentsEnd';
import type { InstalmentsPreview } from './generated/InstalmentsPreview';
import type { MonthInstalment } from './generated/MonthInstalment';
import type { NewInstalments } from './generated/NewInstalments';
import type { TransferWhy } from './generated/TransferWhy';
import type { TokenStore } from '../server';
import { locale } from '../i18n/index.svelte';

export type {
  CategorySpending,
  PeriodRef,
  ProjectedClose,
  Projection,
  ProjectionView,
  Spending,
  SpendingView,
  TrendsView,
};
export type { AccessToken, AccessTokenCreated, AccessTokenStatus, AccessTokenUse, NewAccessToken };
export type { EdenredCardAccount, EdenredConnected, EdenredSetupStarted, NewEdenredSetup };
export type {
  ConnectionProvider,
  FirstSync,
  FirstSyncStep,
  InvestmentValue,
  NewTrading212Connection,
  Trading212Environment,
  Trading212Key,
  EmailConfirmation,
  Health,
  Me,
  OpenBankingStatus,
  PasswordChange,
  ProfileUpdate,
  SetupRequest,
  SetupStatus,
  SignInProvider,
  SignInRequest,
  SignUpRequest,
};
export type {
  CashChange,
  CashCheck,
  DividendYear,
  Fill,
  Holding,
  HoldingHistory,
  InvestmentAccount,
  InvestmentMovement,
  MovementKind,
  OtherSide,
  WorthPoint,
};
export type {
  Carry,
  Cascade,
  ClosedPeriod,
  Month,
  MonthGap,
  MonthItem,
  MonthTransaction,
  MoneySide,
  MonthView,
};
export type {
  Answered,
  NewRule,
  PairChoice,
  RejectedTransfer,
  ReviewAnswer,
  ReviewQuestion,
  ReviewTransaction,
  Rule,
  TransferPair,
  TransferSignal,
  TransferWhy,
};
export type {
  Categorised,
  CategoryMove,
  CategoryQuestion,
  CategoryRule,
  CategoryRuleChange,
  CategoryRulePreview,
  CategorySuggestion,
  NewCategoryRule,
  RuleConditions,
};
export type {
  Category,
  CategoryKind,
  CategoryMark,
  CategoryMerged,
  CategoryTotal,
  CategoryUpdate,
  ChildrenGo,
  NewCategory,
};
export type {
  CardEntry,
  CardOwed,
  CardSettings,
  CardSignal,
  CardSummary,
  CardView,
  ClosingPreview,
  Statement,
  StatementDetail,
  StatementLine,
  StatementStatus,
};
export type {
  CommittedNext,
  DeclinedInstalment,
  Instalment,
  InstalmentCharge,
  InstalmentCorrection,
  InstalmentInterest,
  InstalmentPlan,
  InstalmentPlans,
  InstalmentState,
  InstalmentsEnd,
  InstalmentsPreview,
  MonthInstalment,
  NewInstalments,
};
export type { Bank, Connection, ConnectionStatus, SyncRun, SyncTrigger };
export type {
  Account,
  AccountGap,
  AccountKind,
  AccountUpdate,
  Change,
  ClosedMonthPreview,
  ComingUp,
  Flow,
  MonthPreview,
  NewAccount,
  NewPlanItem,
  NewTransaction,
  Occurrence,
  PlanHistory,
  PlanItem,
  PlanItemOutlook,
  PlanItemType,
  PlanItemVersion,
  PlanOutlook,
  Repeat,
  Transaction,
  TransactionEvent,
  Window,
};

/** Base URL of the API. Empty means the page's own origin (the dev proxy). */
export const apiBaseUrl: string = (import.meta.env.VITE_API_URL ?? '').replace(/\/+$/, '');

/**
 * The API answered an error, or could not be reached (`status` and `code`
 * undefined). `code` is the stable snake_case code of the JSON error body.
 */
export class ApiError extends Error {
  constructor(
    message: string,
    readonly status?: number,
    readonly code?: string,
    /** Seconds to wait, from `Retry-After` on a 429. */
    readonly retryAfter?: number,
  ) {
    super(message);
    this.name = 'ApiError';
  }
}

/** The paths that send an email: the code that confirms the address. */
const MAILS = new Set(['/api/sign-up', '/api/me/email/code', '/api/me/email']);

/** The response header in which the API hands a session token to the apps. */
export const TOKEN_HEADER = 'rahvo-session';

/**
 * Talks to one Rahvo API. On the web the session lives in an HttpOnly cookie
 * the browser sends. The Android and desktop apps pass `tokens`: they ask for
 * the session as a token (`Rahvo-Client: app`), which the API hands them on
 * sign-in and they send back as `Authorization: Bearer`.
 */
export class Api {
  constructor(
    readonly baseUrl: string = apiBaseUrl,
    private readonly fetchFn: typeof fetch = (...args) => fetch(...args),
    private readonly tokens?: TokenStore,
  ) {}

  private async send(method: string, path: string, body?: unknown): Promise<Response> {
    const headers: Record<string, string> = { Accept: 'application/json' };
    // What sends an email writes it in the person's language.
    if (MAILS.has(path)) headers['Accept-Language'] = locale();
    if (body !== undefined) headers['Content-Type'] = 'application/json';
    if (this.tokens) headers['Rahvo-Client'] = 'app';
    const token = this.tokens?.get();
    if (token) headers['Authorization'] = `Bearer ${token}`;
    const init: RequestInit = {
      method,
      credentials: this.tokens ? 'omit' : 'include',
      headers,
    };
    if (body !== undefined) init.body = JSON.stringify(body);
    let response: Response;
    try {
      response = await this.fetchFn(`${this.baseUrl}${path}`, init);
    } catch (cause) {
      throw new ApiError(`API unreachable: ${String(cause)}`);
    }
    if (this.tokens) {
      const handed = response.headers.get(TOKEN_HEADER);
      if (handed) this.tokens.set(handed);
      else if (response.status === 401 && token) this.tokens.set(null);
    }
    if (!response.ok) throw await errorFrom(response);
    return response;
  }

  private async json<T>(method: string, path: string, body?: unknown): Promise<T> {
    return (await (await this.send(method, path, body)).json()) as T;
  }

  health(): Promise<Health> {
    return this.json('GET', '/health');
  }

  /** Whether the server needs its first account, and how people get in. */
  setupStatus(): Promise<SetupStatus> {
    return this.json('GET', '/api/setup');
  }

  /** Creates the first account (the admin) with the code from the server log; signs it in. */
  createFirstAccount(body: SetupRequest): Promise<Me> {
    return this.json('POST', '/api/setup', body);
  }

  signIn(body: SignInRequest): Promise<Me> {
    return this.json('POST', '/api/session', body);
  }

  /**
   * Where the browser goes to sign in with a provider: a page to open, not a
   * call. It comes back to `/`, or to `/sign-in?error=<code>&provider=<id>`.
   */
  providerUrl(provider: SignInProvider): string {
    return `${this.baseUrl}/api/oauth/${encodeURIComponent(provider.id)}/start`;
  }

  /** Creates an account and signs it in; only when the server has sign-up open. */
  signUp(body: SignUpRequest): Promise<Me> {
    return this.json('POST', '/api/sign-up', body);
  }

  async signOut(): Promise<void> {
    await this.send('DELETE', '/api/session');
    this.tokens?.set(null);
  }

  /** The signed-in user; rejects with status 401 without a session. */
  me(): Promise<Me> {
    return this.json('GET', '/api/me');
  }

  /*
   * The month. `today` is the day it is for the person ("2026-12-18"): the
   * server may be in another time zone.
   */

  /** The period holding the day `period`, or the open one. */
  month(today: string, period: string | null = null): Promise<MonthView> {
    const query = new URLSearchParams({ today });
    if (period) query.set('period', period);
    return this.json('GET', `/api/month?${query}`);
  }

  /**
   * Where the money went in the period holding the day `from`, or in the open
   * one; with `to`, in all from the one to the other, added up. In these
   * accounts, or in all with none. `language` names the categories.
   */
  spending(
    today: string,
    language: string,
    from: string | null = null,
    accounts: readonly string[] = [],
    to: string | null = null,
  ): Promise<SpendingView> {
    const query = new URLSearchParams({ today, language });
    if (from) query.set('from', from);
    if (to) query.set('to', to);
    for (const account of accounts) query.append('account', account);
    return this.json('GET', `/api/analytics/spending?${query}`);
  }

  /** The last twelve periods, in these accounts, or in all with none. */
  trends(today: string, language: string, accounts: readonly string[] = []): Promise<TrendsView> {
    const query = new URLSearchParams({ today, language });
    for (const account of accounts) query.append('account', account);
    return this.json('GET', `/api/analytics/trends?${query}`);
  }

  /** Where the open period and its year will land, over every account. */
  projection(today: string): Promise<ProjectionView> {
    return this.json('GET', `/api/analytics/projection?${new URLSearchParams({ today })}`);
  }

  /** "Yes, it is my salary": periods start on its arrivals from now on. */
  async confirmMainIncome(transactionId: string): Promise<void> {
    const body: MainIncomeRequest = { transaction_id: transactionId };
    await this.send('PUT', '/api/main-income', body);
  }

  /** Back to calendar months: no salary marks them anymore. */
  async forgetMainIncome(): Promise<void> {
    await this.send('DELETE', '/api/main-income');
  }

  /** "No": this payer is not suggested again. */
  async declineMainIncome(transactionId: string): Promise<void> {
    const body: MainIncomeRequest = { transaction_id: transactionId };
    await this.send('POST', '/api/main-income/declined', body);
  }

  /**
   * A period starts on `day`, whatever was detected. With `replaces`, it is that
   * period's start that moves; without, a new period starts.
   */
  async setPeriodStart(today: string, day: string, replaces: string | null = null): Promise<void> {
    const body: PeriodStartRequest = { replaces };
    await this.send('PUT', `/api/period-starts/${day}?today=${today}`, body);
  }

  /** Back to the start Rahvo works out. */
  async clearPeriodStart(today: string, day: string): Promise<void> {
    await this.send('DELETE', `/api/period-starts/${day}?today=${today}`);
  }

  /** How much of the result of the closed period holding `day` goes into the next. */
  async setCarry(today: string, day: string, carry: Carry): Promise<void> {
    await this.send('PUT', `/api/periods/${day}/carry?today=${today}`, carry);
  }

  /** A fixed or saving item that won't happen in the period holding `day`. */
  async skipPlanItem(today: string, id: string, day: string): Promise<void> {
    await this.send('PUT', `/api/plan-items/${id}/skips/${day}?today=${today}`);
  }

  async unskipPlanItem(today: string, id: string, day: string): Promise<void> {
    await this.send('DELETE', `/api/plan-items/${id}/skips/${day}?today=${today}`);
  }

  /**
   * This transaction is the payment of that plan item, or money back on it
   * when it is a credit; null links it to nothing, so it follows its category.
   * With `outside` it stays out of the plan, whatever its category.
   */
  async linkPlanItem(
    transactionId: string,
    planItemId: string | null,
    outside = false,
  ): Promise<void> {
    const body: PlanItemLinkRequest = {
      plan_item_id: planItemId,
      ...(outside && { outside_plan: true }),
    };
    await this.send('PUT', `/api/transactions/${transactionId}/plan-item`, body);
  }

  /** The month before and after a change that isn't saved. */
  previewMonth(today: string, change: Change): Promise<MonthPreview> {
    return this.json('POST', `/api/month/preview?today=${today}`, change);
  }

  /*
   * What the person writes by hand: accounts, transactions, the plan.
   */

  accounts(): Promise<Account[]> {
    return this.json('GET', '/api/accounts');
  }

  addAccount(today: string, body: NewAccount): Promise<Account> {
    return this.json('POST', `/api/accounts?today=${today}`, body);
  }

  /*
   * Credit cards (spec 07). A statement is known by the 1st of the month it
   * usually closes in ("2026-12-01").
   */

  /** Every card, with the statement to look at. */
  cards(today: string): Promise<CardSummary[]> {
    return this.json('GET', `/api/cards?today=${today}`);
  }

  /** A card with one of its statements, or the one to look at. */
  card(today: string, id: string, statement: string | null = null): Promise<CardView> {
    const query = new URLSearchParams({ today, ...(statement && { statement }) });
    return this.json('GET', `/api/cards/${encodeURIComponent(id)}?${query}`);
  }

  changeCard(id: string, body: CardSettings): Promise<Account> {
    return this.json('PUT', `/api/cards/${id}`, body);
  }

  /** That statement closed on another day; its usual one takes the move back. */
  async moveClosing(today: string, id: string, statement: string, day: string): Promise<void> {
    const body: ClosingDate = { closes_on: day };
    await this.send('PUT', `/api/cards/${id}/closings/${statement}?today=${today}`, body);
  }

  /** What moving it would change; nothing is saved. */
  previewClosing(
    today: string,
    id: string,
    statement: string,
    day: string,
  ): Promise<ClosingPreview> {
    const body: ClosingDate = { closes_on: day };
    return this.json('POST', `/api/cards/${id}/closings/${statement}/preview?today=${today}`, body);
  }

  /*
   * Card purchases paid in instalments (spec 07).
   */

  instalments(today: string): Promise<InstalmentPlans> {
    return this.json('GET', `/api/instalments?today=${today}`);
  }

  /** A purchase the bank booked whole is paid in several. */
  splitPurchase(today: string, body: NewInstalments): Promise<InstalmentPlan> {
    return this.json('POST', `/api/instalments?today=${today}`, body);
  }

  /** What splitting it would give; nothing is saved. */
  previewSplit(today: string, body: NewInstalments): Promise<InstalmentsPreview> {
    return this.json('POST', `/api/instalments/preview?today=${today}`, body);
  }

  /** All that the person says of one instalment, in place of what they said before. */
  async correctInstalment(
    today: string,
    id: string,
    number: number,
    body: InstalmentCorrection,
  ): Promise<void> {
    await this.send('PUT', `/api/instalments/${id}/${number}?today=${today}`, body);
  }

  /** The purchase counts as it was booked again. */
  async undoInstalments(id: string): Promise<void> {
    await this.send('DELETE', `/api/instalments/${id}`);
  }

  /** What was left is all on one statement. */
  async endInstalments(today: string, id: string, body: InstalmentsEnd): Promise<void> {
    await this.send('PUT', `/api/instalments/${id}/end?today=${today}`, body);
  }

  /** The instalments go on as before they were ended. */
  async resumeInstalments(id: string): Promise<void> {
    await this.send('DELETE', `/api/instalments/${id}/end`);
  }

  /** The newest transactions of every account, the deleted ones too. */
  async transactions(): Promise<Transaction[]> {
    // The API answers either the ones that count or the deleted ones.
    const [counted, deleted] = await Promise.all([
      this.json<Transaction[]>('GET', '/api/transactions'),
      this.json<Transaction[]>('GET', '/api/transactions?deleted=true'),
    ]);
    return [...counted, ...deleted];
  }

  /**
   * The newest transactions of a category and its children, or with 'none' the
   * expenses and income without one.
   */
  transactionsIn(category: string): Promise<Transaction[]> {
    return this.json('GET', `/api/transactions?${new URLSearchParams({ category })}`);
  }

  /** The ones booked on one day. */
  transactionsOn(day: string): Promise<Transaction[]> {
    return this.json('GET', `/api/transactions?${new URLSearchParams({ from: day, to: day })}`);
  }

  addTransaction(body: NewTransaction): Promise<Transaction> {
    return this.json('POST', '/api/transactions', body);
  }

  /** The answer has a new id: an edit writes a new version. */
  editTransaction(id: string, body: NewTransaction): Promise<Transaction> {
    return this.json('PUT', `/api/transactions/${id}`, body);
  }

  async deleteTransaction(id: string): Promise<void> {
    await this.send('DELETE', `/api/transactions/${id}`);
  }

  /** The answer has a new id, as after an edit. */
  restoreTransaction(id: string): Promise<Transaction> {
    return this.json('POST', `/api/transactions/${id}/restore`);
  }

  /** What happened to a transaction, oldest first. */
  transactionHistory(id: string): Promise<TransactionEvent[]> {
    return this.json('GET', `/api/transactions/${id}/history`);
  }

  /** What kind of money it is; 'ignored' leaves it out of the month. */
  async setFlow(id: string, flow: Flow): Promise<void> {
    const body: FlowRequest = { flow };
    await this.send('PUT', `/api/transactions/${id}/flow`, body);
  }

  /**
   * Null takes away the category the person chose, so rules and suggestions
   * decide again. With `rule`, what fits it gets the category too. The answer
   * says what was written, for `undoCategorised`.
   */
  setCategory(
    id: string,
    category: string | null,
    rule: RuleConditions | null = null,
  ): Promise<Categorised> {
    const body: TransactionCategoryRequest = { category, ...(rule && { rule }) };
    return this.json('PUT', `/api/transactions/${id}/category`, body);
  }

  /** One category for several transactions: all of them or none. */
  categorise(
    ids: string[],
    category: string | null,
    rule: RuleConditions | null = null,
  ): Promise<Categorised> {
    const body: CategoriseRequest = { transaction_ids: ids, category, ...(rule && { rule }) };
    return this.json('POST', '/api/transactions/category', body);
  }

  async undoCategorised(done: Categorised): Promise<void> {
    await this.send('POST', '/api/transactions/category/undo', done);
  }

  /** The ways a rule could know the next one like this, the surest first. */
  ruleOffers(id: string): Promise<RuleConditions[]> {
    return this.json('GET', `/api/transactions/${id}/category-rules`);
  }

  /** The transactions without a category, by payee, the largest group first. */
  categoryQuestions(): Promise<CategoryQuestion[]> {
    return this.json('GET', '/api/review/categories');
  }

  /** The rules about categories, in the order they apply. */
  categoryRules(today: string): Promise<CategoryRule[]> {
    return this.json('GET', `/api/category-rules?today=${today}`);
  }

  /** `at` is its place: 0 is the first. */
  addCategoryRule(body: NewCategoryRule, at: number): Promise<CategoryRuleSaved> {
    return this.json('POST', `/api/category-rules?at=${at}`, body);
  }

  /** With `keepRest`, what it no longer fits stays with the rule as it was. */
  changeCategoryRule(
    id: string,
    rule: NewCategoryRule,
    keepRest = false,
  ): Promise<CategoryRuleSaved> {
    const body: CategoryRuleUpdate = { rule, keep_rest: keepRest };
    return this.json('PUT', `/api/category-rules/${id}`, body);
  }

  async deleteCategoryRule(id: string): Promise<void> {
    await this.send('DELETE', `/api/category-rules/${id}`);
  }

  /** Every rule, in its new order. */
  async orderCategoryRules(ids: string[]): Promise<void> {
    const body: CategoryRuleOrder = { ids };
    await this.send('PUT', '/api/category-rules/order', body);
  }

  /** What a change would do to the whole history; nothing is saved. */
  previewCategoryRule(today: string, change: CategoryRuleChange): Promise<CategoryRulePreview> {
    return this.json('POST', `/api/category-rules/preview?today=${today}`, change);
  }

  /*
   * Categories (spec 05). `language` is the one Rahvo's own are named in; a name
   * can't repeat one of those.
   */

  /** Rahvo's and the person's own, the hidden and archived ones too. */
  categories(language: string, today: string): Promise<Category[]> {
    return this.json('GET', `/api/categories?${new URLSearchParams({ language, today })}`);
  }

  addCategory(language: string, body: NewCategory): Promise<Category> {
    return this.json('POST', `/api/categories?${new URLSearchParams({ language })}`, body);
  }

  async changeCategory(language: string, id: string, body: CategoryUpdate): Promise<void> {
    const query = new URLSearchParams({ language });
    await this.send('PATCH', `/api/categories/${id}?${query}`, body);
  }

  /** One of the person's own leaves the pickers; its transactions keep it. */
  async archiveCategory(id: string): Promise<void> {
    await this.send('POST', `/api/categories/${id}/archive`);
  }

  /** Brings back one that was archived, or merged into another. */
  async unarchiveCategory(id: string): Promise<void> {
    await this.send('POST', `/api/categories/${id}/unarchive`);
  }

  /** One of Rahvo's leaves the pickers. */
  async hideCategory(id: string): Promise<void> {
    await this.send('POST', `/api/categories/${id}/hide`);
  }

  async unhideCategory(id: string): Promise<void> {
    await this.send('POST', `/api/categories/${id}/unhide`);
  }

  /** `unarchiveCategory` undoes it. */
  mergeCategory(id: string, body: MergeCategory): Promise<CategoryMerged> {
    return this.json('POST', `/api/categories/${id}/merge`, body);
  }

  /** Only for one nothing ever pointed at. */
  async deleteCategory(id: string): Promise<void> {
    await this.send('DELETE', `/api/categories/${id}`);
  }

  planItems(): Promise<PlanItem[]> {
    return this.json('GET', '/api/plan-items');
  }

  /** When the items that don't come every month fall, over the next twelve. */
  planOutlook(today: string): Promise<PlanOutlook> {
    return this.json('GET', `/api/plan-items/outlook?today=${today}`);
  }

  /** The closed months from before there was a plan: an item may be extended there. */
  planHistory(today: string): Promise<PlanHistory> {
    return this.json('GET', `/api/plan-items/history?today=${today}`);
  }

  addPlanItem(today: string, body: NewPlanItem): Promise<PlanItem> {
    return this.json('POST', `/api/plan-items?today=${today}`, body);
  }

  /**
   * All the versions of a plan item, in place of the ones it has. From
   * `historyFrom` on, the last one also holds in the months before the plan.
   */
  async setPlanItemVersions(
    today: string,
    id: string,
    versions: PlanItemVersion[],
    historyFrom = '',
  ): Promise<void> {
    const body: PlanItemVersions = {
      versions,
      ...(historyFrom && { history_from: historyFrom }),
    };
    await this.send('PUT', `/api/plan-items/${id}/versions?today=${today}`, body);
  }

  /** Only for an item nothing was paid with. */
  async deletePlanItem(id: string): Promise<void> {
    await this.send('DELETE', `/api/plan-items/${id}`);
  }

  /*
   * Transfers between the person's accounts (spec 03).
   */

  /** What Rahvo couldn't settle, the newest money first. */
  review(): Promise<ReviewQuestion[]> {
    return this.json('GET', '/api/review');
  }

  /** The answer says what was written, for `undoAnswer`. */
  answerReview(body: ReviewAnswer): Promise<Answered> {
    return this.json('POST', '/api/review/answers', body);
  }

  async undoAnswer(answered: Answered): Promise<void> {
    await this.send('POST', '/api/review/undo', answered);
  }

  /** "Not a transfer", of the one this transaction is in. */
  undoTransfer(transactionId: string): Promise<TransferUndone> {
    return this.json('DELETE', `/api/transactions/${transactionId}/transfer`);
  }

  /** Why Rahvo took this transaction and another for one movement. */
  transferWhy(transactionId: string): Promise<TransferWhy> {
    return this.json('GET', `/api/transactions/${transactionId}/transfer`);
  }

  /** What the person said is no transfer, or no account of theirs. */
  rejectedTransfers(): Promise<RejectedTransfer[]> {
    return this.json('GET', '/api/transfers/rejected');
  }

  /** Takes a "no" back: it can be matched, or asked about, again. */
  async forgetRejected(id: string): Promise<void> {
    await this.send('DELETE', `/api/transfers/rejected/${id}`);
  }

  /** In the order they apply. */
  rules(): Promise<Rule[]> {
    return this.json('GET', '/api/rules');
  }

  /**
   * What a rule would know the next transaction like this one by, still without
   * the account on the other side; null when nothing does.
   */
  transferRule(transactionId: string): Promise<NewRule | null> {
    return this.json('GET', `/api/transactions/${transactionId}/rule`);
  }

  addRule(body: NewRule): Promise<Rule> {
    return this.json('POST', '/api/rules', body);
  }

  changeRule(id: string, body: NewRule): Promise<Rule> {
    return this.json('PUT', `/api/rules/${id}`, body);
  }

  async deleteRule(id: string): Promise<void> {
    await this.send('DELETE', `/api/rules/${id}`);
  }

  /** Whether this server can connect banks, and the country it lists first. */
  openBanking(): Promise<OpenBankingStatus> {
    return this.json('GET', '/api/open-banking');
  }

  /*
   * Connecting a bank (spec 02).
   */

  /** The banks of a country ("PT"), by name. */
  banks(country: string): Promise<Bank[]> {
    return this.json('GET', `/api/banks?country=${encodeURIComponent(country)}`);
  }

  /**
   * Starts signing in at a bank: the answer is the bank's page to open. The bank
   * sends the person back to `/accounts?connected=<id>`, or to
   * `/accounts?bank_error=<code>`.
   */
  connect(body: NewConnection): Promise<ConnectionStarted> {
    return this.json('POST', '/api/connections', body);
  }

  connections(): Promise<Connection[]> {
    return this.json('GET', '/api/connections');
  }

  /**
   * Signs in again at the connection's bank. It comes back to
   * `/accounts?renewed=<id>` (and `&new=<account ids>`), or to
   * `/accounts?bank_error=<code>&renewing=<id>`.
   */
  renewConnection(id: string): Promise<ConnectionStarted> {
    return this.json('POST', `/api/connections/${id}/renew`);
  }

  /** Puts the connection's warning off for a day. */
  async snoozeConnection(id: string): Promise<void> {
    await this.send('POST', `/api/connections/${id}/snooze`);
  }

  /** Ends the access at the bank; the accounts and their transactions stay. */
  async removeConnection(id: string): Promise<void> {
    await this.send('DELETE', `/api/connections/${id}`);
  }

  /** Of a removed connection: deletes all it imported, and what was said about it. */
  async deleteConnectionData(id: string): Promise<void> {
    await this.send('DELETE', `/api/connections/${id}/data`);
  }

  /**
   * Reads the connection's accounts from the bank now, at most every 15
   * minutes; the answer is its last syncs, newest first.
   */
  sync(id: string): Promise<SyncRun[]> {
    return this.json('POST', `/api/connections/${id}/sync`);
  }

  /** The connection's last syncs, newest first. */
  runs(id: string): Promise<SyncRun[]> {
    return this.json('GET', `/api/connections/${id}/runs`);
  }

  /**
   * Checks a Trading 212 key and connects its account. The first sync goes on
   * at the server; `connections()` says how far it is.
   */
  connectTrading212(body: NewTrading212Connection): Promise<Connection> {
    return this.json('POST', '/api/trading212/connections', body);
  }

  /** Checks another key of the same Trading 212 account, and uses it from now on. */
  replaceTrading212Key(id: string, body: Trading212Key): Promise<Connection> {
    return this.json('PUT', `/api/trading212/connections/${id}/key`, body);
  }

  /** Erases the key; the account and what it brought stay. */
  async removeTrading212(id: string): Promise<void> {
    await this.send('DELETE', `/api/trading212/connections/${id}`);
  }

  /** Step 1 of connecting a meal card: Edenred then e-mails a code. */
  startEdenred(body: NewEdenredSetup): Promise<EdenredSetupStarted> {
    return this.json('POST', '/api/edenred/setup', body);
  }

  /** Step 1 again, with what the server still holds, for another code. */
  resendEdenredCode(setup: string): Promise<EdenredSetupStarted> {
    return this.json('POST', `/api/edenred/setup/${setup}/resend`);
  }

  /** Step 2: the code Edenred e-mailed. */
  async giveEdenredCode(setup: string, body: EdenredCode): Promise<void> {
    await this.send('POST', `/api/edenred/setup/${setup}/code`, body);
  }

  /** Step 3: the PIN. The cards are connected, and their first sync goes on at the server. */
  giveEdenredPin(setup: string, body: EdenredPin): Promise<EdenredConnected> {
    return this.json('POST', `/api/edenred/setup/${setup}/pin`, body);
  }

  /** The person stopped halfway: the server forgets the password. */
  async cancelEdenred(setup: string): Promise<void> {
    await this.send('DELETE', `/api/edenred/setup/${setup}`);
  }

  /** Erases what signs in at Edenred; the accounts and what they brought stay. */
  async removeEdenred(id: string): Promise<void> {
    await this.send('DELETE', `/api/edenred/connections/${id}`);
  }

  /** The app was opened: reads what the investments are worth, at most once a minute. */
  refreshValues(): Promise<ValuesRefreshed> {
    return this.json('POST', '/api/trading212/values');
  }

  /** What an investment account is worth, what it holds and what was put in. */
  investment(account: string): Promise<InvestmentAccount> {
    return this.json('GET', `/api/investments/${account}`);
  }

  /** The buys, sells and dividends of a holding. */
  holding(account: string, ticker: string): Promise<HoldingHistory> {
    const path = `/api/investments/${account}/holdings/${encodeURIComponent(ticker)}`;
    return this.json('GET', path);
  }

  /** The dividends and interest of a year. */
  dividends(account: string, year: number): Promise<DividendYear> {
    return this.json('GET', `/api/investments/${account}/dividends?year=${year}`);
  }

  /** Renames an account, changes its kind, tracks it or not. */
  updateAccount(id: string, body: AccountUpdate): Promise<Account> {
    return this.json('PATCH', `/api/accounts/${id}`, body);
  }

  /** The account kept by hand takes the place of the connected one `id`. */
  mergeAccount(id: string, manualAccountId: string): Promise<Account> {
    const body: AccountMerge = { manual_account_id: manualAccountId };
    return this.json('POST', `/api/accounts/${id}/merge`, body);
  }

  updateProfile(body: ProfileUpdate): Promise<Me> {
    return this.json('PATCH', '/api/me', body);
  }

  /** Sends a new code to the email to confirm; the server says how long before another. */
  sendEmailCode(): Promise<Me> {
    return this.json('POST', '/api/me/email/code');
  }

  /** Confirms the email with the code sent to it. */
  confirmEmail(code: string): Promise<Me> {
    const body: EmailCode = { code };
    return this.json('POST', '/api/me/email/confirm', body);
  }

  /** Corrects an email not yet confirmed, and sends the code to the new one. */
  changeEmail(email: string): Promise<Me> {
    const body: EmailChange = { email };
    return this.json('PUT', '/api/me/email', body);
  }

  /** Changes the password; signs out the person's other devices, not this one. */
  async changePassword(body: PasswordChange): Promise<void> {
    await this.send('PUT', '/api/me/password', body);
  }

  /** The person's access tokens, which only read: newest first, with their last use. */
  accessTokens(): Promise<AccessToken[]> {
    return this.json('GET', '/api/me/tokens');
  }

  /** Makes a token that only reads; its secret comes back this once. */
  createAccessToken(body: NewAccessToken): Promise<AccessTokenCreated> {
    return this.json('POST', '/api/me/tokens', body);
  }

  /** Revokes a token: it opens nothing from now on. */
  async revokeAccessToken(id: string): Promise<void> {
    await this.send('DELETE', `/api/me/tokens/${encodeURIComponent(id)}`);
  }
}

async function errorFrom(response: Response): Promise<ApiError> {
  let code: string | undefined;
  let message = `API answered ${response.status}`;
  try {
    const body = (await response.json()) as Partial<ErrorBody>;
    if (body.error) {
      code = body.error.code;
      message = body.error.message;
    }
  } catch {
    // Not JSON (a proxy's page): the status says enough.
  }
  const retry = Number(response.headers.get('Retry-After'));
  return new ApiError(
    message,
    response.status,
    code,
    Number.isFinite(retry) && retry > 0 ? retry : undefined,
  );
}

/** `GET /health`. Throws `ApiError` when the API is unreachable or answers an error. */
export async function getHealth(
  baseUrl: string = apiBaseUrl,
  fetchFn: typeof fetch = fetch,
): Promise<Health> {
  let response: Response;
  try {
    response = await fetchFn(`${baseUrl}/health`, { headers: { Accept: 'application/json' } });
  } catch (cause) {
    throw new ApiError(`API unreachable: ${String(cause)}`);
  }
  if (!response.ok) {
    throw new ApiError(`API answered ${response.status}`, response.status);
  }
  return (await response.json()) as Health;
}

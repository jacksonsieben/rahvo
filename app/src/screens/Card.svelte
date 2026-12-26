<!--
  A credit card (docs/spec/07-credit-cards.md): what is owed on it, the statement
  to look at (the last closed one until it is paid, then the open one) and the
  others. Which card, and which statement, are in the address.
-->
<script lang="ts">
  import { cardQuery } from '../lib/address';
  import type { Api, CardView, Statement } from '../lib/api/client';
  import { stoppedText, syncState } from '../lib/banks';
  import {
    hasDays,
    limitCells,
    limitOf,
    owedOn,
    statementMeta,
    statementTitle,
    statusChip,
  } from '../lib/cards';
  import type { Connections } from '../lib/connections.svelte';
  import { dayRange, monthName, ordinal, shortDay } from '../lib/dates';
  import { TINT, type Shape } from '../lib/dm';
  import type { Desk, Mode } from '../lib/entry/desk.svelte';
  import { errorText } from '../lib/errors';
  import { locale, t, tn } from '../lib/i18n/index.svelte';
  import {
    chargesIn,
    isRunning,
    planCells,
    planMeta,
    statesOf,
    sumOf,
    toCome,
  } from '../lib/instalments';
  import { typedMoney } from '../lib/money';
  import { mark } from '../lib/month/cascade';
  import { amount } from '../lib/month/text';
  import { go, query } from '../lib/router.svelte';
  import ErrorBanner from '../lib/ui/ErrorBanner.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import DotFigure from '../lib/ui/DotFigure.svelte';
  import Sheet from '../lib/ui/Sheet.svelte';
  import Svg from '../lib/ui/Svg.svelte';
  import ClosingForm from './cards/ClosingForm.svelte';
  import FindPayment from './cards/FindPayment.svelte';
  import SplitPick from './cards/SplitPick.svelte';
  import StatementCard from './cards/StatementCard.svelte';
  import Failed from './entry/Failed.svelte';
  import Panel from './entry/Panel.svelte';

  let {
    api,
    desk,
    banks,
    onRetry,
  }: { api: Api; desk: Desk; banks: Connections; onRetry: () => void } = $props();

  const MODES: Mode[] = [
    'edit-card',
    'new-tx',
    'edit-tx',
    'tx',
    'pick-category',
    'delete-tx',
    'ignore-tx',
    'refund-tx',
    'between-tx',
    'undo-transfer',
    'split-tx',
    'plan',
    'end-plan',
    'correct-instalment',
  ];
  /** How many of the other statements show at first. */
  const FEW = 6;

  const id = $derived(query('id') ?? '');
  const wanted = $derived(query('statement'));
  const account = $derived(
    desk.accounts.find((one) => one.id === id && one.kind === 'credit_card'),
  );

  let view = $state.raw<CardView | null>(null);
  let error = $state<unknown>(null);
  let every = $state(false);
  let sheet = $state<'closing' | 'payment' | 'split' | null>(null);
  /** The statement the sheet is about. */
  let about = $state.raw<Statement | null>(null);

  // Read again after anything is written: the desk loads its accounts anew.
  let asked = 0;
  $effect(() => {
    if (account) void read(id, wanted);
  });
  async function read(card: string, statement: string | null) {
    const mine = ++asked;
    try {
      const found = await api.card(desk.today(), card, statement);
      if (mine !== asked) return;
      view = found;
      error = null;
    } catch (cause) {
      if (mine === asked) error = cause;
    }
  }

  const currency = $derived(account?.currency ?? 'EUR');
  const settings = $derived(account?.card?.settings);
  /** What the balance says, which may leave instalments out. */
  const balance = $derived(account ? owedOn(account) : null);
  const limit = $derived(account ? limitOf(account) : null);
  const payer = $derived(settings?.pays_from ? desk.accountOf(settings.pays_from) : undefined);
  const mine = $derived(view?.account_id === id ? view : null);
  const parts = $derived(mine?.owed ?? null);
  const owed = $derived(parts?.total_minor ?? balance);
  const shown = $derived(mine?.shown ?? null);
  const statements = $derived(mine?.statements ?? []);
  const others = $derived(
    statements.filter((statement) => statement.month !== shown?.statement.month),
  );
  /** The ones still being paid come first. */
  const plans = $derived(
    [...(mine?.instalments ?? [])].sort((a, b) => Number(isRunning(b)) - Number(isRunning(a))),
  );
  const running = $derived(plans.filter(isRunning));
  const past = $derived(others.filter(({ status }) => status !== 'open'));
  const last = $derived(statements.find((statement) => statement.status !== 'open'));
  /** The day the statement after the one shown closes: payments until then are its own. */
  const paidBy = $derived.by(() => {
    const at = statements.findIndex((one) => one.month === shown?.statement.month);
    return at > 0 ? (statements[at - 1]?.closes_on ?? null) : null;
  });

  const subtitle = $derived.by(() => {
    if (!account) return '';
    const connection = banks.list.find((one) => one.id === account.connection_id);
    const synced = connection && syncState(connection, new Date());
    return [
      t('cards.card'),
      connection?.institution,
      account.card?.number_end && `•••• ${account.card.number_end}`,
      account.by_hand ? t('cards.by_hand') : stoppedText(account, banks.list) || synced,
    ]
      .filter(Boolean)
      .join(' · ');
  });

  const facts = $derived.by(() => {
    if (!settings) return [];
    const list: { lead: string; rest: string }[] = [];
    if (limit) {
      list.push({ lead: amount(limit, currency), rest: t('cards.limit') });
      if (owed !== null)
        list.push({
          lead: amount(Math.max(limit - owed, 0), currency),
          rest: t('cards.available'),
        });
    }
    const day = (n: number) => t('cards.day', { day: ordinal(n) });
    if (settings.closing_day)
      list.push({ lead: day(settings.closing_day), rest: t('cards.fact_closes') });
    if (settings.due_day) list.push({ lead: day(settings.due_day), rest: t('cards.fact_due') });
    if (payer) list.push({ lead: payer.name, rest: t('cards.fact_pays') });
    return list;
  });

  /** When what is owed is asked for: on this statement, the open one, or later. */
  const schedule = $derived.by(() => {
    if (!parts || statements.length === 0) return [];
    const { total_minor, closed_minor, open_minor, to_come_minor } = parts;
    const list: { label: string; minor: number }[] = [];
    if (last && closed_minor !== 0) {
      const key = last.due_on < desk.today() ? 'cards.owe_closed_late' : 'cards.owe_closed';
      const says = { month: monthName(last.month), day: shortDay(last.due_on) };
      list.push({ label: t(key, says), minor: closed_minor });
    }
    const open = statements.find(({ status }) => status === 'open');
    if (open)
      list.push({
        label: t('cards.owe_open', { day: shortDay(open.closes_on) }),
        minor: open_minor,
      });
    if (to_come_minor !== 0) {
      const later = plans.flatMap(toCome);
      const months = later.map(({ month }) => month).sort();
      const until = monthName(months.at(-1) ?? desk.today());
      const label = tn('cards.owe_later', later.length, { last: until });
      list.push({
        label: later.some(chargesIn) ? t('cards.owe_no_interest', { label }) : label,
        minor: to_come_minor,
      });
    }
    const rest = total_minor - closed_minor - open_minor - to_come_minor;
    if (rest !== 0) list.push({ label: t('cards.owe_else'), minor: rest });
    return list;
  });

  const source = $derived.by(() => {
    if (!account || owed === null || balance === null) return '';
    if (account.by_hand) return t('cards.owe_hand');
    return owed === balance
      ? t('cards.owe_bank')
      : t('cards.owe_worked', { bank: amount(balance, currency) });
  });

  /** Brings a section of the page into view, for the keyboard too. */
  function jump(to: string) {
    const heading = document.getElementById(to);
    heading?.focus({ preventScroll: true });
    heading?.scrollIntoView?.({ block: 'start' });
  }

  const section = $derived.by(() => {
    if (shown?.statement.status === 'open') return t('cards.open_statement');
    return t(shown?.statement.month === last?.month ? 'cards.last_closed' : 'cards.earlier');
  });

  interface Ask {
    tone: '' | 'warn' | 'bad';
    shape: Shape;
    title: string;
    text: string;
    /** How far the bank's figure is, when it is another. */
    off: string;
  }

  /** What the last closed statement asks for; nothing once it is paid. */
  const banner = $derived.by((): Ask | null => {
    if (!last) return null;
    const month = monthName(last.month);
    const day = shortDay(last.due_on);
    const left = amount(last.left_minor, currency);
    switch (last.status) {
      case 'due': {
        const bank = shown?.statement.month === last.month ? shown.bank_total_minor : null;
        const off = bank === null ? 0 : bank - last.total_minor;
        const says = {
          bank: amount(bank ?? 0, currency),
          off: amount(Math.abs(off), currency),
        };
        return {
          tone: '',
          shape: 'circle',
          title: t('cards.due_title', { month }),
          text: t('cards.due_text', { amount: left, day }),
          off: off === 0 ? '' : t('cards.bank_off', says),
        };
      }
      case 'partly_paid':
        return {
          tone: 'warn',
          shape: 'half',
          title: t(last.rolls_over ? 'cards.partial_title' : 'cards.partial_due_title', { month }),
          text: last.rolls_over
            ? t('cards.partial_text', { amount: left, month })
            : t('cards.partial_due_text', { amount: left, day }),
          off: '',
        };
      case 'overdue':
        return {
          tone: 'bad',
          shape: 'diamond',
          title: t('cards.overdue_title', { month }),
          text: t('cards.overdue_text', { amount: left, day }),
          off: '',
        };
      default:
        return null;
    }
  });

  function open(which: 'closing' | 'payment' | 'split', statement: Statement) {
    desk.failed = '';
    about = statement;
    sheet = which;
  }

  function see(statement: Statement) {
    go('/card', { query: cardQuery(id, statement.month) });
  }

  /** The payment of a card kept by hand, from an account Rahvo doesn't see. */
  function writePayment(statement: Statement) {
    desk.show('new-tx');
    if (desk.mode !== 'new-tx') return;
    desk.startIn(id, {
      direction: 'in',
      category: 'transfer',
      amount: typedMoney(statement.left_minor, currency),
      name: t('cards.payment_name'),
    });
  }

  /** A purchase, or the whole statement on the day it closed. */
  function write() {
    desk.show('new-tx');
    if (desk.mode !== 'new-tx') return;
    const whole = settings?.entry === 'statements' && last;
    desk.startIn(id, whole ? { date: last.closes_on, name: statementTitle(last) } : {});
  }
</script>

{#if desk.error}<Failed error={desk.error} {onRetry} />{/if}

{#if account}
  <div class="mo en-one stack-lg en-screen">
    <p class="topbar__sub mo-sub">{subtitle.toLocaleUpperCase(locale())}</p>
    <div class="stack-lg">
      <section class="card" aria-labelledby="owed-title">
        <p class="overline" id="owed-title">
          {t(owed !== null && owed < 0 ? 'cards.in_credit' : 'cards.you_owe')}
        </p>
        {#if owed === null}
          <p class="cd-none">{t('cards.no_balance')}</p>
        {:else}
          <p class="cd-owed"><DotFigure minor={Math.abs(owed)} {currency} height={40} /></p>
          {#if limit}<Svg svg={limitCells(owed, limit)} />{/if}
        {/if}
        <ul class="cd-facts">
          {#each facts as fact (fact.rest)}<li><b>{fact.lead}</b> {fact.rest}</li>{/each}
        </ul>
        {#if schedule.length > 0}
          <dl class="mo-sum cd-when">
            {#each schedule as { label, minor } (label)}
              <div>
                <dt>{label}</dt>
                <dd class="num">{amount(minor, currency)}</dd>
              </div>
            {/each}
          </dl>
        {/if}
        <p class="mo-detail__foot">
          {source}
          {#if limit}
            {t(owed !== null && owed > limit ? 'cards.over_limit' : 'cards.limit_note')}
          {/if}
        </p>
        {#each account.gaps as gap (gap.from + gap.to)}
          <p class="mo-detail__foot">
            {t('consent.gap', { days: dayRange(gap.from, gap.to) })}
          </p>
        {/each}
        <div class="mo-signal__acts">
          {#if running.length > 0}
            <button class="mo-act" type="button" onclick={() => jump('card-plans')}>
              {t('cards.go_plans', { count: running.length })}
            </button>
          {/if}
          {#if past.length > 0}
            <button class="mo-act" type="button" onclick={() => jump('card-past')}>
              {t('cards.go_past', { count: past.length })}
            </button>
          {/if}
          <button class="mo-act" type="button" onclick={() => desk.show('edit-card', id)}>
            {t('cards.settings')}
          </button>
          {#if account.by_hand}
            <button class="mo-act" type="button" onclick={write}>
              {t(
                settings?.entry === 'statements' ? 'cards.write_statement' : 'cards.write_purchase',
              )}
            </button>
          {/if}
        </div>
      </section>

      {#if !hasDays(account)}
        <div class="banner mo-signal" role="status">
          <span class="mo-signal__mark" aria-hidden="true"><Svg svg={mark('circle')} /></span>
          <div class="grow">
            <b>{t('cards.days_title')}</b>
            {t('cards.days_text')}
            <div class="mo-signal__acts">
              <button class="mo-act" type="button" onclick={() => desk.show('edit-card', id)}>
                {t('cards.set_days')}
              </button>
            </div>
          </div>
        </div>
      {/if}

      {#if error}
        <ErrorBanner message={errorText(error)} />
        <button class="btn btn--secondary" type="button" onclick={() => read(id, wanted)}>
          {t('app.retry')}
        </button>
      {/if}

      {#if banner && last}
        <div
          class="banner mo-signal"
          class:banner--warn={banner.tone === 'warn'}
          class:banner--bad={banner.tone === 'bad'}
          role="status"
        >
          <span class="mo-signal__mark" aria-hidden="true"><Svg svg={mark(banner.shape)} /></span>
          <div class="grow">
            <b>{banner.title}</b>
            {banner.text}
            {banner.off}
            <div class="mo-signal__acts">
              {#if banner.off}
                <button class="mo-act" type="button" onclick={() => open('closing', last)}>
                  {t('cards.see_different')}
                </button>
              {/if}
              {#if account.by_hand}
                <button class="mo-act" type="button" onclick={() => writePayment(last)}>
                  {t('cards.paid_elsewhere')}
                </button>
              {:else if last.status !== 'due'}
                <button class="mo-act" type="button" onclick={() => open('payment', last)}>
                  {t('cards.find_payment')}
                </button>
              {/if}
            </div>
          </div>
        </div>
      {/if}

      {#if shown}
        <section>
          <div class="section-title"><h2>{section}</h2></div>
          <StatementCard
            {desk}
            detail={shown}
            {currency}
            {paidBy}
            onMove={() => shown && open('closing', shown.statement)}
            onSplit={() => shown && open('split', shown.statement)}
          />
        </section>
      {:else if hasDays(account) && mine && !error}
        <p class="en-foot">{t('cards.no_statements')}</p>
      {/if}

      {#if plans.length > 0}
        <section>
          <div class="section-title">
            <h2 id="card-plans" tabindex="-1">{t('cards.instalments')}</h2>
          </div>
          <div class="card card--flush">
            <ul class="list">
              {#each plans as plan (plan.id)}
                {@const left = toCome(plan)}
                <li>
                  <button
                    class="lrow"
                    type="button"
                    data-row={plan.id}
                    aria-current={desk.id === plan.id ? 'true' : undefined}
                    onclick={() => desk.show('plan', plan.id)}
                  >
                    <span class="lrow__lead"><Svg svg={mark('square', TINT.square)} /></span>
                    <span class="lrow__body">
                      <span class="lrow__title d-block">{plan.name || '—'}</span>
                      <span class="lrow__meta d-block cd-wrap">{planMeta(plan, currency)}</span>
                      <Svg svg={planCells(statesOf(plan))} />
                    </span>
                    <span class="lrow__trail">
                      {#if left.length > 0}
                        <span class="amount d-block">{amount(sumOf(left), currency)}</span>
                        <span class="small muted">{t('cards.inst_to_come')}</span>
                      {:else}
                        <span class="small muted">{t('cards.inst_none_to_come')}</span>
                      {/if}
                    </span>
                    <Icon name="chevron" class="lrow__chev" />
                  </button>
                </li>
              {/each}
            </ul>
          </div>
        </section>
      {/if}

      {#if others.length > 0}
        <section>
          <div class="section-title">
            <h2 id="card-past" tabindex="-1">
              {t(past.length === others.length ? 'cards.past' : 'cards.others')}
            </h2>
          </div>
          {#if plans.length === 0}<p class="en-foot">{t('cards.find_split')}</p>{/if}
          <div class="card card--flush">
            <ul class="list">
              {#each every ? others : others.slice(0, FEW) as statement (statement.month)}
                {@const chip = statusChip(statement)}
                <li>
                  <button class="lrow" type="button" onclick={() => see(statement)}>
                    <span class="lrow__lead"><Svg svg={mark('ring', 'var(--ink-2)')} /></span>
                    <span class="lrow__body">
                      <span class="lrow__title d-block">{statementTitle(statement)}</span>
                      <span class="lrow__meta d-block">{statementMeta(statement)}</span>
                      <span class="chip chip--{chip.kind} cd-chip">{chip.text}</span>
                    </span>
                    <span class="lrow__trail">
                      <span class="amount">{amount(statement.total_minor, currency)}</span>
                    </span>
                    <Icon name="chevron" class="lrow__chev" />
                  </button>
                </li>
              {/each}
            </ul>
          </div>
          {#if others.length > FEW && !every}
            <div class="en-more">
              <button class="mo-act" type="button" onclick={() => (every = true)}>
                {tn('cards.more', others.length - FEW)}
              </button>
            </div>
          {/if}
        </section>
      {/if}
    </div>
  </div>

  <Panel {api} {desk} modes={MODES} modal />
  <Sheet
    id="card-closing"
    title={t('cards.move_title')}
    bind:open={() => sheet === 'closing', () => (sheet = null)}
  >
    {#if about}
      <ClosingForm
        {api}
        {desk}
        card={id}
        {currency}
        statement={about}
        onDone={() => (sheet = null)}
      />
    {/if}
  </Sheet>
  <Sheet
    id="card-payment"
    title={t('cards.find_payment')}
    bind:open={() => sheet === 'payment', () => (sheet = null)}
  >
    {#if about}
      <FindPayment {desk} {account} statement={about} onDone={() => (sheet = null)} />
    {/if}
  </Sheet>
  <Sheet
    id="card-split"
    title={t('cards.split_pick')}
    bind:open={() => sheet === 'split', () => (sheet = null)}
  >
    {#if shown}
      <SplitPick
        lines={shown.lines}
        {currency}
        onPick={({ id: purchase, name, booked_on, amount_minor }) => {
          sheet = null;
          desk.startSplit({
            id: purchase,
            account: id,
            name,
            on: booked_on,
            minor: 0 - amount_minor,
            currency,
          });
        }}
      />
    {/if}
  </Sheet>
{:else if desk.loaded}
  <p class="en-foot" role="status">{t('cards.not_found')}</p>
{:else if !desk.error}
  <p class="sr-only" role="status">{t('app.loading')}</p>
{/if}

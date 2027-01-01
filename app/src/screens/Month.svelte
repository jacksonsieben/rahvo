<!--
  The month, the home screen: free now on top, then the cascade it comes from
  (docs/spec/04-month.md). Every line opens what is behind it: beside the
  cascade on a wide screen, in a bottom sheet on a phone.
-->
<script lang="ts">
  import { tick } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import type { Opened } from '../lib/analytics.svelte';
  import type { Api, Carry, Change, MonthItem, MonthTransaction } from '../lib/api/client';
  import type { Connections } from '../lib/connections.svelte';
  import { capital, dayRange, monthName, nextMonth, shortDay } from '../lib/dates';
  import { errorText } from '../lib/errors';
  import { locale, t, tn } from '../lib/i18n/index.svelte';
  import type { LineKey } from '../lib/month/cascade';
  import type { MonthData } from '../lib/month/data.svelte';
  import { lineTitle, subtitle, title } from '../lib/month/text';
  import { skipWords } from '../lib/rhythm';
  import ErrorBanner from '../lib/ui/ErrorBanner.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import Sheet from '../lib/ui/Sheet.svelte';
  import Warnings from './accounts/Warnings.svelte';
  import CarryForm from './month/CarryForm.svelte';
  import CarrySaved from './month/CarrySaved.svelte';
  import Cascade from './month/Cascade.svelte';
  import Effects from './entry/Effects.svelte';
  import Closing from './month/Closing.svelte';
  import Detail from './month/Detail.svelte';
  import Empty from './month/Empty.svelte';
  import Hero from './month/Hero.svelte';
  import Signals from './month/Signals.svelte';
  import StartForm from './month/StartForm.svelte';
  import TransactionList from './month/TransactionList.svelte';
  import Where from './month/Where.svelte';

  let {
    api,
    data,
    banks,
    today,
    questions = 0,
    onOpen,
    onAnalytics,
    onEditItem,
  }: {
    api: Api;
    data: MonthData;
    banks: Connections;
    /** The day it is for the person: "2026-12-18". */
    today: string;
    /** How many wait in Review. */
    questions?: number;
    /** Shows the period holding a day, or the open one. */
    onOpen: (period: string | null) => Promise<void>;
    /** Goes to the analytics of the month on screen, with something open. */
    onAnalytics: (opened: Opened | null) => void;
    /** Goes to the plan, with an item open. */
    onEditItem: (id: string) => void;
  } = $props();

  const month = $derived(data.view?.month ?? null);
  const currency = $derived(data.view?.currency ?? 'EUR');

  const wide = new MediaQuery('(min-width: 1100px)');

  let line = $state<LineKey>('free_now');
  let aside = $state<HTMLElement>();

  /** The sheet on screen; one at a time. */
  let sheet = $state<
    'line' | 'carry' | 'start' | 'move' | 'arrived' | 'link' | 'confirm' | 'salary' | null
  >(null);
  /** The plan item a payment is being linked to. */
  let linking = $state<MonthItem | null>(null);

  /** A change about to be saved, shown with what it does to the month first. */
  interface Asked {
    title: string;
    text: string;
    /** The button that saves it. */
    label: string;
    change: Change;
    /** The envelopes whose spending to show. */
    envelopes: (string | null)[];
    /** Also shows what the plan leaves. */
    plan: boolean;
    send: () => Promise<void>;
    /** The sheet to go back to without saving it. */
    back: typeof sheet;
  }
  let asked = $state.raw<Asked | null>(null);

  function ask(next: Asked) {
    asked = next;
    show('confirm');
  }

  /** Skipping a fixed item this month, or expecting it again. */
  function askSkip(item: MonthItem, skip: boolean) {
    if (!month) return;
    const { start } = month.period;
    const name = monthName(month.period.month);
    const words = skipWords(item, item.name, name);
    const label = item.rhythm?.repeat ? words.label : t('month.skip');
    ask({
      title: skip ? words.title : t('plan.unskip_ask', { name: item.name, month: name }),
      text: skip ? words.text : t('plan.unskip_text', { month: name }),
      label: skip ? label : t('month.unskip'),
      change: { change: skip ? 'skip_plan_item' : 'unskip_plan_item', id: item.id, day: start },
      envelopes: [],
      plan: true,
      send: () =>
        skip ? api.skipPlanItem(today, item.id, start) : api.unskipPlanItem(today, item.id, start),
      back: sheet,
    });
  }

  /** The month whose carry choice was just saved: it says so until it is left. */
  let carrySaved = $state<string | null>(null);
  let savedNote = $state<HTMLElement>();

  $effect(() => {
    if (carrySaved !== null && month?.period.start !== carrySaved) carrySaved = null;
  });

  let busy = $state(false);
  let failed = $state('');

  function show(next: typeof sheet) {
    failed = '';
    sheet = next;
  }

  function select(key: LineKey) {
    line = key;
    if (wide.current) aside?.scrollIntoView({ block: 'nearest' });
    else show('line');
  }

  function openMonth(period: string) {
    show(null);
    line = 'free_now';
    window.scrollTo(0, 0);
    void onOpen(period);
  }

  /** Sends a change, then shows the month as it became; false when it was refused. */
  async function change(
    send: () => Promise<void>,
    period: string | null = month?.period.start ?? null,
  ): Promise<boolean> {
    busy = true;
    failed = '';
    carrySaved = null;
    try {
      await send();
      await onOpen(period);
      // A line's own sheet stays, to show what changed in it.
      if (sheet !== 'line') show(null);
      return true;
    } catch (error) {
      failed = errorText(error);
      return false;
    } finally {
      busy = false;
    }
  }

  async function saveCarry(previous: string, carry: Carry) {
    if (!(await change(() => api.setCarry(today, previous, carry)))) return;
    carrySaved = month?.period.start ?? null;
    await tick();
    // The button that opened the sheet may be gone, or far below the note.
    savedNote?.focus();
  }

  /** A payment of the item being linked, or money back on it: asked first. */
  function link(transaction: MonthTransaction) {
    const item = linking;
    if (!item) return;
    ask({
      title: t('month.link_ask', { name: transaction.name || '—', item: item.name }),
      text: t(transaction.amount_minor > 0 ? 'month.link_back_text' : 'month.link_text'),
      label: t('month.link'),
      change: { change: 'link_plan_item', id: transaction.id, plan_item_id: item.id },
      envelopes: [item.id],
      plan: false,
      send: () => api.linkPlanItem(transaction.id, item.id),
      back: 'link',
    });
  }

  // A new start closes this period: the open one is the one to look at.
  const startOn = (day: string) => change(() => api.setPeriodStart(today, day), null);

  // This month's own start moves: the month to look at is the one now holding it.
  const moveStart = (from: string, day: string) =>
    change(() => api.setPeriodStart(today, day, from), day);
</script>

{#snippet detail(heading: boolean)}
  {#if month}
    <Detail
      {line}
      {month}
      {currency}
      {busy}
      {heading}
      onOpenMonth={openMonth}
      onCarry={() => show('carry')}
      onUnskip={(item) => askSkip(item, false)}
      onClearStart={() => change(() => api.clearPeriodStart(today, month.period.start), null)}
      onMoveStart={() => show('move')}
      onPickSalary={() => show('salary')}
    />
  {/if}
{/snippet}

{#if data.error}
  <div class="stack-sm">
    <ErrorBanner message={errorText(data.error)} />
    <button class="btn btn--secondary" type="button" onclick={() => data.load(api, today)}>
      {t('app.retry')}
    </button>
  </div>
{/if}

{#if month}
  {@const next = monthName(nextMonth(month.period.month))}
  {@const previous = month.previous}

  <div class="mo stack-lg" aria-busy={data.loading}>
    <p class="topbar__sub mo-sub">{subtitle(month).toLocaleUpperCase(locale())}</p>

    <div class="stack-lg">
      {#if failed && !sheet}<ErrorBanner message={failed} />{/if}
      <Warnings {api} connections={banks} />
      {#if month.gaps.length > 0}
        <div class="banner banner--warn" role="note">
          <Icon name="info" />
          <div>
            {#each month.gaps as gap (gap.account + gap.from + gap.to)}
              <b class="d-block">
                {t('month.gap', { days: dayRange(gap.from, gap.to), account: gap.account })}
              </b>
            {/each}
            {t('month.gap_text')}
          </div>
        </div>
      {/if}
      {#if carrySaved === month.period.start && previous}
        <div class="mo-saved" tabindex="-1" bind:this={savedNote}>
          <CarrySaved
            {previous}
            {month}
            {currency}
            onCarry={() => show('carry')}
            onClose={() => (carrySaved = null)}
          />
        </div>
      {/if}
      {#if month.just_closed && previous}
        <Closing
          {previous}
          {month}
          {currency}
          onCarry={() => show('carry')}
          onOpenMonth={openMonth}
        />
      {/if}
      <Signals
        {questions}
        {month}
        {currency}
        {busy}
        onSelect={select}
        onArrived={() => show('arrived')}
        onSetStart={() => show('start')}
        onLink={(item) => {
          linking = item;
          show('link');
        }}
        onSkip={(item) => askSkip(item, true)}
        onEdit={(item) => onEditItem(item.id)}
        onSuggestion={(id, isSalary) =>
          change(() => (isSalary ? api.confirmMainIncome(id) : api.declineMainIncome(id)), null)}
      />
      <Hero {month} {currency} onOpen={() => select('free_now')} />
      <Cascade {month} {currency} selected={wide.current ? line : null} onSelect={select} />
      <Where {api} {month} {today} onOpen={onAnalytics} />
      {#if month.other_currencies > 0}
        <p class="small muted">{tn('month.other_currencies', month.other_currencies)}</p>
      {/if}
    </div>

    <aside class="mo-aside" aria-label={t('month.aside')} bind:this={aside}>
      {#if wide.current}{@render detail(true)}{/if}
    </aside>
  </div>

  <Sheet
    id="month-line"
    class="mo-sheet"
    reading
    bind:open={() => sheet === 'line' && !wide.current, () => show(null)}
  >
    {#snippet header()}
      <p class="overline" id="month-line-title">{title(month)} · {lineTitle(line, month)}</p>
    {/snippet}
    {@render detail(false)}
    {#if failed}<ErrorBanner message={failed} />{/if}
  </Sheet>

  {#if previous}
    <Sheet
      id="month-carry"
      title={t('month.carry_title', { month: monthName(month.period.month) })}
      bind:open={() => sheet === 'carry', () => show(null)}
    >
      <CarryForm
        {previous}
        {month}
        {currency}
        {busy}
        error={failed}
        onSave={(carry) => saveCarry(previous.start, carry)}
      />
    </Sheet>
  {/if}

  <Sheet
    id="month-start"
    title={t('month.start_title', { month: next })}
    bind:open={() => sheet === 'start', () => show(null)}
  >
    <StartForm {month} {today} {busy} error={failed} onSave={startOn} />
  </Sheet>

  <Sheet
    id="month-move"
    title={t('month.move_title', { month: title(month) })}
    bind:open={() => sheet === 'move', () => show(null)}
  >
    {#key month.period.start}
      <StartForm
        {month}
        {today}
        {busy}
        error={failed}
        move
        onSave={(day) => moveStart(month.period.start, day)}
      />
    {/key}
  </Sheet>

  <Sheet
    id="month-arrived"
    title={t('month.arrived_title')}
    bind:open={() => sheet === 'arrived', () => show(null)}
  >
    {@const credits = month.income.filter((credit) => credit.booked_on > month.period.start)}
    {#if credits.length > 0}
      <p class="small muted">{t('month.arrived_text', { next: capital(next) })}</p>
      <div class="mo-pick">
        <TransactionList
          transactions={credits}
          {currency}
          disabled={busy}
          onPick={(credit) => startOn(credit.booked_on)}
        />
      </div>
    {:else}
      <p>{t('month.arrived_none', { day: shortDay(month.period.start), next })}</p>
      <button class="btn btn--block" type="button" onclick={() => show('start')}>
        {t('month.start_title', { month: next })}
      </button>
    {/if}
    {#if failed}<ErrorBanner message={failed} />{/if}
  </Sheet>

  <Sheet
    id="month-link"
    title={t('month.link_title', { name: linking?.name ?? '' })}
    bind:open={() => sheet === 'link', () => show(null)}
  >
    {@const back = month.income.filter((credit) => !credit.main_income)}
    {#if month.unplanned.length > 0}
      <p class="small muted">{t('month.link_text')}</p>
      <div class="mo-pick">
        <TransactionList
          transactions={month.unplanned}
          {currency}
          disabled={busy}
          onPick={(expense) => link(expense)}
        />
      </div>
    {:else}
      <p>{t('month.link_none')}</p>
    {/if}
    {#if back.length > 0}
      <p class="small muted">{t('month.link_back_text')}</p>
      <div class="mo-pick">
        <TransactionList
          transactions={back}
          {currency}
          disabled={busy}
          onPick={(credit) => link(credit)}
        />
      </div>
    {/if}
    {#if failed}<ErrorBanner message={failed} />{/if}
  </Sheet>

  <Sheet
    id="month-salary"
    title={t('month.salary_title')}
    bind:open={() => sheet === 'salary', () => show(null)}
  >
    <p class="small muted">{t('month.salary_text')}</p>
    <div class="mo-pick">
      <TransactionList
        transactions={month.income.filter((credit) => !credit.main_income)}
        {currency}
        disabled={busy}
        suggested={month.signals.suggestion?.transaction_id ?? null}
        onPick={(credit) => change(() => api.confirmMainIncome(credit.id), null)}
      />
    </div>
    {#if failed}<ErrorBanner message={failed} />{/if}
  </Sheet>

  <Sheet
    id="month-confirm"
    title={asked?.title ?? ''}
    bind:open={() => sheet === 'confirm', () => show(null)}
  >
    {#if asked}
      {@const now = asked}
      <p class="small muted">{now.text}</p>
      <Effects {api} change={now.change} {today} envelopes={now.envelopes} plan={now.plan} />
      {#if failed}<ErrorBanner message={failed} />{/if}
      <div class="en-acts__row">
        <button
          class="btn btn--secondary"
          type="button"
          disabled={busy}
          onclick={() => show(now.back === 'line' && wide.current ? null : now.back)}
        >
          {t('entry.back')}
        </button>
        <button class="btn" type="button" disabled={busy} onclick={() => change(now.send)}>
          {now.label}
        </button>
      </div>
    {/if}
  </Sheet>
{:else if data.view}
  <Warnings {api} connections={banks} />
  <Empty today={new Date(`${today}T00:00:00`)} />
{:else if data.loading}
  <p class="sr-only" role="status">{t('month.loading')}</p>
{/if}

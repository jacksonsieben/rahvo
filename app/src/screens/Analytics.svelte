<!--
  Where the money went (docs/spec/06-analytics.md), in a period or in several
  added up: the four lines and every category; whether it is changing; and where
  the period and its year will land. Each figure opens what is behind it, over
  the other column on a wide screen.
-->
<script lang="ts">
  import { untrack } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import {
    isOpen,
    isRange,
    periodLine,
    type AnalyticsData,
    type Choice,
    type Opened,
  } from '../lib/analytics.svelte';
  import type { Api, PeriodRef } from '../lib/api/client';
  import { capital, monthName } from '../lib/dates';
  import type { Desk } from '../lib/entry/desk.svelte';
  import { locale, t, tn } from '../lib/i18n/index.svelte';
  import { money } from '../lib/money';
  import { mark } from '../lib/month/cascade';
  import { amount } from '../lib/month/text';
  import { navigate } from '../lib/router.svelte';
  import Amount from '../lib/ui/Amount.svelte';
  import EmptyState from '../lib/ui/EmptyState.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import Svg from '../lib/ui/Svg.svelte';
  import CategoryDetail from './analytics/CategoryDetail.svelte';
  import CategoryRow from './analytics/CategoryRow.svelte';
  import Coming from './analytics/Coming.svelte';
  import Compare from './analytics/Compare.svelte';
  import Headline from './analytics/Headline.svelte';
  import LineDetail from './analytics/LineDetail.svelte';
  import MethodDetail from './analytics/MethodDetail.svelte';
  import Panel from './analytics/Panel.svelte';
  import Picker from './analytics/Picker.svelte';
  import Projected from './analytics/Projected.svelte';
  import Table from './analytics/Table.svelte';
  import Trend from './analytics/Trend.svelte';
  import Year from './analytics/Year.svelte';
  import YearTeaser from './analytics/YearTeaser.svelte';
  import Failed from './entry/Failed.svelte';
  import EntryPanel from './entry/Panel.svelte';

  let {
    api,
    data,
    desk,
    today,
    start = null,
    onRetry,
  }: {
    api: Api;
    data: AnalyticsData;
    desk: Desk;
    /** The day it is for the person: "2026-12-18". */
    today: string;
    /** What to open first. */
    start?: Opened | null;
    onRetry: () => void;
  } = $props();

  /** The table is too wide for a phone, which has the trend. */
  const wide = new MediaQuery('(min-width: 1100px)');

  const spending = $derived(data.view?.spending ?? null);
  const currency = $derived(data.view?.currency ?? 'EUR');
  /** Those that count here: what moves inside an investment account never does. */
  const accounts = $derived(
    desk.accounts.filter(({ tracked, investment }) => tracked && investment === null),
  );

  // svelte-ignore state_referenced_locally
  let opened = $state.raw<Opened | null>(start);
  let left = $state<HTMLElement>();
  let right = $state<HTMLElement>();

  /** The category the panel is about, in the period on screen. */
  const category = $derived.by(() => {
    const now = opened;
    if (now?.what !== 'category') return undefined;
    return spending?.categories.find((one) => one.category === now.category);
  });

  async function show(choice: Choice, chosen = data.accounts, then: Opened | null = null) {
    opened = null;
    data.from = 'from' in choice ? choice.from : null;
    data.range = 'range' in choice ? choice.range : null;
    data.accounts = chosen;
    await data.load(api, today);
    // Unless something else was opened meanwhile.
    if (then && !opened) opened = then;
  }

  function goTo(start: string, then: Opened | null = null) {
    const from = start === spending?.periods[0]?.start ? null : start;
    void show({ from }, data.accounts, then);
  }

  function step(to: PeriodRef | null) {
    if (to) goTo(to.start);
  }

  const pick = () => (opened = { what: 'picker' });
  const close = () => (opened = null);

  /* ------------------------------------------------------- categorising */

  /** The category picker works on the transactions the desk knows. */
  const known = $derived(
    new Set([...desk.transactions, ...desk.uncategorised].map(({ id }) => id)),
  );

  // The picker ends on the transaction itself: here, that is this panel again.
  $effect(() => {
    if (desk.mode === 'tx') untrack(() => desk.shut());
  });

  // A category given, or taken back from the toast, changes the figures.
  let saving = false;
  $effect(() => {
    const { busy } = desk;
    if (saving && !busy) untrack(() => void data.load(api, today));
    saving = busy;
  });
</script>

{#if data.error}<Failed error={data.error} {onRetry} />{/if}

{#if spending}
  {@const { previous, next, left_out } = spending}
  {@const open = isOpen(spending)}
  {@const several = isRange(spending)}
  {@const isYear = several && data.range === 'year'}
  {@const month = capital(monthName(spending.period.month))}
  {@const { trends, projection } = data}

  <div class="an stack-lg" aria-busy={data.loading}>
    <p class="topbar__sub mo-sub">
      {(isYear
        ? t('analytics.year_line', { year: spending.period.month.slice(0, 4) })
        : periodLine(spending)
      ).toLocaleUpperCase(locale())}
    </p>

    <div class="an-bar">
      {#if !several}
        <span class="an-step">
          <button
            class="icon-btn"
            type="button"
            disabled={!previous}
            aria-label={previous
              ? t('analytics.previous', { month: monthName(previous.month) })
              : t('analytics.no_previous')}
            onclick={() => step(previous)}
          >
            <Icon name="back" />
          </button>
          <b class="an-step__name">{month}</b>
          <button
            class="icon-btn"
            type="button"
            disabled={!next}
            aria-label={next
              ? t('analytics.next', { month: monthName(next.month) })
              : t('analytics.no_next')}
            onclick={() => step(next)}
          >
            <Icon name="forward" />
          </button>
        </span>
      {/if}
      <button type="button" class="an-pick" onclick={pick}>
        {data.range && several
          ? t(`analytics.${data.range}`)
          : open
            ? t('analytics.this_period')
            : month} ▾
      </button>
      <button type="button" class="an-pick" onclick={pick}>
        {data.accounts.length > 0
          ? t('analytics.some_accounts', { count: data.accounts.length, total: accounts.length })
          : t('analytics.all_accounts')} ▾
      </button>
    </div>

    {#if isYear && trends}
      <Year
        {spending}
        {trends}
        {projection}
        {currency}
        onOpen={(line) => (opened = { what: line })}
      />
    {/if}

    <div class="an-cols">
      <div class="stack-lg" bind:this={left}>
        {#if !isYear}
          <Headline {spending} {currency} onOpen={(line) => (opened = { what: line })} />
        {/if}
        <section aria-labelledby="analytics-where">
          <div class="section-title">
            <h2 id="analytics-where">{t('analytics.where')}</h2>
            <span class="caption">{t('analytics.where_hint')}</span>
          </div>
          <div class="card card--flush">
            <ol class="an-cats">
              {#each spending.categories as one (one.category)}
                <CategoryRow
                  category={one}
                  {spending}
                  {currency}
                  current={category === one}
                  onOpen={() => (opened = { what: 'category', category: one.category })}
                />
              {/each}
            </ol>
            <p class="cz__key">{t('analytics.key')}</p>
          </div>
        </section>
      </div>

      <div class="stack-lg" bind:this={right}>
        {#if trends}
          <section aria-labelledby="analytics-trend">
            <div class="section-title">
              <h2 id="analytics-trend">
                {t(isYear ? 'analytics.year_periods' : 'analytics.trend')}
              </h2>
              <span class="caption">{t('analytics.trend_hint')}</span>
            </div>
            <div class="card">
              <Trend
                {trends}
                {projection}
                selected={several ? null : spending.period.start}
                onPick={(start) => goTo(start)}
              />
              {#if !several}<Compare {spending} {currency} />{/if}
            </div>
          </section>
        {/if}
        {#if !several}
          <section class="an-land" aria-labelledby="analytics-landed">
            <div class="section-title">
              <h2 id="analytics-landed">
                {t(open ? 'analytics.projection' : 'analytics.landed')}
              </h2>
              {#if open}<span class="caption">{t('analytics.estimate')}</span>{/if}
            </div>
            {#if !open}
              <div class="card">
                <p class="overline">{t('analytics.month_closed', { month })}</p>
                <p class="mo-detail__fig amount" class:amount--bad={spending.left_minor < 0}>
                  <Amount value={money(spending.left_minor, currency)} />
                </p>
                <p class="small muted">{t('analytics.landed_text')}</p>
              </div>
            {:else if projection}
              <Projected {projection} {currency} onMethod={() => (opened = { what: 'method' })} />
            {:else}
              <p class="card small muted">{t('analytics.projection_accounts')}</p>
            {/if}
            {#if projection}
              <YearTeaser
                year={projection.year}
                {currency}
                onOpen={() => show({ range: 'year' })}
              />
            {/if}
          </section>
        {/if}
        {#if (isYear || (open && !several)) && data.accounts.length === 0 && desk.outlook}
          <Coming outlook={desk.outlook} {currency} />
        {/if}
        {#if left_out.length > 0}
          <button type="button" class="an-out" onclick={() => (opened = { what: 'left_out' })}>
            <Svg svg={mark('ring', 'var(--ink-3)')} />
            <span>
              {#each left_out as other (other.currency)}
                <span class="d-block">
                  {tn('analytics.left_out_line', other.transactions.length, {
                    currency: other.currency,
                    amount: amount(other.amount_minor, other.currency),
                  })}
                </span>
              {/each}
            </span>
            <Icon name="forward" />
          </button>
        {/if}
      </div>
    </div>
    {#if trends && !isYear && wide.current}
      <Table {trends} onOpen={(start, category) => goTo(start, { what: 'category', category })} />
    {/if}
  </div>

  {#key opened}
    {#if opened && (opened.what !== 'category' || category)}
      <Panel
        over={opened.what === 'left_out' || opened.what === 'method' ? left : right}
        label="analytics-panel"
        paused={desk.mode !== null}
        onClose={close}
      >
        {#if category}
          <CategoryDetail
            {category}
            {spending}
            {currency}
            canCategorise={({ id }) => known.has(id)}
            onCategorise={({ id }) => desk.show('pick-category', id)}
          />
        {:else if opened.what === 'picker'}
          <Picker
            {spending}
            {accounts}
            range={several ? data.range : null}
            chosen={data.accounts}
            onShow={(choice, chosen) => void show(choice, chosen)}
            onCancel={close}
          />
        {:else if opened.what === 'method'}
          {#if projection?.close}
            <MethodDetail {projection} close={projection.close} {currency} />
          {/if}
        {:else if opened.what !== 'category'}
          <LineDetail line={opened.what} {spending} {currency} />
        {/if}
      </Panel>
    {/if}
  {/key}
  <EntryPanel {api} {desk} modes={['pick-category', 'offer-category']} modal />
{:else if data.view}
  <section class="card lattice">
    <EmptyState art="list" title={t('analytics.empty')} text={t('analytics.empty_text')}>
      {#snippet actions()}
        <a class="btn" href="/accounts" onclick={(e) => navigate(e, '/accounts')}>
          {t('month.connect')}
        </a>
      {/snippet}
    </EmptyState>
  </section>
{:else if data.loading}
  <p class="sr-only" role="status">{t('analytics.loading')}</p>
{/if}

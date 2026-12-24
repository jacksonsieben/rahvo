<!--
  A category in the period: its sub-categories, who it went to, the periods
  before and its transactions. Without a category, the transactions to give one.
-->
<script lang="ts">
  import {
    BAR_ROWS,
    categoryName,
    isOpen,
    percent,
    recentBars,
    shareCells,
  } from '../../lib/analytics.svelte';
  import type { CategorySpending, MonthTransaction, Spending } from '../../lib/api/client';
  import { capital, monthName } from '../../lib/dates';
  import { TINT } from '../../lib/dm';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { money } from '../../lib/money';
  import { amount } from '../../lib/month/text';
  import Amount from '../../lib/ui/Amount.svelte';
  import Svg from '../../lib/ui/Svg.svelte';
  import TransactionList from '../month/TransactionList.svelte';

  let {
    category,
    spending,
    currency,
    canCategorise,
    onCategorise,
  }: {
    category: CategorySpending;
    spending: Spending;
    currency: string;
    canCategorise: (transaction: MonthTransaction) => boolean;
    onCategorise: (transaction: MonthTransaction) => void;
  } = $props();

  const open = $derived(isOpen(spending));
  const month = $derived(capital(monthName(spending.period.month)));

  const why = $derived.by(() => {
    const share = t('analytics.of_spending', {
      share: percent(category.spent_minor, spending.spent_minor),
    });
    if (category.usual_minor === null) return `${share} · ${t('analytics.no_usual_yet')}`;
    const usual = { amount: amount(category.usual_minor, currency) };
    const compared = open
      ? t('analytics.usually_by_day', { ...usual, day: spending.period.day ?? 0 })
      : t('analytics.usually_period', usual);
    return `${share} · ${compared}`;
  });

  const bars = $derived(recentBars(category, spending.recent, currency));
  const newest = $derived([...category.transactions].reverse());
</script>

{#snippet spent(minor: number)}
  <Amount value={money(0 - minor, currency)} />
{/snippet}

{#snippet categorise(transaction: MonthTransaction)}
  {#if canCategorise(transaction)}
    <button type="button" class="mo-act" onclick={() => onCategorise(transaction)}>
      {t('analytics.categorise')}<span class="sr-only">: {transaction.name}</span>
    </button>
  {/if}
{/snippet}

<p class="overline">{open ? t('analytics.month_so_far', { month }) : month}</p>
<h2 class="an-d__h" id="analytics-panel">
  {categoryName(category)}
  {#if category.above_usual}
    <span class="chip chip--warn">{t('analytics.above_usual')}</span>
  {/if}
</h2>
<p class="mo-detail__fig amount">{@render spent(category.spent_minor)}</p>
<p class="mo-detail__why">{why}</p>

{#if category.category === null}
  <p class="mo-detail__why">{t('analytics.none_text')}</p>
  {#if newest.length > 0}
    <TransactionList transactions={newest} {currency} after={categorise} />
  {/if}
{:else}
  {#if category.parts.length > 0}
    <p class="overline an-ov">{t('analytics.sub_categories')}</p>
    <ul class="list">
      {#each category.parts as part (part.category)}
        <li class="lrow">
          <span class="lrow__body">
            <span class="lrow__title d-block">
              {part.own ? t('analytics.itself', { name: part.name }) : part.name}
            </span>
            <Svg svg={shareCells(part.spent_minor, category.spent_minor, 20)} />
          </span>
          <span class="lrow__trail an-trail">
            <span class="amount">{@render spent(part.spent_minor)}</span>
            <span class="caption">{percent(part.spent_minor, category.spent_minor)}</span>
          </span>
        </li>
      {/each}
    </ul>
  {/if}

  {#if category.counterparties.length > 0}
    <p class="overline an-ov">{t('analytics.where_top')}</p>
    <ul class="list">
      {#each category.counterparties as party (party.name)}
        <li class="lrow">
          <span class="lrow__body">
            <span class="lrow__title d-block">{party.name || '—'}</span>
          </span>
          <span class="lrow__trail amount">{@render spent(party.amount_minor)}</span>
        </li>
      {/each}
      {#if category.others_minor !== null}
        <li class="lrow">
          <span class="lrow__body">
            <span class="lrow__title d-block muted">{t('analytics.others')}</span>
          </span>
          <span class="lrow__trail amount">{@render spent(category.others_minor)}</span>
        </li>
      {/if}
    </ul>
  {/if}

  <p class="overline an-ov">{t('analytics.last_periods')}</p>
  <svg
    class="an-series"
    viewBox="-0.6 -1.4 {bars.length * 2 + 0.2} {BAR_ROWS + 2.6}"
    style:max-width="{bars.length * 44}px"
    role="img"
    aria-label={bars.map(({ name }) => name).join(', ')}
  >
    {#each bars as bar, i (i)}
      <rect
        x={i * 2}
        y={BAR_ROWS - bar.height}
        width="1"
        height={bar.height}
        fill={TINT.triangle}
        fill-opacity={bar.partial ? 0.45 : 1}
      />
      <text x={i * 2 + 0.5} y={BAR_ROWS + 0.95} text-anchor="middle">
        {bar.label}{bar.partial ? '*' : ''}
      </text>
      <text x={i * 2 + 0.5} y={BAR_ROWS - bar.height - 0.3} text-anchor="middle">{bar.value}</text>
    {/each}
    <line x1="-0.4" x2={bars.length * 2 - 0.6} y1={BAR_ROWS} y2={BAR_ROWS} />
  </svg>
  {#if bars.some(({ partial }) => partial)}
    <p class="cz__key">{t('analytics.partial_key')}</p>
  {/if}

  <p class="overline an-ov">{tn('analytics.transactions', category.transactions.length)}</p>
  <TransactionList transactions={newest} {currency} />
{/if}

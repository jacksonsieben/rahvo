<!--
  What was spent in each of the last periods, one bar each: the open one solid
  so far and pale up to its projection, the usual dashed across them.
-->
<script lang="ts">
  import { MediaQuery } from 'svelte/reactivity';
  import { shortMoney, trendBars } from '../../lib/analytics.svelte';
  import type { Projection, TrendsView } from '../../lib/api/client';
  import { capital, monthName } from '../../lib/dates';
  import { TINT } from '../../lib/dm';
  import { t } from '../../lib/i18n/index.svelte';

  let {
    trends,
    projection,
    selected = null,
    onPick,
  }: {
    trends: TrendsView;
    projection: Projection | null;
    /** The start of the period on screen. */
    selected?: string | null;
    onPick: (start: string) => void;
  } = $props();

  /** Height of the tallest bar, in pixels. */
  const PLOT = 150;

  const wide = new MediaQuery('(min-width: 1100px)');
  const drawn = $derived(trendBars(trends, projection, wide.current ? 12 : 6));

  const key = $derived.by(() => {
    const parts = [t('analytics.spent_per_period')];
    if (projection?.close) {
      const month = capital(monthName(projection.period.month));
      parts.push(t('analytics.key_close', { month }));
    }
    if (trends.usual_minor === null) {
      parts.push(t('analytics.key_no_usual'));
    } else {
      const usual = shortMoney(trends.usual_minor, trends.currency);
      parts.push([t('analytics.key_usual'), usual].filter(Boolean).join(', '));
    }
    if (drawn.bars.some(({ partial }) => partial)) parts.push(t('analytics.key_partial'));
    return parts.join(' · ');
  });
</script>

<div class="an-trend" role="group" aria-label={t('analytics.spent_per_period')}>
  {#each drawn.bars as bar (bar.start)}
    <button
      type="button"
      class="an-col"
      aria-label={bar.name}
      title={bar.name}
      aria-current={bar.start === selected ? 'true' : undefined}
      onclick={() => onPick(bar.start)}
    >
      <span class="an-col__val">{bar.value}</span>
      <span
        class="an-col__bar an-col__bar--still"
        style:height="{bar.still * PLOT}px"
        style:background={TINT.triangle}
      ></span>
      <span
        class="an-col__bar"
        class:an-col__bar--partial={bar.partial}
        style:height="{bar.height * PLOT}px"
        style:background={TINT.triangle}
      ></span>
      <span class="an-col__name">{bar.label}{bar.partial ? '*' : ''}</span>
    </button>
  {/each}
  {#if drawn.usual !== null}
    <span class="an-usual" style:--at="{drawn.usual * PLOT}px"></span>
  {/if}
</div>
<p class="an-key">{key}</p>

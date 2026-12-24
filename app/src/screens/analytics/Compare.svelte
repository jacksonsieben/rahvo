<!-- The categories well above their usual, and those below it. -->
<script lang="ts">
  import { categoryName, isOpen } from '../../lib/analytics.svelte';
  import type { CategorySpending, Spending } from '../../lib/api/client';
  import { TINT } from '../../lib/dm';
  import { locale, t } from '../../lib/i18n/index.svelte';
  import { mark } from '../../lib/month/cascade';
  import { amount } from '../../lib/month/text';
  import Svg from '../../lib/ui/Svg.svelte';

  let { spending, currency }: { spending: Spending; currency: string } = $props();

  const above = $derived(spending.categories.filter((one) => one.above_usual));
  const below = $derived(spending.categories.filter((one) => one.below_usual));

  function text(category: CategorySpending): string {
    return t(isOpen(spending) ? 'analytics.compare_open' : 'analytics.compare_closed', {
      amount: amount(category.spent_minor, currency),
      usual: amount(category.usual_minor ?? 0, currency),
    });
  }

  /** "+106%"; a dash when it is usually nothing. */
  function change({ spent_minor, usual_minor }: CategorySpending): string {
    if (!usual_minor || usual_minor < 0) return '—';
    return new Intl.NumberFormat(locale(), { style: 'percent', signDisplay: 'exceptZero' })
      .format(spent_minor / usual_minor - 1)
      .replace('-', '−');
  }
</script>

{#snippet list(categories: CategorySpending[], lead: string)}
  <ul class="list">
    {#each categories as category (category.category)}
      <li class="lrow">
        <span class="an-cmp"><Svg svg={lead} /></span>
        <span class="lrow__body">
          <span class="lrow__title d-block">{categoryName(category)}</span>
          <span class="lrow__meta d-block">{text(category)}</span>
        </span>
        <span class="lrow__trail amount">{change(category)}</span>
      </li>
    {/each}
  </ul>
{/snippet}

{#if spending.usual_minor === null}
  <p class="an-note">
    {t('analytics.no_usual_text')}
    <b>{t('analytics.more_to_go', { count: spending.usual_needs })}</b>.
  </p>
{:else}
  {#if above.length > 0}
    <p class="overline an-ov">{t('analytics.above')}</p>
    {@render list(above, mark('half', TINT.half))}
  {:else}
    <p class="an-note">{t('analytics.none_above')}</p>
  {/if}
  {#if below.length > 0}
    <p class="overline an-ov">{t('analytics.below')}</p>
    {@render list(below, mark('triangle', 'var(--ink-3)'))}
  {/if}
{/if}

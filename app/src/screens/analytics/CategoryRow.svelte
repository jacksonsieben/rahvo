<!-- One category in a list, largest first: a button to what is in it. -->
<script lang="ts">
  import { categoryMeta, categoryName, shareCells, spentText } from '../../lib/analytics.svelte';
  import type { CategorySpending, Spending } from '../../lib/api/client';
  import { TINT } from '../../lib/dm';
  import { t } from '../../lib/i18n/index.svelte';
  import { mark } from '../../lib/month/cascade';
  import Icon from '../../lib/ui/Icon.svelte';
  import Svg from '../../lib/ui/Svg.svelte';

  let {
    category,
    spending,
    currency,
    current = false,
    onOpen,
  }: {
    category: CategorySpending;
    spending: Spending;
    currency: string;
    /** Its panel is open. */
    current?: boolean;
    onOpen: () => void;
  } = $props();

  const lead = $derived.by(() => {
    if (category.category === null) return mark('ring', 'var(--ink-2)');
    return category.above_usual ? mark('half', TINT.half) : mark('triangle', TINT.triangle);
  });
</script>

<li>
  <button type="button" class="an-cat" aria-current={current ? 'true' : undefined} onclick={onOpen}>
    <span class="an-cat__lead"><Svg svg={lead} /></span>
    <span class="an-cat__body">
      <span class="an-cat__name">
        {categoryName(category)}
        {#if category.above_usual}
          <span class="chip chip--warn">{t('analytics.above_usual')}</span>
        {/if}
      </span>
      <span class="an-cat__meta">{categoryMeta(category, spending, currency)}</span>
    </span>
    <span class="an-cat__val amount">{spentText(category.spent_minor, currency)}</span>
    <span class="cz__chev" aria-hidden="true"><Icon name="forward" /></span>
    <span class="an-cat__bar">
      <Svg svg={shareCells(category.spent_minor, spending.spent_minor, 40)} />
    </span>
  </button>
</li>

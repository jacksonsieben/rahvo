<!--
  Where the month's money went: its three largest categories, the rest, and the
  way into analytics.
-->
<script lang="ts">
  import { isOpen, percent, spentText, type Opened } from '../../lib/analytics.svelte';
  import type { Api, Month, SpendingView } from '../../lib/api/client';
  import { locale, t, tn } from '../../lib/i18n/index.svelte';
  import { mark } from '../../lib/month/cascade';
  import { amount } from '../../lib/month/text';
  import Icon from '../../lib/ui/Icon.svelte';
  import Svg from '../../lib/ui/Svg.svelte';
  import CategoryRow from '../analytics/CategoryRow.svelte';

  let {
    api,
    month,
    today,
    onOpen,
  }: {
    api: Api;
    month: Month;
    today: string;
    /** Goes to the analytics of this month, with something open. */
    onOpen: (opened: Opened | null) => void;
  } = $props();

  /** How many categories have a line of their own. */
  const SHOWN = 3;

  let view = $state.raw<SpendingView | null>(null);

  // Every time the month is loaded: what changed it changes this too.
  $effect(() => {
    let current = true;
    api.spending(today, locale(), month.period.start).then(
      (found) => {
        if (current) view = found;
      },
      () => {
        // The month stands without this, and says itself when nothing answers.
        if (current) view = null;
      },
    );
    return () => (current = false);
  });

  const spending = $derived(
    view?.spending?.period.start === month.period.start ? view.spending : null,
  );
  const currency = $derived(view?.currency ?? 'EUR');
  const some = $derived(spending?.categories.some((one) => one.transactions.length > 0));
  const rest = $derived(spending?.categories.slice(SHOWN) ?? []);
  const restMinor = $derived(rest.reduce((sum, one) => sum + one.spent_minor, 0));
</script>

{#if spending && some}
  <section aria-labelledby="month-where">
    <div class="section-title">
      <h2 id="month-where">{t('analytics.where')}</h2>
      <span class="caption">
        {t(isOpen(spending) ? 'analytics.spent_so_far' : 'analytics.spent')}
        {amount(spending.spent_minor, currency)}
      </span>
    </div>
    <div class="card card--flush">
      <ol class="an-cats an-cats--mini">
        {#each spending.categories.slice(0, SHOWN) as category (category.category)}
          <CategoryRow
            {category}
            {spending}
            {currency}
            onOpen={() => onOpen({ what: 'category', category: category.category })}
          />
        {/each}
        {#if rest.length > 0}
          <li>
            <button type="button" class="an-cat an-cat--rest" onclick={() => onOpen(null)}>
              <span class="an-cat__lead"><Svg svg={mark('circle', 'var(--ink-3)')} /></span>
              <span class="an-cat__body">
                <span class="an-cat__name">{t('analytics.rest')}</span>
                <span class="an-cat__meta">
                  {tn('analytics.categories', rest.length)} ·
                  {percent(restMinor, spending.spent_minor)}
                </span>
              </span>
              <span class="an-cat__val amount">{spentText(restMinor, currency)}</span>
              <span class="cz__chev" aria-hidden="true"><Icon name="forward" /></span>
            </button>
          </li>
        {/if}
      </ol>
      <button type="button" class="an-more" onclick={() => onOpen(null)}>
        {t('analytics.all_of_it')}
        <Icon name="forward" />
      </button>
    </div>
  </section>
{/if}

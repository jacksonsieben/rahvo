<!--
  What the open month spent outside the plan, by top-level category: each opens
  its transactions. Reached from the month's "Unplanned so far".
-->
<script lang="ts">
  import type { Category } from '../lib/api/client';
  import { markOf } from '../lib/categories';
  import type { Desk } from '../lib/entry/desk.svelte';
  import { t, tn } from '../lib/i18n/index.svelte';
  import { money } from '../lib/money';
  import { mark } from '../lib/month/cascade';
  import { amount, subtitle } from '../lib/month/text';
  import Amount from '../lib/ui/Amount.svelte';
  import Svg from '../lib/ui/Svg.svelte';
  import Failed from './entry/Failed.svelte';

  let {
    desk,
    error,
    onRetry,
    onSee,
  }: {
    desk: Desk;
    error: unknown;
    onRetry: () => void;
    /** Shows the transactions of a category, or of 'none'. */
    onSee: (category: string) => void;
  } = $props();

  const month = $derived(desk.open);

  interface Bucket {
    /** Undefined for what has none. */
    category: Category | undefined;
    count: number;
    total: number;
  }

  const buckets = $derived.by(() => {
    const found: Bucket[] = [];
    for (const tx of month?.unplanned ?? []) {
      const own = desk.categoryOf(tx.category);
      const category = desk.categoryOf(own?.parent ?? null) ?? own;
      let bucket = found.find((one) => one.category?.id === category?.id);
      if (!bucket) {
        bucket = { category, count: 0, total: 0 };
        found.push(bucket);
      }
      bucket.count += 1;
      bucket.total += tx.amount_minor;
    }
    // The most spent first; what has no category closes the list.
    return found.sort((a, b) => Number(!a.category) - Number(!b.category) || a.total - b.total);
  });
</script>

{#if error}<Failed {error} {onRetry} />{/if}

{#if month && desk.loaded}
  <div class="mo stack-lg">
    <p class="topbar__sub mo-sub">{subtitle(month)}</p>
    <section class="card">
      <p class="overline">{t('month.line_unplanned')}</p>
      <p class="mo-detail__fig amount">
        <Amount value={money(0 - month.cascade.unplanned_minor, desk.currency)} />
      </p>
      <p class="mo-detail__why">{t('unplanned.text')}</p>
    </section>
    {#if buckets.length > 0}
      <section>
        <div class="section-title"><h2>{t('unplanned.by_category')}</h2></div>
        <div class="card card--flush">
          <ul class="list">
            {#each buckets as { category, count, total } (category?.id ?? 'none')}
              <li>
                <button
                  type="button"
                  class="lrow en-row"
                  onclick={() => onSee(category?.id ?? 'none')}
                >
                  <span class="lrow__lead">
                    <Svg svg={category ? markOf(category) : mark('ring', 'var(--ink-3)')} />
                  </span>
                  <span class="lrow__body">
                    <span class="lrow__title d-block">{category?.name ?? t('category.none')}</span>
                    <span class="lrow__meta d-block">{tn('unplanned.payments', count)}</span>
                  </span>
                  <span class="lrow__trail">
                    <span class="amount">{amount(total, desk.currency)}</span>
                  </span>
                </button>
              </li>
            {/each}
          </ul>
        </div>
      </section>
    {:else}
      <p class="en-foot">{t('unplanned.nothing')}</p>
    {/if}
  </div>
{:else if desk.ready && !error}
  <p class="en-foot" role="status">{t('unplanned.nothing')}</p>
{:else if !error}
  <p class="sr-only" role="status">{t('app.loading')}</p>
{/if}

<!-- Every category in each of the last periods; a cell opens it there. -->
<script lang="ts">
  import { categoryName, roundMoney } from '../../lib/analytics.svelte';
  import type { TrendsView } from '../../lib/api/client';
  import { capital, monthName, shortMonth } from '../../lib/dates';
  import { t } from '../../lib/i18n/index.svelte';
  import { amount } from '../../lib/month/text';

  let {
    trends,
    onOpen,
  }: { trends: TrendsView; onOpen: (start: string, category: string | null) => void } = $props();

  const { currency, periods, categories } = $derived(trends);
</script>

<section class="an-table" aria-labelledby="analytics-table">
  <div class="section-title">
    <h2 id="analytics-table">{t('analytics.table')}</h2>
    <span class="caption">{t('analytics.table_hint')}</span>
  </div>
  <div class="card card--flush an-tab-wrap">
    <table class="an-tab">
      <thead>
        <tr>
          <td></td>
          {#each periods as period (period.start)}
            <th scope="col">
              {shortMonth(period.month)}{period.partial ? '*' : ''}
              {#if period.open}<span class="an-tab__so">{t('analytics.so_far')}</span>{/if}
            </th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each categories as category (category.category)}
          <tr>
            <th scope="row">{categoryName(category)}</th>
            {#each periods as period, i (period.start)}
              {@const found = category.periods[i]}
              <td class:is-hot={found?.above_usual} class:is-open={period.open}>
                {#if found && found.spent_minor !== 0}
                  <button
                    type="button"
                    class="an-cell"
                    aria-label={t('analytics.table_cell', {
                      category: categoryName(category),
                      month: capital(monthName(period.month)),
                      amount: amount(found.spent_minor, currency),
                    })}
                    onclick={() => onOpen(period.start, category.category)}
                  >
                    {roundMoney(found.spent_minor, currency)}
                  </button>
                {:else}
                  —
                {/if}
              </td>
            {/each}
          </tr>
        {/each}
        <tr class="is-total">
          <th scope="row">{t('analytics.spent')}</th>
          {#each periods as period (period.start)}
            <td>{roundMoney(period.lines.spent_minor, currency)}</td>
          {/each}
        </tr>
      </tbody>
    </table>
  </div>
  <p class="an-key">{t('analytics.table_key')}</p>
</section>

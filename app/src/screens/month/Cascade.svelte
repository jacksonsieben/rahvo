<!--
  The month line by line. Each line is a button that opens what is behind it;
  its cells start where the line above leaves off, so the column reads as one
  waterfall.
-->
<script lang="ts">
  import type { Month } from '../../lib/api/client';
  import { t } from '../../lib/i18n/index.svelte';
  import { minorPerUnit, money } from '../../lib/money';
  import { LINES, lineValue, waterfall, type LineKey } from '../../lib/month/cascade';
  import { amount, HIDDEN, lineMeta, lineTitle, title } from '../../lib/month/text';
  import { prefs } from '../../lib/prefs.svelte';
  import Icon from '../../lib/ui/Icon.svelte';
  import Svg from '../../lib/ui/Svg.svelte';

  let {
    month,
    currency,
    selected,
    onSelect,
  }: {
    month: Month;
    currency: string;
    /** The line whose detail stays on screen beside the cascade. */
    selected: LineKey | null;
    onSelect: (key: LineKey) => void;
  } = $props();

  const drawn = $derived(waterfall(month.cascade, minorPerUnit(currency)));
  const unit = $derived(
    prefs.hideAmounts ? HIDDEN : money(drawn.unit, currency).replace(/[.,]0+$/, ''),
  );

  const rows = $derived(
    LINES.map((line) => {
      const value = lineValue(line.key, month.cascade);
      const none = value === null || (value === 0 && !line.result);
      // Only a result can be bad: a step down is what the steps do.
      return { ...line, value, none, bad: !!line.result && value !== null && value < 0 };
    }),
  );
</script>

<section aria-labelledby="cascade-title">
  <div class="section-title">
    <h2 id="cascade-title">{t('month.cascade')}</h2>
    <span class="caption">{t('month.cascade_hint')}</span>
  </div>
  <div class="card card--flush">
    <ol class="cz" aria-label={t('month.cascade_label', { month: title(month) })}>
      {#each rows as row (row.key)}
        <li>
          <button
            type="button"
            class="cz__row"
            class:cz__row--sub={row.result === 'sub'}
            class:cz__row--total={row.result === 'total'}
            class:cz__row--none={row.none}
            aria-current={selected === row.key ? 'true' : undefined}
            onclick={() => onSelect(row.key)}
          >
            <span class="cz__op" aria-hidden="true">{row.op}</span>
            <span class="cz__body">
              <span class="cz__label">{lineTitle(row.key, month)}</span>
              <span class="cz__meta">{lineMeta(row.key, month, currency)}</span>
            </span>
            <span
              class="cz__val amount"
              class:amount--bad={row.bad}
              class:amount--in={row.key === 'income' && !row.none}
            >
              {row.value === null
                ? '—'
                : amount(row.value, currency, {
                    // More may be taken from savings than put in.
                    sign: ['income', 'carried', 'saving'].includes(row.key),
                  })}
            </span>
            <span class="cz__chev" aria-hidden="true"><Icon name="chevron" /></span>
            <span class="cz__bar"><Svg svg={drawn.cells[row.key]} /></span>
          </button>
        </li>
      {/each}
    </ol>
    <p class="cz__key">{t('month.cells_key', { amount: unit })}</p>
    {#if month.signals.cards.length > 0}<p class="cz__key">{t('cards.month_key')}</p>{/if}
  </div>
</section>

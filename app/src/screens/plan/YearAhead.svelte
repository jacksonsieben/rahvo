<!--
  When the items that don't come every month fall, over the next twelve: a row
  for each, a column a month, and under them what falls in it.
-->
<script lang="ts">
  import type { PlanItemOutlook, PlanOutlook } from '../../lib/api/client';
  import { capital, monthName, shortMonth } from '../../lib/dates';
  import { TINT } from '../../lib/dm';
  import { locale, t } from '../../lib/i18n/index.svelte';
  import { minorPerUnit, moneyParts } from '../../lib/money';
  import { mark, partMark } from '../../lib/month/cascade';
  import { amount } from '../../lib/month/text';
  import { prefs } from '../../lib/prefs.svelte';
  import { ahead, fallingIn, rhythmInside } from '../../lib/rhythm';
  import Svg from '../../lib/ui/Svg.svelte';

  let { outlook, currency }: { outlook: PlanOutlook; currency: string } = $props();

  const items = $derived(ahead(outlook));
  const falling = $derived(outlook.months.map((_, at) => fallingIn(outlook, at)));
  const totals = $derived(
    falling.map((month) => month.reduce((sum, one) => sum + one.amount_minor, 0)),
  );

  /** What an item does in a month: falls in it, about then, or a part put aside. */
  function cell(item: PlanItemOutlook, at: number): { svg: string; label: string } | null {
    const here = falling[at]?.filter((one) => one.item === item) ?? [];
    if (here.length > 0)
      return here.every(({ around }) => around)
        ? { svg: mark('half', TINT.half), label: t('repeat.falls_around') }
        : { svg: mark('square', TINT.square), label: t('repeat.falls') };
    return (item.parts_minor[at] ?? 0) > 0
      ? { svg: partMark(), label: t('repeat.part_here') }
      : null;
  }

  /** Without cents nor symbol: a column is narrow. */
  function short(minor: number): string {
    if (minor === 0) return '–';
    if (prefs.hideAmounts) return '••';
    const whole = new Intl.NumberFormat(locale(), { maximumFractionDigits: 0 });
    return whole.format(minor / minorPerUnit(currency));
  }
</script>

<section aria-labelledby="plan-ahead">
  <div class="section-title"><h2 id="plan-ahead">{t('repeat.ahead')}</h2></div>
  <div class="card card--flush">
    <div class="rc-year" role="table" aria-label={t('repeat.ahead_label')}>
      <div class="rc-year__row" role="row">
        <span class="rc-year__name" role="columnheader">
          <span class="sr-only">{t('plan.name')}</span>
        </span>
        {#each outlook.months as { start, month } (start)}
          <span class="rc-year__m" role="columnheader" aria-label={monthName(month)}>
            {shortMonth(month)}
          </span>
        {/each}
      </div>
      {#each items as item (item.id)}
        <div class="rc-year__row" role="row">
          <span class="rc-year__name" role="rowheader">
            <b>{item.name}</b>
            <small>{amount(item.amount_minor, currency)} · {rhythmInside(item.repeat)}</small>
          </span>
          {#each outlook.months as { start, month }, at (start)}
            {@const one = cell(item, at)}
            <span
              class="rc-year__c"
              role="cell"
              title={one ? `${capital(monthName(month))}: ${one.label}` : undefined}
            >
              {#if one}
                <Svg svg={one.svg} />
                <span class="sr-only">{one.label}</span>
              {/if}
            </span>
          {/each}
        </div>
      {/each}
      <div class="rc-year__row rc-year__foot" role="row">
        <span class="rc-year__name" role="rowheader">
          <small>{t('repeat.falls_total', { currency: moneyParts(0, currency).currency })}</small>
        </span>
        {#each outlook.months as { start }, at (start)}
          <span class="rc-year__t" role="cell">{short(totals[at] ?? 0)}</span>
        {/each}
      </div>
    </div>
    <p class="cz__key">{t('repeat.key')}</p>
  </div>
</section>

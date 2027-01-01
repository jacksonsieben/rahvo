<!--
  What is coming that doesn't come every month, by month: the next ones with
  something. The plan has all twelve.
-->
<script lang="ts">
  import type { PlanOutlook } from '../../lib/api/client';
  import { capital, monthName } from '../../lib/dates';
  import { TINT } from '../../lib/dm';
  import { t } from '../../lib/i18n/index.svelte';
  import { money } from '../../lib/money';
  import { mark } from '../../lib/month/cascade';
  import { amount } from '../../lib/month/text';
  import {
    nextMonthsWith,
    rhythmInside,
    rhythmName,
    whenText,
    type Falling,
  } from '../../lib/rhythm';
  import { navigate } from '../../lib/router.svelte';
  import Amount from '../../lib/ui/Amount.svelte';
  import Svg from '../../lib/ui/Svg.svelte';

  let { outlook, currency }: { outlook: PlanOutlook; currency: string } = $props();

  const MONTHS = 4;
  const months = $derived(nextMonthsWith(outlook, MONTHS));

  function meta({ item, around, due, put_aside_minor }: Falling): string {
    const parts = around
      ? [t('repeat.around_then'), rhythmInside(item.repeat)]
      : [rhythmName(item.repeat), whenText(due)];
    if (put_aside_minor > 0)
      parts.push(t('repeat.put', { put: amount(put_aside_minor, currency) }));
    return parts.join(' · ');
  }
</script>

{#if months.length > 0}
  <section aria-labelledby="analytics-coming">
    <div class="section-title">
      <h2 id="analytics-coming">{t('repeat.coming')}</h2>
      <a class="mo-act" href="/plan" onclick={(e) => navigate(e, '/plan')}>{t('nav.plan')}</a>
    </div>
    <div class="card card--flush rc-coming">
      {#each months as { month, falling } (month)}
        <h3 class="cd-day">{capital(monthName(month))}</h3>
        <ul class="list">
          {#each falling as one (one.item.id + one.due.on)}
            <li class="lrow">
              <span class="lrow__lead mo-lead" aria-hidden="true">
                <Svg svg={one.around ? mark('half', TINT.half) : mark('square', TINT.square)} />
              </span>
              <span class="lrow__body">
                <span class="lrow__title d-block">{one.item.name}</span>
                <span class="lrow__meta d-block cd-wrap">{meta(one)}</span>
              </span>
              <span class="lrow__trail amount">
                <Amount value={money(0 - one.amount_minor, currency)} />
              </span>
            </li>
          {/each}
        </ul>
      {/each}
      <p class="cz__key">{t('repeat.coming_foot')}</p>
    </div>
  </section>
{/if}

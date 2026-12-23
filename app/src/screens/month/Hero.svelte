<!--
  The one figure that matters: free now, the days left and what that is a day,
  and how much of it is an estimate from what the bank has not booked yet.
-->
<script lang="ts">
  import type { Month } from '../../lib/api/client';
  import { monthName, shortDay } from '../../lib/dates';
  import { text as draw } from '../../lib/dm';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { money, moneyParts } from '../../lib/money';
  import { amount, ending, expectedRange, HIDDEN, lineLabel } from '../../lib/month/text';
  import { prefs } from '../../lib/prefs.svelte';
  import Svg from '../../lib/ui/Svg.svelte';

  let { month, currency, onOpen }: { month: Month; currency: string; onOpen: () => void } =
    $props();

  const free = $derived(month.cascade.free_now_minor);
  const bad = $derived(free < 0);
  const parts = $derived(moneyParts(free, currency));

  /** Each fact leads with its figure. */
  const facts = $derived.by((): { lead: string; rest: string }[] => {
    const { period, cascade } = month;
    const until = ending(month);
    if (until === 'closed') {
      const rest = t(bad ? 'month.fact_over_closed' : 'month.fact_left_closed', {
        month: monthName(period.month),
      });
      return [{ lead: '', rest }];
    }
    if (until === 'late' || until === 'due') {
      return [
        {
          lead: t(until === 'late' ? 'month.fact_late' : 'month.fact_due'),
          rest: t('month.fact_expected', { range: expectedRange(month) }),
        },
        { lead: '—', rest: t('month.fact_until') },
      ];
    }
    const to = t(until === 'calendar' ? 'month.to_month_end' : 'month.to_salary');
    const end = shortDay(period.expected?.on ?? period.end);
    const days =
      period.days_left === null
        ? { lead: '', rest: t('month.last_day') }
        : { lead: tn('month.days', period.days_left), rest: `${to} · ${end}` };
    if (bad) {
      const lead = t('month.fact_over', { amount: amount(-free, currency) });
      return [days, { lead, rest: t('month.fact_this_month') }];
    }
    const perDay = cascade.per_day_minor;
    const lead = perDay === null ? '—' : amount(perDay, currency);
    return [days, { lead, rest: t('month.fact_a_day') }];
  });
</script>

<section class="card hero mo-hero" class:hero--bad={bad} aria-labelledby="free-now">
  <button type="button" class="mo-hero__btn" onclick={onOpen}>
    <span class="overline" id="free-now">{lineLabel('free_now', month)}</span>
    <span class="mo-hero__fig">
      {#if prefs.hideAmounts}
        <span class="figure mo-hero__hidden" role="img" aria-label={t('amounts.hidden')}>
          {HIDDEN}
        </span>
      {:else}
        <span class="figure" role="img" aria-label={money(free, currency)}>
          <span class="figure__cur">
            <Svg svg={draw(parts.sign + parts.currency, { height: '22px' })} />
          </span>
          <span class="figure__int">
            <Svg svg={draw(parts.units, { height: '44px', shape: 'square' })} />
          </span>
          {#if parts.decimals}
            <span class="figure__dec"><Svg svg={draw(parts.decimals, { height: '22px' })} /></span>
          {/if}
        </span>
      {/if}
    </span>
  </button>
  <ul class="mo-hero__facts">
    {#each facts as fact (fact.rest)}
      <li>
        {#if fact.lead}<b>{fact.lead}</b>{/if}
        {fact.rest}
      </li>
    {/each}
  </ul>
  {#if month.cascade.pending_count > 0}
    <p class="small muted mo-hero__pending">
      {tn('month.pending', month.cascade.pending_count, {
        amount: amount(-month.cascade.pending_minor, currency, { sign: true }),
      })}
    </p>
  {/if}
</section>

<!-- The month before has just closed: its result, and what to carry from it. -->
<script lang="ts">
  import type { ClosedPeriod, Month } from '../../lib/api/client';
  import { capital, dayRange, monthName } from '../../lib/dates';
  import { t } from '../../lib/i18n/index.svelte';
  import { money } from '../../lib/money';
  import { amount } from '../../lib/month/text';
  import Amount from '../../lib/ui/Amount.svelte';

  let {
    previous,
    month,
    currency,
    onCarry,
    onOpenMonth,
  }: {
    previous: ClosedPeriod;
    month: Month;
    currency: string;
    onCarry: () => void;
    onOpenMonth: (period: string) => void;
  } = $props();

  const name = $derived(monthName(previous.month));
  const result = $derived(previous.result_minor);
  const text = $derived.by(() => {
    const next = monthName(month.period.month);
    if (result === 0) return t('month.closed_even', { next });
    return t(result < 0 ? 'month.closed_tighter' : 'month.closed_looser', {
      next,
      amount: amount(Math.abs(result), currency),
    });
  });
</script>

<section class="card mo-close" aria-labelledby="closing-title">
  <p class="overline">
    {t('month.sub_closed', { range: dayRange(previous.start, previous.end) })}
  </p>
  <h2 id="closing-title">{t('month.closed_title', { month: capital(name) })}</h2>
  <p class="mo-close__res">
    {t('month.line_result')}
    <span class="amount" class:amount--bad={result < 0}>
      <Amount value={money(result, currency)} />
    </span>
  </p>
  <p class="small muted">{text}</p>
  <div class="mo-close__acts">
    {#if result !== 0}
      <button class="btn" type="button" onclick={onCarry}>{t('month.closed_choose')}</button>
    {/if}
    <button class="btn btn--secondary" type="button" onclick={() => onOpenMonth(previous.start)}>
      {t('month.closed_see', { month: name })}
    </button>
  </div>
</section>

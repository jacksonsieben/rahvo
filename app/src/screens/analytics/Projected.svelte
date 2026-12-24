<!-- The open period at close, or why there is no telling yet. -->
<script lang="ts">
  import type { Projection } from '../../lib/api/client';
  import { capital, monthName } from '../../lib/dates';
  import { t } from '../../lib/i18n/index.svelte';
  import { money } from '../../lib/money';
  import { amount } from '../../lib/month/text';
  import Amount from '../../lib/ui/Amount.svelte';

  let {
    projection,
    currency,
    onMethod,
  }: { projection: Projection; currency: string; onMethod: () => void } = $props();

  const close = $derived(projection.close);
  const day = $derived(projection.period.day ?? 0);
  const why = $derived.by(() => {
    switch (close?.method) {
      case 'usual':
        return t('analytics.why_usual', { day });
      case 'pace':
        return t('analytics.why_pace');
      default:
        return t(projection.period.expected?.late ? 'analytics.why_late' : 'analytics.why_due');
    }
  });
</script>

<div class="card">
  <p class="overline an-over">
    {t('analytics.at_close', { month: capital(monthName(projection.period.month)) })}
    {#if close?.method === 'pace'}
      <span class="chip chip--plain">{t('analytics.rough')}</span>
    {/if}
  </p>
  {#if close}
    <p class="mo-detail__fig amount" class:amount--bad={close.free_minor < 0}>
      <Amount value={money(close.free_minor, currency)} />
    </p>
    <p class="small muted">
      {t('analytics.free_at_close')} ·
      {t('analytics.spent_at_close', { amount: amount(close.spent_minor, currency) })}
    </p>
    <p class="an-note">{why}</p>
    <button type="button" class="mo-act an-gap" onclick={onMethod}>{t('analytics.method')}</button>
  {:else}
    <p class="mo-detail__fig amount">—</p>
    <p class="an-note">{t('analytics.too_early', { from: projection.from_day, day })}</p>
  {/if}
</div>

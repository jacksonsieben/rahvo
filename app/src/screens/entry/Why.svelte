<!-- Why Rahvo took two transactions for one movement, and what each sign counts. -->
<script lang="ts">
  import { ApiError, type Api, type Transaction, type TransferWhy } from '../../lib/api/client';
  import { daysBetween, monthName } from '../../lib/dates';
  import { t, tn } from '../../lib/i18n/index.svelte';

  let { api, tx }: { api: Api; tx: Transaction } = $props();

  let why = $state.raw<TransferWhy | null>(null);

  $effect(() => {
    const { id } = tx;
    let current = true;
    why = null;
    api.transferWhy(id).then(
      (found) => {
        if (current) why = found;
      },
      (error: unknown) => {
        // The rest of the panel needs nothing from it.
        if (!(error instanceof ApiError)) throw error;
      },
    );
    return () => (current = false);
  });

  const days = $derived(
    Math.abs(daysBetween(tx.booked_on, tx.transfer?.booked_on ?? tx.booked_on)),
  );

  function said(reason: TransferWhy['reasons'][number]['why']): string {
    if (reason === 'days_apart')
      return days === 0 ? t('entry.why_same_day') : tn('entry.why_days', days);
    if (reason !== 'statement_total') return t(`entry.why_${reason}`);
    const month = why?.statement?.month;
    return month
      ? t('entry.why_statement_total', { month: monthName(month) })
      : t('cards.weight_total');
  }
  const points = (pct: number) => `${pct > 0 ? '+' : ''}${pct}%`;
</script>

{#if why}
  <section>
    <p class="overline">{t('entry.why')}</p>
    <ul class="cd-why">
      {#each why.reasons as reason (reason.why)}
        <li><span>{said(reason.why)}</span><b>{points(reason.pct)}</b></li>
      {/each}
      <li class="cd-why__sum"><span>{t('entry.why_score')}</span><b>{why.confidence_pct}%</b></li>
    </ul>
  </section>
{/if}

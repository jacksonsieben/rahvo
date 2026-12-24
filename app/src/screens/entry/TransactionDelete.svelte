<!-- Before deleting a transaction: what it changes. -->
<script lang="ts">
  import type { Api, Transaction } from '../../lib/api/client';
  import { monthName } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { countsIn, nameOf } from '../../lib/entry/draft';
  import { t } from '../../lib/i18n/index.svelte';
  import Actions from './Actions.svelte';
  import Effects from './Effects.svelte';
  import Figure from './Figure.svelte';
  import Head from './Head.svelte';

  let { api, desk, tx }: { api: Api; desk: Desk; tx: Transaction } = $props();

  const note = $derived.by(() => {
    if (tx.currency !== desk.currency) return t('entry.fx_currency', { currency: desk.currency });
    const previous = desk.open?.previous;
    return previous && tx.booked_on >= previous.start
      ? t('entry.fx_closed', { month: monthName(previous.month) })
      : t('entry.fx_closed_before');
  });
</script>

<div class="en-form">
  <Head {desk} over={t('entry.delete_title')} title={t('entry.delete_ask', { name: nameOf(tx) })} />
  <Figure {tx} />
  <p class="small muted">{t('entry.delete_text')}</p>
  <Effects {api} change={desk.change} today={desk.today()} {note} envelopes={[countsIn(tx)]} />
  <Actions {desk}>
    <div class="en-acts__row">
      <button class="btn btn--secondary" type="button" onclick={() => desk.show('tx', tx.id)}>
        {t('entry.keep')}
      </button>
      <button class="btn btn--danger" type="button" onclick={() => desk.deleteTransaction()}>
        {t('entry.delete')}
      </button>
    </div>
  </Actions>
</div>

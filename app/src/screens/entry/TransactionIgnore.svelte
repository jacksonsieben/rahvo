<!-- Before ignoring one from the bank, or counting it again: what it changes. -->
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

  const ignored = $derived(tx.flow === 'ignored');
  const note = $derived.by(() => {
    if (tx.currency !== desk.currency) return t('entry.fx_currency', { currency: desk.currency });
    const previous = desk.open?.previous;
    return previous && tx.booked_on >= previous.start
      ? t('entry.fx_closed', { month: monthName(previous.month) })
      : t('entry.fx_closed_before');
  });
</script>

<div class="en-form">
  <Head
    {desk}
    over={t('entry.from_bank')}
    title={t(ignored ? 'entry.count_again_ask' : 'entry.ignore_ask', { name: nameOf(tx) || '—' })}
  />
  <Figure {tx} />
  <p class="small muted">{t(ignored ? 'entry.count_again_text' : 'entry.ignore_text')}</p>
  <Effects {api} change={desk.change} today={desk.today()} {note} envelopes={[countsIn(tx)]} />
  <Actions {desk}>
    <div class="en-acts__row">
      <button class="btn btn--secondary" type="button" onclick={() => desk.show('tx', tx.id)}>
        {t('entry.back')}
      </button>
      <button class="btn" type="button" onclick={() => desk.toggleIgnored()}>
        {t(ignored ? 'entry.count_again' : 'entry.ignore')}
      </button>
    </div>
  </Actions>
</div>

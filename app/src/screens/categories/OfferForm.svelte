<!-- The category just picked for a transaction, with the rule it can make. -->
<script lang="ts">
  import type { Api, Transaction } from '../../lib/api/client';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { nameOf } from '../../lib/entry/draft';
  import { t } from '../../lib/i18n/index.svelte';
  import { amount } from '../../lib/month/text';
  import Actions from '../entry/Actions.svelte';
  import Head from '../entry/Head.svelte';
  import Chip from './Chip.svelte';
  import Offer from './Offer.svelte';

  let { api, desk, tx }: { api: Api; desk: Desk; tx: Transaction } = $props();

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void desk.saveOffer();
  }
</script>

<form class="en-form" novalidate onsubmit={submit}>
  <Head
    {desk}
    over={t('category.title')}
    title={`${nameOf(tx) || '—'} · ${amount(tx.amount_minor, tx.currency, { sign: true })}`}
  />
  <p class="ca-big">
    <Chip category={desk.categoryOf(desk.offer.category)} />
    <span class="ca-path">{t('category.chosen_by_you')}</span>
  </p>
  <Offer {api} {desk} />
  <Actions {desk}>
    <div class="en-acts__row">
      <button class="btn" type="submit">
        {t(desk.failed ? 'entry.try_again' : 'offer.save')}
      </button>
      <button class="btn btn--secondary" type="button" onclick={() => desk.pickAgain()}>
        {t('category.pick_another')}
      </button>
    </div>
  </Actions>
</form>

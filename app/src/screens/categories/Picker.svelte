<!--
  Choosing the category of a transaction: a tap goes on to the rule it can
  make; "Uncategorised" is saved at once.
-->
<script lang="ts">
  import type { Transaction } from '../../lib/api/client';
  import { kindFor } from '../../lib/categories';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { nameOf } from '../../lib/entry/draft';
  import { t } from '../../lib/i18n/index.svelte';
  import { amount } from '../../lib/month/text';
  import Actions from '../entry/Actions.svelte';
  import Head from '../entry/Head.svelte';
  import PickList from './PickList.svelte';

  let { desk, tx }: { desk: Desk; tx: Transaction } = $props();
</script>

<div class="en-form">
  <Head
    {desk}
    over={t('category.title')}
    title={`${nameOf(tx) || '—'} · ${amount(tx.amount_minor, tx.currency, { sign: true })}`}
  />
  <PickList
    {desk}
    kind={kindFor(tx) ?? 'expense'}
    current={tx.category}
    onPick={(category) => (category ? desk.offerCategory(category) : desk.setCategory(null))}
  />
  <Actions {desk}>
    <button class="btn btn--secondary" type="button" onclick={() => desk.show('tx', tx.id)}>
      {t('entry.back')}
    </button>
  </Actions>
</div>

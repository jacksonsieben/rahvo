<!-- One category for the transactions ticked in the list. -->
<script lang="ts">
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import Actions from '../entry/Actions.svelte';
  import Head from '../entry/Head.svelte';
  import PickList from './PickList.svelte';

  let { desk }: { desk: Desk } = $props();

  const count = $derived(desk.picked?.length ?? 0);
</script>

<div class="en-form">
  <Head {desk} over={t('category.title')} title={tn('category.bulk_title', count)} />
  <p class="field__hint">{t('category.bulk_note')}</p>
  <PickList
    {desk}
    kind={desk.pickedKinds[0] ?? 'expense'}
    onPick={(category) => desk.categorisePicked(category)}
  />
  <Actions {desk}>
    <button class="btn btn--secondary" type="button" onclick={() => desk.leave()}>
      {t('entry.back')}
    </button>
  </Actions>
</div>

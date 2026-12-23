<!-- "Not a transfer": what undoing one changes, before it is done. -->
<script lang="ts">
  import type { Api, Transaction } from '../../lib/api/client';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { nameOf } from '../../lib/entry/draft';
  import { t } from '../../lib/i18n/index.svelte';
  import { ruleText } from '../../lib/review';
  import Actions from './Actions.svelte';
  import Effects from './Effects.svelte';
  import Figure from './Figure.svelte';
  import Head from './Head.svelte';

  let { api, desk, tx }: { api: Api; desk: Desk; tx: Transaction } = $props();

  const rule = $derived(desk.rules.find(({ id }) => id === tx.transfer?.rule_id));
</script>

<div class="en-form">
  <Head
    {desk}
    over={t('entry.what_transfer')}
    title={t('review.undo_ask', { name: nameOf(tx) || '—' })}
  />
  <Figure {tx} />
  <p class="small muted">
    {t(tx.transfer?.auto ? 'review.undo_text' : 'review.undo_own_text')}
  </p>
  {#if rule}
    <div class="banner"><span>{t('review.undo_rule')} {ruleText(rule, desk.accounts)}</span></div>
  {/if}
  <Effects {api} change={desk.change} today={desk.today()} />
  <Actions {desk}>
    {#if rule}
      <button
        class="btn btn--secondary"
        type="button"
        onclick={() => desk.show('edit-rule', rule.id)}
      >
        {t('review.undo_edit_rule')}
      </button>
    {/if}
    <div class="en-acts__row">
      <button class="btn btn--secondary" type="button" onclick={() => desk.show('tx', tx.id)}>
        {t('entry.back')}
      </button>
      <button class="btn" type="button" onclick={() => desk.undoTransfer()}>
        {t(rule ? 'review.undo_only' : 'review.undo')}
      </button>
    </div>
  </Actions>
</div>

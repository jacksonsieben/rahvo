<!--
  "Between my accounts": said of any transaction from the bank, asked about or
  not. The person picks the account on the other side; which way the money went is
  in its amount. With the rule for the next ones like it. Opened from a review
  question ("Another of my accounts…"), it goes back there.
-->
<script lang="ts">
  import type { Api, Transaction } from '../../lib/api/client';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { nameOf } from '../../lib/entry/draft';
  import { t } from '../../lib/i18n/index.svelte';
  import KeepRule from '../review/KeepRule.svelte';
  import Actions from './Actions.svelte';
  import Effects from './Effects.svelte';
  import Field from './Field.svelte';
  import Figure from './Figure.svelte';
  import Head from './Head.svelte';

  let { api, desk, tx }: { api: Api; desk: Desk; tx: Transaction } = $props();

  const others = $derived(desk.accounts.filter(({ id }) => id !== tx.account_id));
  const here = $derived(desk.accountOf(tx.account_id)?.name ?? '');
  const there = $derived(desk.accountOf(desk.between.account)?.name);
  const out = $derived(tx.amount_minor < 0);
  const rule = $derived(desk.betweenRule);

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void desk.saveBetween();
  }
</script>

<form class="en-form" novalidate onsubmit={submit}>
  <Head {desk} over={t('between.title')} title={nameOf(tx) || '—'} />
  <Figure {tx} />
  <Field
    id="between-account"
    label={t(out ? 'between.to' : 'between.from')}
    hint={t('between.hint')}
    error={desk.errors.account}
  >
    {#snippet control(props)}
      <select {...props} bind:value={desk.between.account}>
        <option value="" disabled>{t('between.choose')}</option>
        {#each others as account (account.id)}
          <option value={account.id}>{account.name}</option>
        {/each}
      </select>
    {/snippet}
  </Field>
  {#if there}
    <p class="small muted">
      {t('between.text', { from: out ? here : there, to: out ? there : here })}
    </p>
    {#if rule}
      <KeepRule
        {rule}
        accounts={desk.accounts}
        bind:keep={desk.between.keep}
        bind:words={desk.between.words}
      />
      {#if desk.errors.text}<span class="field__error">{desk.errors.text}</span>{/if}
    {/if}
  {/if}
  <Effects {api} change={desk.change} today={desk.today()} note={t('between.fx_none')} />
  <Actions {desk}>
    <div class="en-acts__row">
      <button
        class="btn btn--secondary"
        type="button"
        onclick={() => (desk.between.review ? desk.leave() : desk.show('tx', tx.id))}
      >
        {t('entry.back')}
      </button>
      <button class="btn" type="submit">{t('between.save')}</button>
    </div>
  </Actions>
</form>

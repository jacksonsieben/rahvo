<!-- Payments of one payee without a category: one answer for all of them. -->
<script lang="ts">
  import type { Api, CategoryQuestion } from '../../lib/api/client';
  import { groupTitle, suggestionText } from '../../lib/category-rules';
  import { weekDay } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { sideAmount } from '../../lib/review';
  import Offer from '../categories/Offer.svelte';
  import Options from '../categories/Options.svelte';
  import Actions from '../entry/Actions.svelte';
  import Field from '../entry/Field.svelte';
  import Head from '../entry/Head.svelte';

  let { api, desk, group }: { api: Api; desk: Desk; group: CategoryQuestion } = $props();

  const count = $derived(group.transactions.length);
  const suggested = $derived(desk.categoryOf(group.suggestion?.category ?? null));

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void desk.saveOffer();
  }
</script>

<form class="en-form" novalidate onsubmit={submit}>
  <Head {desk} over={t('groups.title')} title={groupTitle(group)} />
  <ul class="rv-list">
    {#each group.transactions as tx (tx.id)}
      <li class="row row--between">
        <span>{weekDay(tx.booked_on)} · {desk.accountOf(tx.account_id)?.name ?? '—'}</span>
        <span class="amount">{sideAmount(tx)}</span>
      </li>
    {/each}
  </ul>
  {#if group.suggestion && suggested}
    <p class="field__hint">{suggestionText(group.suggestion, suggested.name)}</p>
  {/if}
  <Field id="group-category" label={tn('groups.what', count)}>
    {#snippet control(props)}
      <select {...props} bind:value={desk.offer.category}>
        <option value="">{t('groups.choose')}</option>
        <Options
          categories={desk.categories}
          kind={group.kind}
          current={group.suggestion?.category ?? null}
        />
      </select>
    {/snippet}
  </Field>
  {#if desk.offer.category}
    <p class="field__hint">{tn('groups.yours', count)}</p>
    <Offer {api} {desk} />
  {/if}
  <Actions {desk}>
    <div class="en-acts__row">
      <button class="btn" type="submit" disabled={!desk.offer.category}>
        {t(desk.failed ? 'entry.try_again' : 'offer.save')}
      </button>
      <button class="btn btn--secondary" type="button" onclick={() => desk.shut()}>
        {t('groups.not_now')}
      </button>
    </div>
  </Actions>
</form>

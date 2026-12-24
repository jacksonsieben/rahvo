<!-- Instalments that end before the last one: why, and on which statement. -->
<script lang="ts">
  import type { Api, InstalmentPlan } from '../../lib/api/client';
  import { capital, monthName } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { isSplit } from '../../lib/instalments';
  import Actions from '../entry/Actions.svelte';
  import Choice from '../entry/Choice.svelte';
  import Effects from '../entry/Effects.svelte';
  import Field from '../entry/Field.svelte';
  import Head from '../entry/Head.svelte';

  let { api, desk, plan }: { api: Api; desk: Desk; plan: InstalmentPlan } = $props();

  const card = $derived(desk.accountOf(plan.account_id));
  /** The last one billed may have had the rest on it; the ones before did not. */
  const months = $derived.by(() => {
    const last = plan.instalments.map(({ state }) => state).lastIndexOf('billed');
    return plan.instalments.slice(Math.max(0, last)).map(({ month }) => month);
  });

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void desk.endPlan();
  }
</script>

<form class="en-form" novalidate onsubmit={submit}>
  <Head {desk} over={t('cards.plan_over', { card: card?.name ?? '' })} title={plan.name || '—'} />
  <Choice
    name="entry-end"
    label={t('cards.end_why')}
    value={desk.end.why}
    options={[
      { value: 'paid_off', label: t('cards.end_why_paid') },
      { value: 'refunded', label: t('cards.end_why_refund') },
    ]}
    onChange={(why) => (desk.end.why = why)}
  />
  <Field
    id="entry-end-on"
    label={t('cards.end_on')}
    hint={t(isSplit(plan) ? 'cards.end_text' : 'cards.end_text_lines')}
  >
    {#snippet control(props)}
      <select {...props} bind:value={desk.end.month}>
        {#each months as month (month)}
          <option value={month}>{capital(monthName(month))}</option>
        {/each}
      </select>
    {/snippet}
  </Field>
  <Effects
    {api}
    change={card?.currency === desk.currency ? desk.change : null}
    today={desk.today()}
    note={t('entry.fx_currency', { currency: desk.currency })}
  />
  <Actions {desk}>
    <div class="en-acts__row">
      <button class="btn btn--secondary" type="button" onclick={() => desk.show('plan', plan.id)}>
        {t('entry.back')}
      </button>
      <button class="btn" type="submit" disabled={desk.busy}>{t('cards.end_button')}</button>
    </div>
  </Actions>
</form>

<!-- Before deleting a plan item: from which month, and what it changes. -->
<script lang="ts">
  import type { Api, PlanItem } from '../../lib/api/client';
  import { capital } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { versionOf } from '../../lib/entry/draft';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { amount } from '../../lib/month/text';
  import { skipWords } from '../../lib/rhythm';
  import Actions from './Actions.svelte';
  import Effects from './Effects.svelte';
  import Head from './Head.svelte';
  import Months from './Months.svelte';

  let { api, desk, item }: { api: Api; desk: Desk; item: PlanItem } = $props();

  const name = $derived(versionOf(item, desk.start)?.name ?? '');
  const payments = $derived(desk.monthItem?.payments.length ?? 0);
  const paid = $derived(
    payments > 0
      ? tn('plan.payments', payments, {
          amount: amount(desk.monthItem?.actual_minor ?? 0, desk.currency),
        })
      : t('plan.nothing_paid'),
  );
  // Saying a one-off item won't happen is the same as deleting it.
  const once = $derived(desk.monthItem?.rhythm?.repeat?.kind === 'once');
  const skippable = $derived(desk.canSkip && desk.monthItem?.status !== 'skipped' && !once);
</script>

<div class="en-form">
  <Head
    {desk}
    over={t(item.type === 'fixed' ? 'plan.fixed_item' : 'plan.envelope')}
    title={t('plan.delete_ask', { name })}
  />
  <Months
    {desk}
    legend={t('plan.ends_when')}
    options={[
      { value: 'now', label: t('plan.ends_now', { month: desk.monthName }), text: paid },
      {
        value: 'next',
        label: t('plan.ends_next', { month: desk.nextName }),
        text: t('plan.ends_next_text', { month: capital(desk.monthName) }),
      },
    ]}
  />
  <p class="small muted">
    {t('plan.delete_text')}
    {#if skippable}{t('plan.skip_instead')}{/if}
  </p>
  <Effects
    {api}
    change={desk.change}
    today={desk.today()}
    note={t('plan.fx_nothing', { month: desk.monthName })}
    plan
  />
  <Actions {desk}>
    {#if skippable}
      <button
        class="btn btn--secondary"
        type="button"
        onclick={() => desk.show('skip-item', item.id)}
      >
        {skipWords(desk.monthItem, name, desk.monthName).label}
      </button>
    {/if}
    <div class="en-acts__row">
      <button
        class="btn btn--secondary"
        type="button"
        onclick={() => desk.show('edit-item', item.id)}
      >
        {t('entry.keep')}
      </button>
      <button class="btn btn--danger" type="button" onclick={() => desk.deleteItem()}>
        {t('entry.delete')}
      </button>
    </div>
  </Actions>
</div>

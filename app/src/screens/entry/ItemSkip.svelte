<!-- Before skipping a fixed item this month, or expecting it again: what it changes. -->
<script lang="ts">
  import type { Api, PlanItem } from '../../lib/api/client';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { versionOf } from '../../lib/entry/draft';
  import { t } from '../../lib/i18n/index.svelte';
  import Actions from './Actions.svelte';
  import Effects from './Effects.svelte';
  import Head from './Head.svelte';

  let { api, desk, item }: { api: Api; desk: Desk; item: PlanItem } = $props();

  const name = $derived(versionOf(item, desk.start)?.name ?? '');
  const skipped = $derived(desk.monthItem?.status === 'skipped');
  const month = $derived(desk.monthName);
</script>

<div class="en-form">
  <Head
    {desk}
    over={t('plan.fixed_item')}
    title={t(skipped ? 'plan.unskip_ask' : 'plan.skip_ask', { name, month })}
  />
  <p class="small muted">{t(skipped ? 'plan.unskip_text' : 'plan.skip_text', { month })}</p>
  <Effects
    {api}
    change={desk.change}
    today={desk.today()}
    note={t('plan.fx_nothing', { month })}
    plan
  />
  <Actions {desk}>
    <div class="en-acts__row">
      <button
        class="btn btn--secondary"
        type="button"
        onclick={() => desk.show('edit-item', item.id)}
      >
        {t('entry.back')}
      </button>
      <button class="btn" type="button" onclick={() => desk.toggleSkip()}>
        {t(skipped ? 'month.unskip' : 'plan.skip')}
      </button>
    </div>
  </Actions>
</div>

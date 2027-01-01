<!-- Before skipping a fixed item this month, or expecting it again: what it changes. -->
<script lang="ts">
  import type { Api, PlanItem } from '../../lib/api/client';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { versionOf } from '../../lib/entry/draft';
  import { t } from '../../lib/i18n/index.svelte';
  import { skipWords } from '../../lib/rhythm';
  import Actions from './Actions.svelte';
  import Effects from './Effects.svelte';
  import Head from './Head.svelte';

  let { api, desk, item }: { api: Api; desk: Desk; item: PlanItem } = $props();

  const name = $derived(versionOf(item, desk.start)?.name ?? '');
  const skipped = $derived(desk.monthItem?.status === 'skipped');
  const month = $derived(desk.monthName);
  const words = $derived(skipWords(desk.monthItem, name, month));
</script>

<div class="en-form">
  <Head
    {desk}
    over={t('plan.fixed_item')}
    title={skipped ? t('plan.unskip_ask', { name, month }) : words.title}
  />
  <p class="small muted">{skipped ? t('plan.unskip_text', { month }) : words.text}</p>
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
        {skipped ? t('month.unskip') : words.label}
      </button>
    </div>
  </Actions>
</div>

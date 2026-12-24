<!--
  Money that came back: which line it lowers. A plan item, or Unplanned when
  what it gives back was never planned (spec 04, "Refunds reduce the line
  their transaction belongs to").
-->
<script lang="ts">
  import type { Transaction } from '../../lib/api/client';
  import { TINT } from '../../lib/dm';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { countsIn, nameOf, versionOf } from '../../lib/entry/draft';
  import { isRefund } from '../../lib/entry/text';
  import { t } from '../../lib/i18n/index.svelte';
  import { mark } from '../../lib/month/cascade';
  import Svg from '../../lib/ui/Svg.svelte';
  import Actions from './Actions.svelte';
  import Figure from './Figure.svelte';
  import Head from './Head.svelte';

  let { desk, tx }: { desk: Desk; tx: Transaction } = $props();

  const refund = $derived(isRefund(tx, desk.items));
  const choices = $derived([
    ...desk.planItems.map((item) => {
      const shape = item.type === 'fixed' ? 'square' : 'triangle';
      return {
        id: item.id as string | null,
        name: versionOf(item, desk.start)?.name ?? '',
        about: t(item.type === 'fixed' ? 'plan.kind_fixed' : 'plan.kind_variable'),
        svg: mark(shape, TINT[shape]),
      };
    }),
    {
      id: null,
      name: t('entry.refund_unplanned_name'),
      about: t('entry.refund_unplanned_text'),
      svg: mark('quarter', TINT.quarter),
    },
  ]);
  const now = (id: string | null) => refund && countsIn(tx) === id;
</script>

<div class="en-form">
  <Head {desk} over={t('entry.refund_title')} title={nameOf(tx) || '—'} />
  <Figure {tx} />
  <p class="small muted">{t('entry.refund_text')}</p>
  <ul class="list" aria-label={t('entry.refund_title')}>
    {#each choices as choice (choice.id)}
      <li>
        <button
          type="button"
          class="lrow"
          aria-current={now(choice.id)}
          disabled={desk.busy}
          onclick={() => desk.markRefund(choice.id)}
        >
          <span class="lrow__lead" aria-hidden="true"><Svg svg={choice.svg} /></span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{choice.name}</span>
            <span class="lrow__meta d-block">{choice.about}</span>
          </span>
        </button>
      </li>
    {/each}
  </ul>
  <Actions {desk}>
    <button class="btn btn--secondary" type="button" onclick={() => desk.show('tx', tx.id)}>
      {t('entry.back')}
    </button>
  </Actions>
</div>

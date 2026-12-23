<!--
  Plan items behind a line: planned against what really happened. Each item
  with payments opens them.
-->
<script lang="ts">
  import type { Month, MonthItem } from '../../lib/api/client';
  import { TINT, type Shape } from '../../lib/dm';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { money } from '../../lib/money';
  import { envelopeCells, mark } from '../../lib/month/cascade';
  import { itemMeta } from '../../lib/month/text';
  import Amount from '../../lib/ui/Amount.svelte';
  import Svg from '../../lib/ui/Svg.svelte';
  import TransactionList from './TransactionList.svelte';

  let {
    items,
    month,
    currency,
    busy,
    onUnskip,
  }: {
    items: MonthItem[];
    month: Month;
    currency: string;
    busy: boolean;
    onUnskip: (item: MonthItem) => void;
  } = $props();

  /** The items whose payments are shown. */
  let opened = $state<string[]>([]);

  function toggle(id: string) {
    opened = opened.includes(id) ? opened.filter((other) => other !== id) : [...opened, id];
  }

  function lead(item: MonthItem): string {
    const own: Shape = item.type === 'saving' ? 'vbar' : 'square';
    switch (item.status) {
      case 'skipped':
        return mark('ring', 'var(--ink-3)');
      case 'envelope':
        return item.over_minor > 0
          ? mark('diamond', TINT.diamond)
          : mark('triangle', TINT.triangle);
      case 'paid':
        return mark(own, TINT[own]);
      case 'missing':
        return mark('diamond', TINT.diamond);
      case 'due':
        return mark('ring', TINT[own]);
    }
  }
</script>

<ul class="list">
  {#each items as item (item.id)}
    {@const open = opened.includes(item.id)}
    <li class="mo-item">
      <div class="lrow">
        <span class="lrow__lead mo-lead" aria-hidden="true"><Svg svg={lead(item)} /></span>
        <span class="lrow__body">
          <span class="lrow__title d-block">{item.name}</span>
          <span class="lrow__meta d-block">{itemMeta(item, month, currency)}</span>
          {#if item.status === 'skipped'}
            <button type="button" class="mo-act" disabled={busy} onclick={() => onUnskip(item)}>
              {t('month.unskip')}
            </button>
          {:else if item.status === 'envelope'}
            <Svg svg={envelopeCells(item)} />
          {/if}
          {#if item.status !== 'skipped' && item.payments.length > 0}
            <button
              type="button"
              class="mo-act mo-pays__toggle"
              aria-expanded={open}
              onclick={() => toggle(item.id)}
            >
              {open ? t('month.hide_payments') : tn('month.show_payments', item.payments.length)}
            </button>
          {/if}
        </span>
        <span class="lrow__trail">
          <span class="amount d-block">
            {#if item.status === 'skipped'}
              —
            {:else}
              <Amount value={money(0 - item.counted_minor, currency)} />
            {/if}
          </span>
          {#if item.over_minor > 0}
            <span class="d-block small amount amount--bad">
              <Amount
                value={t('month.item_over', {
                  amount: money(item.over_minor, currency, { sign: true }),
                })}
              />
            </span>
          {/if}
        </span>
      </div>
      {#if open}
        <div class="mo-pays">
          <TransactionList transactions={item.payments} {currency} />
        </div>
      {/if}
    </li>
  {/each}
</ul>

<!-- Transactions behind a line. With `onPick`, each one is a button. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { MonthTransaction } from '../../lib/api/client';
  import { shortDay } from '../../lib/dates';
  import { t } from '../../lib/i18n/index.svelte';
  import { money } from '../../lib/money';
  import { amount, initials } from '../../lib/month/text';
  import Amount from '../../lib/ui/Amount.svelte';

  let {
    transactions,
    currency,
    suggested = null,
    disabled = false,
    after,
    onPick,
  }: {
    transactions: MonthTransaction[];
    currency: string;
    /** The id of the credit that may be a salary. */
    suggested?: string | null;
    disabled?: boolean;
    /** What can be done with each one, under its amount. */
    after?: Snippet<[MonthTransaction]>;
    onPick?: (transaction: MonthTransaction) => void;
  } = $props();
</script>

{#snippet content(tx: MonthTransaction)}
  <span class="lrow__lead" aria-hidden="true">{initials(tx)}</span>
  <span class="lrow__body">
    <span class="lrow__title d-block">
      {tx.name || '—'}
      {#if tx.main_income}
        <span class="chip chip--ok">{t('month.main_income')}</span>
      {:else if tx.id === suggested}
        <span class="chip chip--warn">{t('month.maybe_salary')}</span>
      {/if}
    </span>
    <span class="lrow__meta d-block">
      {tx.account} · {shortDay(tx.booked_on)}{#if tx.instalment}
        · {t('cards.inst_line', {
          number: tx.instalment.number,
          count: tx.instalment.count,
        })}{/if}
    </span>
  </span>
  <span class="lrow__trail amount" class:amount--in={tx.amount_minor > 0}>
    {#if onPick}
      {amount(tx.amount_minor, currency, { sign: true })}
    {:else}
      <Amount value={money(tx.amount_minor, currency, { sign: true })} />
      {#if after}<span class="d-block">{@render after(tx)}</span>{/if}
    {/if}
  </span>
{/snippet}

<ul class="list">
  {#each transactions as tx (`${tx.id} ${tx.instalment?.number ?? ''}`)}
    {#if onPick}
      <li>
        <button type="button" class="lrow" {disabled} onclick={() => onPick(tx)}>
          {@render content(tx)}
        </button>
      </li>
    {:else}
      <li class="lrow">{@render content(tx)}</li>
    {/if}
  {/each}
</ul>

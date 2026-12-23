<!-- The two sides of what may be one transfer, side by side. -->
<script lang="ts">
  import type { ReviewTransaction } from '../../lib/api/client';
  import { shortDay } from '../../lib/dates';
  import { sideAmount, sideText } from '../../lib/review';

  let {
    debit,
    credit,
    nameOf,
  }: {
    debit: ReviewTransaction;
    credit: ReviewTransaction;
    nameOf: (account: string) => string;
  } = $props();
</script>

{#snippet side(tx: ReviewTransaction)}
  <div>
    <span class="overline">{nameOf(tx.account_id)} · {shortDay(tx.booked_on)}</span>
    <b class="amount">{sideAmount(tx)}</b>
    <span>{sideText(tx)}</span>
  </div>
{/snippet}

<div class="rv-pair">
  {@render side(debit)}
  <span class="rv-pair__to" aria-hidden="true">→</span>
  {@render side(credit)}
</div>

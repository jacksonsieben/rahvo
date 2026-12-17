<!-- The amount of a transaction, large. -->
<script lang="ts">
  import type { Transaction } from '../../lib/api/client';
  import { money } from '../../lib/money';
  import Amount from '../../lib/ui/Amount.svelte';

  let { tx }: { tx: Transaction } = $props();
</script>

<p class="mo-detail__fig amount" class:amount--in={tx.flow === 'income'}>
  <Amount value={money(tx.amount_minor, tx.currency, { sign: true })} />
</p>

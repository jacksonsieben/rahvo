<!-- The amount: first and largest, with its currency in front. -->
<script lang="ts">
  import { moneyParts, typedMoney } from '../../lib/money';
  import Field from './Field.svelte';

  let {
    value = $bindable(),
    label,
    currency,
    error,
  }: { value: string; label: string; currency: string; error?: string | undefined } = $props();

  const symbol = $derived(moneyParts(0, currency).currency);
</script>

<Field id="entry-amount" {label} {error}>
  {#snippet control(props)}
    <span class="en-amount d-block" style="--cur: {symbol.length}">
      <span class="en-amount__cur" aria-hidden="true">{symbol}</span>
      <input
        {...props}
        inputmode="decimal"
        autocomplete="off"
        placeholder={typedMoney(0, currency)}
        bind:value
      />
    </span>
  {/snippet}
</Field>

<!-- A sum written out: label and amount; the last row is the result. -->
<script lang="ts">
  import Amount from '../../lib/ui/Amount.svelte';

  let {
    rows,
  }: {
    /** `plain` is for a value that is not an amount, which is never hidden. */
    rows: { label: string; value: string; plain?: boolean; total?: boolean }[];
  } = $props();
</script>

<dl class="mo-sum">
  {#each rows as row, i (i)}
    <div class:is-total={row.total}>
      <dt>{row.label}</dt>
      <dd class="amount">
        {#if row.plain}{row.value}{:else}<Amount value={row.value} />{/if}
      </dd>
    </div>
  {/each}
</dl>

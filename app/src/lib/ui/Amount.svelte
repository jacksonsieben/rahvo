<!--
  A figure. With "Hide amounts" on it shows •••• until it is tapped, and a
  second tap hides it again. `decorative` is for figures inside a preview that
  readers skip: they stay out of the tab order.
-->
<script lang="ts">
  import { t } from '../i18n/index.svelte';
  import { prefs } from '../prefs.svelte';

  let {
    value,
    class: cls = '',
    decorative = false,
  }: { value: string; class?: string; decorative?: boolean } = $props();

  let shown = $state(false);
</script>

{#if prefs.hideAmounts}
  <button
    type="button"
    class="amount-mask {cls}"
    tabindex={decorative ? -1 : undefined}
    aria-pressed={shown}
    aria-label={shown ? value : t('amounts.hidden')}
    onclick={() => (shown = !shown)}
  >
    {shown ? value : '••••'}
  </button>
{:else}
  <span class={cls}>{value}</span>
{/if}

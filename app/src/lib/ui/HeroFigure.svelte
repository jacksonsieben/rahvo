<!-- The one figure of a screen, drawn in the matrix; •••• while amounts are hidden. -->
<script lang="ts">
  import { text as draw } from '../dm';
  import { t } from '../i18n/index.svelte';
  import { money, moneyParts } from '../money';
  import { HIDDEN } from '../month/text';
  import { prefs } from '../prefs.svelte';
  import Svg from './Svg.svelte';

  let { minor, currency }: { minor: number; currency: string } = $props();

  const parts = $derived(moneyParts(minor, currency));
</script>

{#if prefs.hideAmounts}
  <span class="figure mo-hero__hidden" role="img" aria-label={t('amounts.hidden')}>
    {HIDDEN}
  </span>
{:else}
  <span class="figure" role="img" aria-label={money(minor, currency)}>
    <span class="figure__cur">
      <Svg svg={draw(parts.sign + parts.currency, { height: '22px' })} />
    </span>
    <span class="figure__int">
      <Svg svg={draw(parts.units, { height: '44px', shape: 'square' })} />
    </span>
    {#if parts.decimals}
      <span class="figure__dec"><Svg svg={draw(parts.decimals, { height: '22px' })} /></span>
    {/if}
  </span>
{/if}

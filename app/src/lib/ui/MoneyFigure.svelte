<!-- An amount drawn in the matrix: the one figure a screen is about. -->
<script lang="ts">
  import { text as draw } from '../dm';
  import { t } from '../i18n/index.svelte';
  import { money, moneyParts } from '../money';
  import { HIDDEN } from '../month/text';
  import { prefs } from '../prefs.svelte';
  import Svg from './Svg.svelte';

  let {
    minor,
    currency,
    height = 44,
  }: {
    minor: number;
    currency: string;
    /** Of the units, in pixels; the rest is half as tall. */
    height?: number;
  } = $props();

  const parts = $derived(moneyParts(minor, currency));
  const small = $derived(`${height / 2}px`);
</script>

{#if prefs.hideAmounts}
  <span class="figure mo-hero__hidden" role="img" aria-label={t('amounts.hidden')}>{HIDDEN}</span>
{:else}
  <span class="figure" role="img" aria-label={money(minor, currency)}>
    <span class="figure__cur">
      <Svg svg={draw(parts.sign + parts.currency, { height: small })} />
    </span>
    <span class="figure__int">
      <Svg svg={draw(parts.units, { height: `${height}px`, shape: 'square' })} />
    </span>
    {#if parts.decimals}
      <span class="figure__dec"><Svg svg={draw(parts.decimals, { height: small })} /></span>
    {/if}
  </span>
{/if}

<!-- The two sides of a transfer, the account that sent the money first. -->
<script lang="ts">
  import { shortDay } from '../../lib/dates';
  import { t } from '../../lib/i18n/index.svelte';
  import { money } from '../../lib/money';
  import type { Side, Sides } from '../../lib/month/text';
  import Amount from '../../lib/ui/Amount.svelte';

  let { sides }: { sides: Sides } = $props();
</script>

{#snippet side({ account, booked_on, amount_minor, currency }: Side)}
  <div>
    <span class="overline">{account}{booked_on ? ` · ${shortDay(booked_on)}` : ''}</span>
    {#if amount_minor !== null}
      <b class="amount"><Amount value={money(amount_minor, currency, { sign: true })} /></b>
    {:else}
      <span>{t('month.side_unseen')}</span>
    {/if}
  </div>
{/snippet}

<div class="rv-pair">
  {@render side(sides.from)}
  <span class="rv-pair__to" aria-hidden="true">→</span>
  {@render side(sides.to)}
</div>

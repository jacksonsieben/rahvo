<!-- Movements of an investment account's cash, and what each is for the month. -->
<script lang="ts">
  import type { InvestmentMovement } from '../../lib/api/client';
  import { shortDay } from '../../lib/dates';
  import { movementMark, movementMeta, movementName } from '../../lib/investments';
  import { money } from '../../lib/money';
  import Amount from '../../lib/ui/Amount.svelte';
  import Svg from '../../lib/ui/Svg.svelte';

  let { movements, currency }: { movements: InvestmentMovement[]; currency: string } = $props();
</script>

<div class="card card--flush">
  <ul class="list">
    {#each movements as movement (movement.id)}
      {@const { amount_minor: minor, counts } = movement}
      <li class="lrow">
        <span class="lrow__lead"><Svg svg={movementMark(movement)} /></span>
        <span class="lrow__body">
          <span class="lrow__title d-block">{movementName(movement)}</span>
          <span class="lrow__meta d-block">
            {shortDay(movement.booked_on)} · {movementMeta(movement)}
          </span>
        </span>
        <span class="lrow__trail amount" class:amount--in={minor > 0 && counts === 'inside'}>
          <Amount value={money(minor, currency, { sign: true })} />
        </span>
      </li>
    {/each}
  </ul>
</div>

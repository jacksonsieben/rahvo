<!-- The purchases of a statement booked whole: which one is paid in instalments? -->
<script lang="ts">
  import type { StatementLine } from '../../lib/api/client';
  import { shortDay } from '../../lib/dates';
  import { TINT } from '../../lib/dm';
  import { t } from '../../lib/i18n/index.svelte';
  import { mark } from '../../lib/month/cascade';
  import { amount } from '../../lib/month/text';
  import Svg from '../../lib/ui/Svg.svelte';

  let {
    lines,
    currency,
    onPick,
  }: {
    lines: readonly StatementLine[];
    currency: string;
    onPick: (line: StatementLine) => void;
  } = $props();

  // The largest first: they are the ones people split.
  const whole = $derived(
    lines
      .filter((line) => !line.instalment && line.amount_minor < 0)
      .sort((a, b) => a.amount_minor - b.amount_minor),
  );
</script>

{#if whole.length > 0}
  <p class="small muted">{t('cards.split_which')}</p>
  <div class="card card--flush">
    <ul class="list">
      {#each whole as line (line.id)}
        <li>
          <button class="lrow" type="button" onclick={() => onPick(line)}>
            <span class="lrow__lead"><Svg svg={mark('quarter', TINT.quarter)} /></span>
            <span class="lrow__body">
              <span class="lrow__title d-block">{line.name || '—'}</span>
              <span class="lrow__meta d-block">{shortDay(line.on)}</span>
            </span>
            <span class="lrow__trail">
              <span class="amount">{amount(line.amount_minor, currency, { sign: true })}</span>
            </span>
          </button>
        </li>
      {/each}
    </ul>
  </div>
{:else}
  <p>{t('cards.split_none')}</p>
{/if}

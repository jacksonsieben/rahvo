<!-- How far the first sync of a Trading 212 account is, step by step. -->
<script lang="ts">
  import type { Account, FirstSync } from '../../lib/api/client';
  import { TINT } from '../../lib/dm';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { money } from '../../lib/money';
  import { mark } from '../../lib/month/cascade';
  import { stepText } from '../../lib/trading212';
  import Amount from '../../lib/ui/Amount.svelte';
  import Svg from '../../lib/ui/Svg.svelte';

  let { first, account }: { first: FirstSync; account: Account | undefined } = $props();

  const STEP_MARK = {
    done: mark('square', TINT.circle),
    running: mark('half', TINT.half),
    waiting: mark('ring', 'var(--ink-3)'),
    failed: mark('diamond', TINT.diamond),
  };
</script>

<section class="stack-sm" aria-labelledby="t212-first">
  <h3 class="overline" id="t212-first">{t('t212.first_sync')}</h3>
  <ol class="iv-runs">
    {#each first.steps as step (step.part)}
      <li class="iv-run iv-run--{step.state}">
        <Svg svg={STEP_MARK[step.state]} />
        <span>
          <b>{t(`t212.part_${step.part}`)}</b>
          <span>
            {#if step.part === 'value' && step.state === 'done' && account?.investment}
              <Amount value={money(account.balance_minor ?? 0, account.currency)} /> ·
              {tn('t212.holdings', account.investment.holdings)}
            {:else}
              {stepText(step)}
            {/if}
          </span>
        </span>
      </li>
    {/each}
  </ol>
  <p class="small muted">{t('t212.first_text')}</p>
</section>

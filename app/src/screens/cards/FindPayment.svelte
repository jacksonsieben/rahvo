<!-- The credits that reached a card after a statement closed: which one paid it? -->
<script lang="ts">
  import type { Account, Statement } from '../../lib/api/client';
  import { shortDay } from '../../lib/dates';
  import { TINT } from '../../lib/dm';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { nameOf } from '../../lib/entry/draft';
  import { t } from '../../lib/i18n/index.svelte';
  import { mark } from '../../lib/month/cascade';
  import { amount } from '../../lib/month/text';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';
  import Svg from '../../lib/ui/Svg.svelte';

  let {
    desk,
    account,
    statement,
    onDone,
  }: { desk: Desk; account: Account; statement: Statement; onDone: () => void } = $props();

  const credits = $derived(
    desk.transactions.filter(
      (tx) =>
        tx.account_id === account.id &&
        !tx.deleted &&
        tx.amount_minor > 0 &&
        tx.flow !== 'transfer' &&
        tx.booked_on > statement.closes_on,
    ),
  );

  async function pick(id: string) {
    if (await desk.markPayment(id)) onDone();
  }
</script>

{#if credits.length > 0}
  <p class="small muted">{t('cards.find_text')}</p>
  <div class="card card--flush">
    <ul class="list">
      {#each credits as tx (tx.id)}
        <li>
          <button class="lrow" type="button" disabled={desk.busy} onclick={() => pick(tx.id)}>
            <span class="lrow__lead"><Svg svg={mark('circle', TINT.circle)} /></span>
            <span class="lrow__body">
              <span class="lrow__title d-block">{nameOf(tx) || '—'}</span>
              <span class="lrow__meta d-block">{shortDay(tx.booked_on)}</span>
            </span>
            <span class="lrow__trail">
              <span class="amount">{amount(tx.amount_minor, tx.currency, { sign: true })}</span>
            </span>
          </button>
        </li>
      {/each}
    </ul>
  </div>
{:else}
  <p>{t('cards.find_none', { day: shortDay(statement.closes_on) })}</p>
{/if}
{#if desk.failed}<ErrorBanner message={desk.failed} />{/if}

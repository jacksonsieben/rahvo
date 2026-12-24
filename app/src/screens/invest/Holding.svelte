<!--
  One holding: what it is worth, what it cost, and how it got there. Its buys
  and sells are no transactions: they are only here.
-->
<script lang="ts">
  import type { Api, Holding, HoldingHistory } from '../../lib/api/client';
  import { isoDay } from '../../lib/dates';
  import { errorText } from '../../lib/errors';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { currencyName, fillMeta, price, quantity } from '../../lib/investments';
  import { money } from '../../lib/money';
  import { mark } from '../../lib/month/cascade';
  import { amount } from '../../lib/month/text';
  import { fullDay } from '../../lib/trading212';
  import Amount from '../../lib/ui/Amount.svelte';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';
  import Svg from '../../lib/ui/Svg.svelte';
  import MovementList from './MovementList.svelte';

  let {
    api,
    account,
    holding,
    currency,
  }: { api: Api; account: string; holding: Holding; currency: string } = $props();

  /** How many buys and sells show before asking for the rest. */
  const FIRST = 5;
  const DIVIDENDS = 4;

  let history = $state.raw<HoldingHistory | null>(null);
  let error = $state('');
  let all = $state(false);

  const ticker = $derived(holding.ticker);
  const foreign = $derived(holding.price_currency !== currency);
  const fills = $derived(history?.fills ?? []);
  const shown = $derived(all ? fills : fills.slice(0, FIRST));

  $effect(() => {
    let current = true;
    history = null;
    error = '';
    all = false;
    api.holding(account, ticker).then(
      (answer) => {
        if (current) history = answer;
      },
      (e: unknown) => {
        if (current) error = errorText(e);
      },
    );
    return () => (current = false);
  });
</script>

<p class="mo-detail__fig amount">
  <Amount value={money(holding.value_minor, currency)} />
</p>
<dl class="en-fields">
  <div>
    <dt>{t('invest.quantity')}</dt>
    <dd class="num"><Amount value={quantity(holding.quantity)} /></dd>
  </div>
  <div>
    <dt>{t('invest.price')}</dt>
    <dd>
      <span class="num">{price(holding.price, holding.price_currency)}</span>
      {#if foreign}
        · {t('invest.price_in', { currency: currencyName(holding.price_currency) })}
      {/if}
    </dd>
  </div>
  <div>
    <dt>{t('invest.cost')}</dt>
    <dd class="num"><Amount value={money(holding.cost_minor, currency)} /></dd>
  </div>
  {#if holding.isin}
    <div>
      <dt>ISIN</dt>
      <dd class="num">{holding.isin}</dd>
    </div>
  {/if}
  {#if holding.held_since}
    <div>
      <dt>{t('invest.held_since')}</dt>
      <dd>{fullDay(holding.held_since)}</dd>
    </div>
  {/if}
</dl>
{#if foreign}
  <p class="small muted">
    {t('invest.foreign', {
      currency: currencyName(currency),
      value: amount(holding.value_minor, currency),
    })}
  </p>
{/if}

{#if error}
  <ErrorBanner message={error} />
{:else if history}
  <section class="stack-sm" aria-labelledby="holding-fills">
    <h3 class="overline" id="holding-fills">{t('invest.fills')}</h3>
    <div class="card card--flush">
      <ul class="list">
        {#each shown as fill (fill.id)}
          {@const bought = fill.side === 'buy'}
          <li class="lrow">
            <span class="lrow__lead">
              <Svg svg={mark(bought ? 'triangle' : 'circle', 'var(--ink-2)')} />
            </span>
            <span class="lrow__body">
              <span class="lrow__title d-block">
                {t(fill.corporate ? 'invest.corporate' : bought ? 'invest.buy' : 'invest.sell')}
              </span>
              <span class="lrow__meta d-block">
                {fillMeta(fill, isoDay(new Date(fill.at)), currency)}
              </span>
            </span>
            {#if !fill.corporate}
              <span class="lrow__trail amount">
                <Amount value={money(fill.amount_minor, currency, { sign: true })} />
              </span>
            {/if}
          </li>
        {:else}
          <li class="lrow"><span class="lrow__body en-foot">{t('invest.no_fills')}</span></li>
        {/each}
      </ul>
    </div>
    {#if fills.length > shown.length}
      <button class="mo-act" type="button" onclick={() => (all = true)}>
        {tn('invest.more_fills', fills.length - shown.length)}
      </button>
    {/if}
    <p class="small muted">{t('invest.fills_foot')}</p>
  </section>
  {#if history.dividends.length > 0}
    <section class="stack-sm" aria-labelledby="holding-dividends">
      <h3 class="overline" id="holding-dividends">{t('invest.holding_dividends')}</h3>
      <MovementList movements={history.dividends.slice(0, DIVIDENDS)} {currency} />
    </section>
  {/if}
{:else}
  <p class="sr-only" role="status">{t('app.loading')}</p>
{/if}

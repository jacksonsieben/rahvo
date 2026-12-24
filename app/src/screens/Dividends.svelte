<!-- What an investment account was paid in a year, and kept: dividends and interest. -->
<script lang="ts">
  import { ApiError, type Api, type DividendYear } from '../lib/api/client';
  import { t } from '../lib/i18n/index.svelte';
  import { money } from '../lib/money';
  import { go } from '../lib/router.svelte';
  import Amount from '../lib/ui/Amount.svelte';
  import Failed from './entry/Failed.svelte';
  import MovementList from './invest/MovementList.svelte';
  import Sum from './month/Sum.svelte';

  let {
    api,
    account,
    today,
  }: {
    api: Api;
    account: string;
    /** The day it is for the person: "2026-12-18". */
    today: string;
  } = $props();

  let data = $state.raw<DividendYear | null>(null);
  let error = $state.raw<unknown>(null);
  // svelte-ignore state_referenced_locally
  let year = $state(Number(today.slice(0, 4)));
  let asked = 0;

  async function load(): Promise<void> {
    const mine = ++asked;
    try {
      const answer = await api.dividends(account, year);
      if (mine !== asked) return;
      data = answer;
      error = null;
    } catch (e) {
      if (mine !== asked) return;
      if (e instanceof ApiError && e.status === 404) go('/accounts', { replace: true });
      else error = e;
    }
  }

  $effect(() => {
    void year;
    void load();
  });

  const rows = $derived.by(() => {
    if (!data) return [];
    const { holdings, interest_minor, currency } = data;
    const figure = (minor: number) => money(minor, currency, { sign: true });
    return [
      ...holdings.map(({ name, amount_minor }) => ({ label: name, value: figure(amount_minor) })),
      ...(interest_minor !== 0
        ? [{ label: t('invest.interest'), value: figure(interest_minor) }]
        : []),
    ];
  });
</script>

{#if error}<Failed {error} onRetry={load} />{/if}

{#if data}
  {@const { currency, total_minor, payments, years } = data}
  <div class="en-one stack-lg en-screen">
    <section class="card" aria-labelledby="received">
      <div class="row row--between">
        <h2 class="overline" id="received">{t('invest.received', { year: data.year })}</h2>
        {#if years.length > 1}
          <select class="input iv-year" aria-label={t('invest.year')} bind:value={year}>
            {#each years as one (one)}<option value={one}>{one}</option>{/each}
          </select>
        {/if}
      </div>
      <p class="mo-detail__fig amount" class:amount--in={total_minor > 0}>
        <Amount value={money(total_minor, currency, { sign: true })} />
      </p>
      {#if rows.length > 0}
        <Sum {rows} />
      {/if}
      <p class="mo-detail__foot">{t('invest.dividends_foot')}</p>
    </section>
    <section aria-labelledby="payments">
      <div class="section-title"><h2 id="payments">{t('invest.payments')}</h2></div>
      {#if payments.length > 0}
        <MovementList movements={payments} {currency} />
      {:else}
        <div class="card">
          <p class="small muted">{t('invest.no_payments', { year: data.year })}</p>
        </div>
      {/if}
    </section>
  </div>
{:else if !error}
  <p class="sr-only" role="status">{t('app.loading')}</p>
{/if}

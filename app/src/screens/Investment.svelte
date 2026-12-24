<!--
  One investment account: what it is worth, whether its cash adds up, what was
  put in and taken out, its value week by week, what it holds and what moved
  last. A holding, or the sum behind a cash that is off, opens beside it on a
  wide screen and in a sheet on a phone.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { ApiError, type Api, type Connection, type InvestmentAccount } from '../lib/api/client';
  import { canSync } from '../lib/banks';
  import { isoDay, monthName } from '../lib/dates';
  import { TINT } from '../lib/dm';
  import type { Desk } from '../lib/entry/desk.svelte';
  import { errorText } from '../lib/errors';
  import { t } from '../lib/i18n/index.svelte';
  import { currencyName, times } from '../lib/investments';
  import { money } from '../lib/money';
  import { mark } from '../lib/month/cascade';
  import { amount } from '../lib/month/text';
  import { go, navigate, type Path } from '../lib/router.svelte';
  import { failureText, keyEnded, moment, warning } from '../lib/trading212';
  import Amount from '../lib/ui/Amount.svelte';
  import ErrorBanner from '../lib/ui/ErrorBanner.svelte';
  import DotFigure from '../lib/ui/DotFigure.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import Sheet from '../lib/ui/Sheet.svelte';
  import Svg from '../lib/ui/Svg.svelte';
  import FirstSteps from './accounts/FirstSteps.svelte';
  import Trading212Connection from './accounts/Trading212Connection.svelte';
  import Trading212Form from './accounts/Trading212Form.svelte';
  import Failed from './entry/Failed.svelte';
  import CashOff from './invest/CashOff.svelte';
  import HoldingPanel from './invest/Holding.svelte';
  import MovementList from './invest/MovementList.svelte';
  import WorthChart from './invest/WorthChart.svelte';
  import Sum from './month/Sum.svelte';

  let { api, desk, account }: { api: Api; desk: Desk; account: string } = $props();

  let data = $state.raw<InvestmentAccount | null>(null);
  let connections = $state.raw<Connection[] | null>(null);
  let error = $state.raw<unknown>(null);
  let now = $state(new Date());
  let asked = 0;

  /** What is open beside the account: a holding, by its ticker, or the cash check. */
  let shown = $state<{ holding: string } | 'cash' | null>(null);
  let replacing = $state<Connection | null>(null);
  let keying = $state(false);
  let syncing = $state(false);
  let syncError = $state('');

  const wide = new MediaQuery('(min-width: 1100px)');

  const row = $derived(desk.accountOf(account));
  const connection = $derived(connections?.find(({ id }) => id === row?.connection_id) ?? null);
  const first = $derived(connection?.trading212?.first_sync ?? null);
  const warned = $derived(connection ? warning(connection, isoDay(now)) : null);
  /** Nothing new is read, so what it was worth is the last thing known. */
  const stopped = $derived(connections !== null && (!connection || keyEnded(connection)));
  const currency = $derived(data?.currency ?? 'EUR');
  const worth = $derived(data?.worth ?? null);
  const check = $derived(data?.cash_check ?? null);
  const net = $derived(data ? data.put_in_minor - data.taken_out_minor : 0);
  const since = $derived(data?.history_start ?? data?.over_time[0]?.on ?? null);
  const holding = $derived.by(() => {
    const open = shown;
    if (open === null || open === 'cash') return null;
    return data?.holdings.find(({ ticker }) => ticker === open.holding) ?? null;
  });
  const panel = $derived(
    holding ? 'holding' : shown === 'cash' && check?.off_minor ? 'cash' : null,
  );
  const dividends = $derived<Path>(`/accounts/${account}/dividends`);

  const figures = (minor: number, sign = false) => money(minor, currency, { sign });
  const share = (minor: number) =>
    worth && worth.invested_minor > 0 ? Math.round((minor / worth.invested_minor) * 100) : 0;

  async function load(): Promise<void> {
    const mine = ++asked;
    try {
      const [answer, all] = await Promise.all([api.investment(account), api.connections()]);
      if (mine !== asked) return;
      data = answer;
      connections = all;
      error = null;
    } catch (e) {
      if (mine !== asked) return;
      // Another person's, one kept by hand, or one that is no more.
      if (e instanceof ApiError && e.status === 404) go('/accounts', { replace: true });
      else error = e;
    }
    now = new Date();
  }

  const reload = () => Promise.all([load(), desk.load()]);

  /** What it is worth now, if it was read again. */
  async function refresh() {
    try {
      const { refreshed } = await api.refreshValues();
      if (refreshed > 0) await reload();
    } catch {
      // What it was worth before is still there.
    }
  }

  onMount(() => {
    void load();
    void refresh();
  });

  function visible() {
    if (document.hidden) return;
    void load();
    void refresh();
  }

  // A first sync takes minutes: how far it is, until it ends.
  $effect(() => {
    if (!first) return;
    const tick = setInterval(() => void reload(), 2000);
    return () => clearInterval(tick);
  });

  function replaceKey(of: Connection) {
    replacing = of;
    keying = true;
  }

  async function sync() {
    if (!connection || syncing) return;
    syncing = true;
    syncError = '';
    try {
      await api.sync(connection.id);
      await reload();
    } catch (e) {
      syncError = errorText(e);
    } finally {
      syncing = false;
    }
  }
</script>

<svelte:document onvisibilitychange={visible} />

{#snippet connected()}
  {#if connection}
    <Trading212Connection
      {api}
      {connection}
      account={row}
      most={4}
      onChanged={reload}
      onReplace={replaceKey}
    />
  {:else if connections}
    <p class="small muted">{t('invest.no_connection')}</p>
    <a class="mo-act" href="/accounts" onclick={(e) => navigate(e, '/accounts')}>
      {t('invest.to_accounts')}
    </a>
  {/if}
{/snippet}

{#snippet panelHead(id: string)}
  <div>
    <p class="overline">{holding ? holding.symbol : t('invest.check')}</p>
    <h2 {id}>
      {#if holding}
        {holding.name}
      {:else if check}
        {t('invest.check_title', { amount: amount(Math.abs(check.off_minor), currency) })}
      {/if}
    </h2>
  </div>
{/snippet}

{#snippet panelBody()}
  {#if holding}
    <HoldingPanel {api} {account} {holding} {currency} />
  {:else if check}
    <CashOff {check} {currency} {now} />
    {#if syncError}<ErrorBanner message={syncError} />{/if}
    {#if connection && !keyEnded(connection)}
      <button
        class="btn btn--secondary btn--block"
        type="button"
        disabled={syncing || !!first || !canSync(connection, now)}
        onclick={sync}
      >
        {t(syncing ? 'sync.syncing' : 'sync.now')}
      </button>
      {#if connection.sync_again_at && !canSync(connection, now)}
        <p class="small muted">
          {t('t212.again_at', { time: moment(connection.sync_again_at, now) })}
        </p>
      {/if}
    {/if}
  {/if}
{/snippet}

{#if error}<Failed {error} onRetry={load} />{/if}

{#if data}
  <div class="mo en-screen">
    <div class="stack-lg">
      {#if warned && connection}
        {@const of = connection}
        <div class="banner banner--{warned.tone}" role="status">
          <Icon name="info" />
          <div class="stack-sm">
            <div><b>{warned.title}</b> {warned.text}</div>
            <button class="mo-act" type="button" onclick={() => replaceKey(of)}>
              {t(warned.action)}
            </button>
          </div>
        </div>
      {:else if connection?.last_error}
        <div class="banner banner--warn" role="note">
          <Icon name="info" />
          <div>{failureText(connection.last_error)}</div>
        </div>
      {/if}

      {#if first}<div class="card"><FirstSteps {first} account={row} /></div>{/if}

      {#if worth}
        <section class="card hero mo-hero iv-hero" aria-labelledby="worth">
          <div class="mo-hero__btn">
            <h2 class="overline" id="worth">
              {t(stopped ? 'invest.worth_known' : 'invest.worth_now', {
                time: moment(worth.read_at, now),
              })}
            </h2>
            <span class="mo-hero__fig">
              <DotFigure minor={worth.total_minor} {currency} height={44} />
            </span>
          </div>
          <ul class="mo-hero__facts">
            <li><b>{amount(worth.cash_minor, currency)}</b> {t('invest.cash')}</li>
            <li><b>{amount(worth.invested_minor, currency)}</b> {t('invest.invested')}</li>
          </ul>
        </section>
      {:else if !first}
        <div class="card"><p class="small muted">{t('t212.not_read')}</p></div>
      {/if}

      {#if check?.off_minor}
        <div class="banner banner--warn" role="status">
          <Icon name="info" />
          <div class="stack-sm">
            <div>
              <b>
                {t('invest.cash_off', { amount: amount(Math.abs(check.off_minor), currency) })}
              </b>
              {t('invest.cash_off_text', {
                reported: amount(check.reported_minor, currency),
                expected: amount(check.reported_minor - check.off_minor, currency),
              })}
            </div>
            <button class="mo-act" type="button" onclick={() => (shown = 'cash')}>
              {t('invest.cash_around')}
            </button>
          </div>
        </div>
      {:else if check && !stopped}
        <p class="iv-ok">
          <Svg svg={mark('square', TINT.circle)} />
          {t('invest.cash_matches', { time: moment(check.checked_at, now) })}
        </p>
      {/if}

      {#if worth}
        <section aria-labelledby="iv-money">
          <div class="section-title"><h2 id="iv-money">{t('invest.money')}</h2></div>
          <div class="card">
            <Sum
              rows={[
                { label: t('invest.put_in'), value: figures(data.put_in_minor) },
                { label: t('invest.taken_out'), value: figures(0 - data.taken_out_minor) },
                { label: t('invest.net'), value: figures(net), total: true },
              ]}
            />
            <div class="iv-worth">
              <Sum
                rows={[
                  { label: t('invest.worth'), value: figures(worth.total_minor) },
                  { label: t('invest.cost_held'), value: figures(worth.cost_minor) },
                ]}
              />
            </div>
            <p class="mo-detail__foot">{t('invest.money_foot')}</p>
          </div>
        </section>

        {#if since && data.over_time.length > 0}
          <section aria-labelledby="iv-time">
            <div class="section-title"><h2 id="iv-time">{t('invest.over_time')}</h2></div>
            <div class="card">
              <WorthChart
                points={data.over_time}
                {currency}
                worth={worth.total_minor}
                putIn={net}
                {since}
              />
            </div>
          </section>
        {/if}

        <section aria-labelledby="iv-holdings">
          <div class="section-title">
            <h2 id="iv-holdings">{t('invest.holdings')}</h2>
            <span class="amount"><Amount value={figures(worth.invested_minor)} /></span>
          </div>
          {#if data.holdings.length > 0}
            <div class="card card--flush">
              <ul class="list">
                {#each data.holdings as held (held.ticker)}
                  <li>
                    <button
                      type="button"
                      class="lrow en-row"
                      aria-current={holding?.ticker === held.ticker ? 'true' : undefined}
                      onclick={() => (shown = { holding: held.ticker })}
                    >
                      <span class="lrow__lead iv-tk" aria-hidden="true">{held.symbol}</span>
                      <span class="lrow__body">
                        <span class="lrow__title d-block">{held.name}</span>
                        <span class="lrow__meta d-block">
                          {t('invest.holding_meta', {
                            times: times(held.quantity, held.price, held.price_currency),
                            cost: amount(held.cost_minor, currency),
                          })}
                        </span>
                      </span>
                      <span class="lrow__trail">
                        <span class="amount d-block">{amount(held.value_minor, currency)}</span>
                        <span class="iv-share d-block">{share(held.value_minor)}%</span>
                      </span>
                    </button>
                  </li>
                {/each}
              </ul>
            </div>
            <p class="en-foot iv-foot">
              {t('invest.holdings_foot', {
                currency: currencyName(currency),
                time: moment(worth.read_at, now),
              })}
            </p>
          {:else}
            <div class="card"><p class="small muted">{t('invest.no_holdings')}</p></div>
          {/if}
        </section>
      {/if}

      <section aria-labelledby="iv-moves">
        <div class="section-title">
          <h2 id="iv-moves">
            {t('invest.movements', {
              month: monthName(data.movements[0]?.booked_on ?? isoDay(now)),
            })}
          </h2>
        </div>
        {#if data.movements.length > 0}
          <MovementList movements={data.movements} {currency} />
        {:else}
          <div class="card"><p class="small muted">{t('invest.no_movements')}</p></div>
        {/if}
        <p class="en-foot iv-foot">
          <a href={dividends} onclick={(e) => navigate(e, dividends)}>{t('invest.dividends')}</a>
          ·
          <a href="/transactions" onclick={(e) => navigate(e, '/transactions')}>
            {t('invest.all_transactions')}
          </a>
        </p>
      </section>

      {#if !wide.current}<div class="card stack iv-conn">{@render connected()}</div>{/if}
    </div>

    {#if wide.current}
      <aside class="mo-aside" aria-label={t('invest.panel')}>
        {#if panel}
          <div class="en-form">
            <div class="en-head">
              {@render panelHead('iv-panel-title')}
              <button
                class="icon-btn"
                type="button"
                aria-label={t('sheet.close')}
                onclick={() => (shown = null)}
              >
                ✕
              </button>
            </div>
            {@render panelBody()}
          </div>
        {:else}
          <div class="stack iv-conn">
            {#if data.holdings.length > 0}<p class="small muted">{t('invest.choose')}</p>{/if}
            {@render connected()}
          </div>
        {/if}
      </aside>
    {/if}
  </div>

  {#if !wide.current}
    <Sheet
      bind:open={() => panel !== null, (open) => open || (shown = null)}
      id="investment"
      reading
    >
      {#snippet header()}{@render panelHead('investment-title')}{/snippet}
      {@render panelBody()}
    </Sheet>
  {/if}
  <Trading212Form bind:open={keying} {api} {replacing} onDone={() => void reload()} />
{:else if !error}
  <p class="sr-only" role="status">{t('app.loading')}</p>
{/if}

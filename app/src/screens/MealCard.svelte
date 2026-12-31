<!--
  An Edenred meal card (docs/spec/10-edenred.md): what is on it, whether it still
  syncs, the movements since the last top-up with the balance after each, and
  what they are in the month. Which card is in the address. A movement, or the
  connection, is beside it on a wide screen.
-->
<script lang="ts">
  import { MediaQuery } from 'svelte/reactivity';
  import type { Api, Connection, SyncRun, Transaction } from '../lib/api/client';
  import type { Connections } from '../lib/connections.svelte';
  import { dayRange, shortDay } from '../lib/dates';
  import { TINT } from '../lib/dm';
  import {
    catchingUp,
    gapText,
    isMealCard,
    isReading,
    isStale,
    isTopUp,
    movementsOf,
    receiptTime,
    sinceTopUp,
    stateOf,
    type CatchingUp,
  } from '../lib/edenred';
  import type { Desk, Mode } from '../lib/entry/desk.svelte';
  import { nameOf } from '../lib/entry/draft';
  import { shapeOf, whatFor } from '../lib/entry/text';
  import { locale, t } from '../lib/i18n/index.svelte';
  import { money } from '../lib/money';
  import { mark } from '../lib/month/cascade';
  import { amount } from '../lib/month/text';
  import { navigate, query } from '../lib/router.svelte';
  import { moment } from '../lib/trading212';
  import DotFigure from '../lib/ui/DotFigure.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import Svg from '../lib/ui/Svg.svelte';
  import EdenredConnection from './accounts/EdenredConnection.svelte';
  import EdenredForm from './accounts/EdenredForm.svelte';
  import EdenredNotice from './accounts/EdenredNotice.svelte';
  import Failed from './entry/Failed.svelte';
  import Panel from './entry/Panel.svelte';
  import Sum from './month/Sum.svelte';

  let {
    api,
    desk,
    banks,
    onRetry,
  }: { api: Api; desk: Desk; banks: Connections; onRetry: () => void } = $props();

  const MODES: Mode[] = [
    'tx',
    'pick-category',
    'offer-category',
    'ignore-tx',
    'refund-tx',
    'between-tx',
    'undo-transfer',
    'edit-rule',
  ];

  const wide = new MediaQuery('(min-width: 1100px)');

  const id = $derived(query('id') ?? '');
  const account = $derived(desk.accounts.find((one) => one.id === id && isMealCard(one)));
  const connection = $derived(
    banks.list.find((one) => one.id === account?.connection_id && one.provider === 'edenred'),
  );

  let now = $state(new Date());
  let runs = $state.raw<SyncRun[]>([]);
  let signing = $state(false);
  let renews = $state.raw<Connection | null>(null);
  let after = $state.raw<CatchingUp | null>(null);

  $effect(() => {
    const tick = setInterval(() => (now = new Date()), 30_000);
    return () => clearInterval(tick);
  });

  const connectionId = $derived(connection?.id);
  // Again after each sync, whoever asked for it.
  const lastTry = $derived(
    [connection?.synced_at, connection?.last_error, connection?.sync_again_at].join(),
  );
  $effect(() => {
    void lastTry;
    if (!connectionId) {
      runs = [];
      return;
    }
    let current = true;
    api.runs(connectionId).then(
      (answer) => {
        if (current) runs = answer;
      },
      () => {
        // The rest works without them.
      },
    );
    return () => (current = false);
  });

  async function reload() {
    await Promise.all([desk.load(), banks.load(api)]);
    now = new Date();
  }

  // The first sync and the one after signing in again run at the server.
  const reading = $derived(connection ? isReading([connection], after, now) : false);
  $effect(() => {
    if (!reading) return;
    const tick = setInterval(() => void reload(), 2000);
    return () => clearInterval(tick);
  });

  function visible() {
    if (!document.hidden) void reload();
  }

  function signIn(of: Connection) {
    renews = of;
    signing = true;
  }

  async function signedIn() {
    if (renews) after = catchingUp(renews, new Date());
    await reload();
    desk.toast = { text: t('ed.signed_in'), undo: null };
  }

  function showRuns() {
    const runs_ = document.getElementById('ed-runs');
    runs_?.scrollIntoView?.({ block: 'center' });
    runs_?.focus();
  }

  const state_ = $derived(connection ? stateOf(connection, now) : null);
  const currency = $derived(account?.currency ?? 'EUR');
  const movements = $derived(movementsOf(id, desk.transactions));
  const since = $derived(sinceTopUp(movements));
  const synced = $derived(connection?.synced_at ?? null);

  const caption = $derived.by(() => {
    if (!synced) return t('ed.balance_last');
    const time = moment(synced, now);
    return t(!state_ || isStale(state_) ? 'ed.balance_known' : 'ed.balance_at', { time });
  });

  /** What the card did in the open month. */
  const month = $derived.by(() => {
    const period = desk.open?.period;
    if (!period) return null;
    const inside = movements.filter(
      ({ booked_on, flow }) =>
        booked_on >= period.start && booked_on <= period.end && flow !== 'ignored',
    );
    const sum = (some: Transaction[]) => some.reduce((all, tx) => all + tx.amount_minor, 0);
    return {
      topUps: sum(inside.filter(isTopUp)),
      purchases: sum(inside.filter((tx) => !isTopUp(tx))),
    };
  });

  function about(tx: Transaction): string {
    const code = tx.meal_card?.mcc;
    const suggested = desk.categoryOf(tx.suggestion?.category ?? null)?.name;
    const category =
      desk.categoryOf(tx.category)?.name ??
      (suggested ? t('category.maybe', { name: suggested }) : t('category.none'));
    const plain = tx.flow === 'expense' && tx.amount_minor < 0;
    return [
      shortDay(tx.booked_on),
      plain ? category : whatFor(tx, desk.items, desk.start),
      code && `MCC ${code}`,
      tx.meal_card && receiptTime(tx.meal_card.at),
    ]
      .filter(Boolean)
      .join(' · ');
  }
</script>

<svelte:document onvisibilitychange={visible} />

{#snippet connected()}
  {#if account && connection}
    <EdenredConnection
      {api}
      {connection}
      {account}
      {runs}
      {now}
      onChanged={reload}
      onSignIn={signIn}
    />
  {:else}
    <p class="small muted">{t('ed.not_connected')}</p>
    <a class="mo-act" href="/accounts" onclick={(e) => navigate(e, '/accounts')}>
      {t('invest.to_accounts')}
    </a>
  {/if}
{/snippet}

{#snippet idle()}<div class="stack iv-conn">{@render connected()}</div>{/snippet}

{#if desk.error}<Failed error={desk.error} {onRetry} />{/if}

{#if account}
  <div class="mo en-screen">
    <p class="topbar__sub mo-sub">
      {`${t('ed.meal_card')} · Edenred`.toLocaleUpperCase(locale())}
    </p>
    <div class="stack-lg">
      {#if connection}
        <EdenredNotice
          {api}
          {connection}
          {now}
          {runs}
          onSignIn={signIn}
          onChanged={reload}
          onWhy={showRuns}
        />
      {/if}
      {#if connection && !account.shared}
        <div class="banner" role="note">
          <Icon name="info" />
          <div>{t('ed.row_gone')}</div>
        </div>
      {/if}
      {#if state_ === 'first'}
        <div class="banner" role="status">
          <Icon name="sync" />
          <div><b>{t('ed.first_sync')}</b> {t('ed.reading')}</div>
        </div>
      {/if}

      {#if account.gaps.length > 0}
        <div class="banner banner--warn" role="note">
          <Icon name="info" />
          <div>
            {#each account.gaps as gap (gap.from + gap.to + gap.reason)}
              <div>
                <b>{t('ed.gap', { days: dayRange(gap.from, gap.to) })}</b>
                {#if gap.unexplained_minor}
                  {t('ed.gap_amount', {
                    amount: amount(gap.unexplained_minor, currency, { sign: true }),
                  })}
                {/if}
                {gapText(gap)}
              </div>
            {/each}
          </div>
        </div>
      {/if}
      {#if account.balance_off_minor}
        <div class="banner banner--warn" role="note">
          <Icon name="info" />
          <div>
            {t('ed.off', { amount: amount(Math.abs(account.balance_off_minor), currency) })}
          </div>
        </div>
      {:else if state_ === 'synced' && account.gaps.length === 0}
        <p class="iv-ok">
          <Svg svg={mark('square', TINT.circle)} />
          {t('ed.matches')}
        </p>
      {/if}

      {#if account.balance_minor !== null}
        <section class="card hero mo-hero iv-hero" aria-labelledby="ed-balance">
          <div class="mo-hero__btn">
            <h2 class="overline" id="ed-balance">{caption}</h2>
            <span class="mo-hero__fig">
              <DotFigure minor={account.balance_minor} {currency} height={44} />
            </span>
          </div>
          {#if since.topUp}
            <ul class="mo-hero__facts">
              <li>
                <b>{amount(since.topUp.amount_minor, currency, { sign: true })}</b>
                {t('ed.topped_up', { day: shortDay(since.topUp.booked_on) })}
              </li>
              <li><b>{amount(since.spent, currency)}</b> {t('ed.spent_since')}</li>
            </ul>
          {/if}
        </section>
      {/if}

      <section aria-labelledby="ed-moves">
        <div class="section-title">
          <h2 id="ed-moves">{t(since.topUp ? 'ed.movements_since' : 'ed.movements')}</h2>
        </div>
        {#if since.shown.length > 0}
          <div class="card card--flush">
            <ul class="list">
              {#each since.shown as tx (tx.id)}
                <li>
                  <button
                    type="button"
                    class="lrow en-row"
                    class:en-off={tx.flow === 'ignored'}
                    data-row={tx.id}
                    aria-current={desk.id === tx.id ? 'true' : undefined}
                    onclick={() => desk.show('tx', tx.id)}
                  >
                    <span class="lrow__lead"><Svg svg={shapeOf(tx, desk.items)} /></span>
                    <span class="lrow__body">
                      <span class="lrow__title d-block">
                        {isTopUp(tx) ? t('ed.top_up') : nameOf(tx)}
                      </span>
                      <span class="lrow__meta d-block">{about(tx)}</span>
                    </span>
                    <span class="lrow__trail">
                      <span class="amount d-block" class:amount--in={tx.flow === 'income'}>
                        {amount(tx.amount_minor, tx.currency, { sign: true })}
                      </span>
                      {#if tx.meal_card}
                        <span class="iv-share d-block">
                          {amount(tx.meal_card.balance_minor, tx.currency)}
                        </span>
                      {/if}
                    </span>
                  </button>
                </li>
              {/each}
            </ul>
          </div>
          <p class="en-foot iv-foot">
            {t('ed.foot')}
            {#if account.history_start}
              {t('ed.history', { day: shortDay(account.history_start) })}
            {/if}
            <a href="/transactions" onclick={(e) => navigate(e, '/transactions')}>
              {t('invest.all_transactions')}
            </a>
          </p>
        {:else}
          <div class="card"><p class="small muted">{t('ed.none')}</p></div>
        {/if}
      </section>

      {#if month}
        <section aria-labelledby="ed-month">
          <div class="section-title"><h2 id="ed-month">{t('ed.in_month')}</h2></div>
          <div class="card">
            {#if account.tracked}
              <Sum
                rows={[
                  {
                    label: t('ed.month_top_up'),
                    value: money(month.topUps, currency, { sign: true }),
                  },
                  { label: t('ed.month_purchases'), value: money(month.purchases, currency) },
                ]}
              />
              {#if account.balance_minor !== null}
                <p class="mo-detail__foot">
                  {t('ed.month_foot', { amount: amount(account.balance_minor, currency) })}
                </p>
              {/if}
            {:else}
              <p class="small muted">{t('ed.month_untracked')}</p>
            {/if}
          </div>
        </section>
      {/if}

      {#if !wide.current}<div class="card stack iv-conn">{@render connected()}</div>{/if}
    </div>

    <Panel {api} {desk} modes={MODES} {idle} />
  </div>
  <EdenredForm bind:open={signing} {api} {renews} onDone={() => void signedIn()} />
{:else if desk.loaded}
  <p class="en-foot" role="status">{t('ed.not_found')}</p>
{:else if !desk.error}
  <p class="sr-only" role="status">{t('app.loading')}</p>
{/if}

<!--
  Every transaction, by day: the ones the bank reported and the ones written
  by hand, which can be edited and deleted.
-->
<script lang="ts">
  import type { Api, Transaction } from '../lib/api/client';
  import type { Desk, Mode } from '../lib/entry/desk.svelte';
  import { nameOf } from '../lib/entry/draft';
  import { dayHeading, isInside, movement, shapeOf, whatFor } from '../lib/entry/text';
  import { locale, t } from '../lib/i18n/index.svelte';
  import { money } from '../lib/money';
  import { amount } from '../lib/month/text';
  import { navigate } from '../lib/router.svelte';
  import Amount from '../lib/ui/Amount.svelte';
  import EmptyState from '../lib/ui/EmptyState.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import Svg from '../lib/ui/Svg.svelte';
  import Failed from './entry/Failed.svelte';
  import NoTransactions from './entry/NoTransactions.svelte';
  import Panel from './entry/Panel.svelte';

  let { api, desk, onRetry }: { api: Api; desk: Desk; onRetry: () => void } = $props();

  const MODES: Mode[] = [
    'new-tx',
    'edit-tx',
    'tx',
    'delete-tx',
    'ignore-tx',
    'refund-tx',
    'undo-transfer',
    'edit-rule',
  ];

  let query = $state('');
  let showDeleted = $state(false);

  const canWrite = $derived(desk.handAccounts.length > 0);
  const deleted = $derived(desk.transactions.filter((tx) => tx.deleted).length);
  const none = $derived(deleted === desk.transactions.length);

  const forWhat = (tx: Transaction) =>
    isInside(tx, desk.accounts) ? t('invest.not_counted') : whatFor(tx, desk.items, desk.start);

  const about = (tx: Transaction) =>
    [
      movement(tx, desk.accounts) ??
        `${desk.accountOf(tx.account_id)?.name ?? ''} · ${forWhat(tx)}`,
      tx.deleted && t('transactions.deleted'),
    ]
      .filter(Boolean)
      .join(' · ');

  function matches(tx: Transaction, wanted: string): boolean {
    // Hidden amounts are dots here too: a search must not reveal them.
    const figure = amount(tx.amount_minor, tx.currency, { sign: true });
    const what = forWhat(tx);
    const text = `${nameOf(tx)} ${what} ${movement(tx, desk.accounts) ?? ''} ${figure}`;
    return text.toLowerCase().includes(wanted);
  }

  const days = $derived.by(() => {
    const wanted = query.trim().toLowerCase();
    const groups: { day: string; transactions: Transaction[] }[] = [];
    const found = desk.transactions
      .filter((tx) => (showDeleted || !tx.deleted) && matches(tx, wanted))
      .sort((a, b) => b.booked_on.localeCompare(a.booked_on));
    for (const tx of found) {
      const last = groups.at(-1);
      if (last?.day === tx.booked_on) last.transactions.push(tx);
      else groups.push({ day: tx.booked_on, transactions: [tx] });
    }
    return groups;
  });
</script>

{#snippet idle()}
  {#if canWrite && desk.open}
    <p class="overline">{t('month.free_now')}</p>
    <p class="mo-detail__fig amount">
      <Amount value={money(desk.open.cascade.free_now_minor, desk.currency)} />
    </p>
  {/if}
  <p class="small muted">
    {t(canWrite ? 'transactions.choose_or_write' : 'transactions.choose')}
  </p>
{/snippet}

{#snippet keep()}
  <p class="en-foot">
    {t('transactions.keep_ask')}
    <a href="/accounts" onclick={(e) => navigate(e, '/accounts')}>{t('transactions.keep_link')}</a>
  </p>
{/snippet}

{#if desk.error}<Failed error={desk.error} {onRetry} />{/if}

{#if desk.loaded && none && !canWrite}
  <NoTransactions />
  {@render keep()}
{:else if desk.loaded}
  <div class="mo stack-lg en-screen">
    <p class="topbar__sub mo-sub">{t('transactions.all_accounts').toLocaleUpperCase(locale())}</p>

    <div class="stack-lg">
      {#if none}
        <section class="card lattice">
          <EmptyState
            art="list"
            title={t('transactions.empty_title')}
            text={t('transactions.first_text')}
          >
            {#snippet actions()}
              <button class="btn" type="button" onclick={() => desk.show('new-tx')}>
                {t('transactions.new')}
              </button>
            {/snippet}
          </EmptyState>
        </section>
      {:else}
        <div class="field__control">
          <input
            class="input en-search"
            type="search"
            placeholder={t('transactions.search')}
            aria-label={t('transactions.search_label')}
            bind:value={query}
          />
          <span class="icon-btn" style="left: 0; right: auto; pointer-events: none">
            <Icon name="search" />
          </span>
        </div>
      {/if}
      {#if !canWrite}{@render keep()}{/if}

      <section class="en-days" aria-label={t('transactions.list')}>
        {#each days as { day, transactions } (day)}
          <h2 class="en-day">{dayHeading(day, desk.today(), desk.yesterday)}</h2>
          <div class="card card--flush">
            <ul class="list">
              {#each transactions as tx (tx.id)}
                <li>
                  <button
                    type="button"
                    class="lrow en-row"
                    class:en-void={tx.deleted}
                    class:en-off={tx.flow === 'ignored'}
                    data-row={tx.id}
                    aria-current={desk.id === tx.id ? 'true' : undefined}
                    onclick={() => desk.show('tx', tx.id)}
                  >
                    <span class="lrow__lead"><Svg svg={shapeOf(tx, desk.items)} /></span>
                    <span class="lrow__body">
                      <span class="lrow__title d-block">{nameOf(tx)}</span>
                      <span class="lrow__meta d-block">
                        {#if tx.manual}
                          <span class="en-hand" role="img" aria-label={t('transactions.by_hand')}>
                            <Icon name="pen" />
                          </span>
                        {/if}
                        {about(tx)}
                      </span>
                    </span>
                    <span class="lrow__trail">
                      {#if tx.transfer}
                        <!-- Neither gained nor spent: the line under the name says where it went. -->
                        <span class="amount amount--transfer">
                          {amount(Math.abs(tx.amount_minor), tx.currency)}
                        </span>
                      {:else}
                        <span class="amount" class:amount--in={tx.flow === 'income'}>
                          {amount(tx.amount_minor, tx.currency, { sign: true })}
                        </span>
                      {/if}
                    </span>
                  </button>
                </li>
              {/each}
            </ul>
          </div>
        {:else}
          {#if !none}<p class="en-foot" role="status">{t('transactions.no_match')}</p>{/if}
        {/each}
        {#if deleted > 0}
          <div class="en-more">
            <button class="mo-act" type="button" onclick={() => (showDeleted = !showDeleted)}>
              {showDeleted
                ? t('transactions.hide_deleted')
                : t('transactions.show_deleted', { count: deleted })}
            </button>
          </div>
        {/if}
      </section>
    </div>

    <Panel {api} {desk} modes={MODES} {idle} />
  </div>
{:else if !desk.error}
  <p class="sr-only" role="status">{t('app.loading')}</p>
{/if}

<!--
  Every transaction, by day: the ones the bank reported and the ones written
  by hand, which can be edited and deleted.
-->
<script lang="ts">
  import type { Api, Transaction } from '../lib/api/client';
  import type { Desk, Mode } from '../lib/entry/desk.svelte';
  import { familyOf, kindFor } from '../lib/categories';
  import { askedOf, setBy } from '../lib/category-rules';
  import { nameOf } from '../lib/entry/draft';
  import { dayHeading, isInside, isRefund, movement, shapeOf, whatFor } from '../lib/entry/text';
  import { locale, t, tn } from '../lib/i18n/index.svelte';
  import { money } from '../lib/money';
  import { amount } from '../lib/month/text';
  import { navigate } from '../lib/router.svelte';
  import Amount from '../lib/ui/Amount.svelte';
  import EmptyState from '../lib/ui/EmptyState.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import Svg from '../lib/ui/Svg.svelte';
  import Chip from './categories/Chip.svelte';
  import Options from './categories/Options.svelte';
  import Failed from './entry/Failed.svelte';
  import NoTransactions from './entry/NoTransactions.svelte';
  import Panel from './entry/Panel.svelte';

  let { api, desk, onRetry }: { api: Api; desk: Desk; onRetry: () => void } = $props();

  const MODES: Mode[] = [
    'new-tx',
    'edit-tx',
    'tx',
    'pick-category',
    'offer-category',
    'pick-for-several',
    'delete-tx',
    'ignore-tx',
    'refund-tx',
    'between-tx',
    'undo-transfer',
    'split-tx',
    'plan',
    'end-plan',
    'correct-instalment',
    'edit-rule',
  ];

  let query = $state('');
  let showDeleted = $state(false);

  const canWrite = $derived(desk.handAccounts.length > 0);
  const deleted = $derived(desk.transactions.filter((tx) => tx.deleted).length);
  const none = $derived(deleted === desk.transactions.length);

  const forWhat = (tx: Transaction) =>
    isInside(tx, desk.accounts) ? t('invest.not_counted') : whatFor(tx, desk.items, desk.start);

  /** The category the list is filtered by, if it is by one. */
  const chosen = $derived(desk.categoryOf(desk.filter));
  const children = $derived(
    familyOf(desk.categories, desk.filter)
      .slice(1)
      .map((id) => desk.categoryOf(id)?.name)
      .join(', '),
  );
  const loading = $derived(chosen !== undefined && desk.inCategory === null);

  /** What can have a category says so with a chip; the rest says what it is. */
  const hasChip = (tx: Transaction) => kindFor(tx) !== null && !tx.deleted;

  /** The rows are ticked, not opened. */
  const selecting = $derived(desk.picked !== null);
  const isPicked = (tx: Transaction) => desk.picked?.includes(tx.id) ?? false;

  const about = (tx: Transaction) => {
    const account = desk.accountOf(tx.account_id)?.name;
    const what = forWhat(tx);
    const said =
      !hasChip(tx) || tx.main_income || isInside(tx, desk.accounts) || isRefund(tx, desk.items);
    return [
      movement(tx, desk.accounts) ?? [account, said && what].filter(Boolean).join(' · '),
      tx.deleted && t('transactions.deleted'),
    ]
      .filter(Boolean)
      .join(' · ');
  };

  function matches(tx: Transaction, wanted: string): boolean {
    // Hidden amounts are dots here too: a search must not reveal them.
    const figure = amount(tx.amount_minor, tx.currency, { sign: true });
    const what = forWhat(tx);
    const category = desk.categoryOf(tx.category)?.name ?? '';
    const text = `${nameOf(tx)} ${category} ${what} ${movement(tx, desk.accounts) ?? ''} ${figure}`;
    return text.toLowerCase().includes(wanted);
  }

  const days = $derived.by(() => {
    const wanted = query.trim().toLowerCase();
    const groups: { day: string; transactions: Transaction[] }[] = [];
    const found = desk.listed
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

{#snippet chip(tx: Transaction)}
  {@const asked = askedOf(tx)}
  <Chip
    category={desk.categoryOf(asked?.category ?? tx.category)}
    ask={asked !== null}
    tag={setBy(tx)}
  />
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
      {#if !none}
        <div class="ca-filters" role="group" aria-label={t('transactions.show')}>
          <button
            type="button"
            class="en-quick"
            aria-pressed={desk.filter === 'all'}
            onclick={() => desk.showOnly('all')}
          >
            {t('transactions.show_all')}
          </button>
          <button
            type="button"
            class="en-quick"
            aria-pressed={desk.filter === 'none'}
            onclick={() => desk.showOnly('none')}
          >
            {t('category.none')} · {desk.uncategorised.length}
          </button>
          <label class="ca-filter-cat" class:is-on={chosen !== undefined}>
            <span class="sr-only">{t('category.title')}</span>
            <select
              class="input"
              value={chosen?.id ?? ''}
              onchange={(e) => desk.showOnly(e.currentTarget.value || 'all')}
            >
              <option value="">{t('category.pick')}</option>
              {#each ['expense', 'income'] as const as kind (kind)}
                <Options
                  categories={desk.categories}
                  {kind}
                  current={chosen?.kind === kind ? chosen.id : null}
                />
              {/each}
            </select>
          </label>
        </div>
        {#if children}
          <p class="en-foot">{t('transactions.with_children', { names: children })}</p>
        {/if}
      {/if}
      {#if !canWrite}{@render keep()}{/if}

      {#if desk.picked}
        {@const mixed = desk.pickedKinds.length > 1}
        <div class="ca-selbar" role="region" aria-label={t('transactions.selection')}>
          <span role="status">{tn('transactions.selected', desk.picked.length)}</span>
          <button
            class="btn"
            type="button"
            disabled={desk.picked.length === 0 || mixed}
            onclick={() => desk.show('pick-for-several')}
          >
            {t('transactions.categorise')}
          </button>
          <button class="btn btn--ghost" type="button" onclick={() => desk.select(false)}>
            {t('transactions.stop_selecting')}
          </button>
        </div>
        {#if mixed}<p class="en-foot" role="status">{t('category.bulk_mixed')}</p>{/if}
      {/if}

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
                    role={selecting ? 'checkbox' : undefined}
                    aria-checked={selecting ? isPicked(tx) : undefined}
                    aria-current={desk.id === tx.id ? 'true' : undefined}
                    disabled={selecting && !hasChip(tx)}
                    onclick={() => (selecting ? desk.tick(tx.id) : desk.show('tx', tx.id))}
                  >
                    <span class="lrow__lead">
                      {#if selecting}
                        <span class="ca-tick" class:is-on={isPicked(tx)}></span>
                      {:else}
                        <Svg svg={shapeOf(tx, desk.items)} />
                      {/if}
                    </span>
                    <span class="lrow__body">
                      <span class="lrow__title d-block">{nameOf(tx)}</span>
                      <span class="lrow__meta d-block">
                        {#if tx.manual}
                          <span class="en-hand" role="img" aria-label={t('transactions.by_hand')}>
                            <Icon name="pen" />
                          </span>
                        {/if}
                        {#if hasChip(tx)}{@render chip(tx)}{/if}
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
          {#if !none}
            <p class="en-foot" role="status">
              {#if loading}
                {t('app.loading')}
              {:else if query.trim()}
                {t('transactions.no_match')}
              {:else if desk.filter === 'none'}
                {t('transactions.none_uncategorised')}
              {:else}
                {t('transactions.none_here')}
              {/if}
            </p>
          {/if}
        {/each}
        {#if deleted > 0 && desk.filter === 'all'}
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

<!-- One transaction: what it is, what happened to it, and what can be done. -->
<script lang="ts">
  import {
    ApiError,
    type Api,
    type Transaction,
    type TransactionEvent,
  } from '../../lib/api/client';
  import { weekDay } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { countsIn, nameOf } from '../../lib/entry/draft';
  import { historyLines, isInside, isRefund, otherSide, whatFor } from '../../lib/entry/text';
  import { t } from '../../lib/i18n/index.svelte';
  import Icon from '../../lib/ui/Icon.svelte';
  import CategoryBlock from '../categories/Block.svelte';
  import Actions from './Actions.svelte';
  import Figure from './Figure.svelte';
  import Head from './Head.svelte';

  let { api, desk, tx }: { api: Api; desk: Desk; tx: Transaction } = $props();

  let events = $state.raw<TransactionEvent[]>([]);

  $effect(() => {
    if (!tx.manual) return;
    const { id } = tx;
    let current = true;
    api.transactionHistory(id).then(
      (found) => {
        if (current) events = found;
      },
      (error: unknown) => {
        // The rest of the panel needs nothing from it.
        if (!(error instanceof ApiError)) throw error;
      },
    );
    return () => (current = false);
  });

  const history = $derived(
    historyLines(events, {
      items: desk.items,
      accounts: desk.accounts,
      start: desk.start,
      today: desk.today(),
    }),
  );
  const over = $derived(
    t(tx.deleted ? 'entry.deleted_title' : tx.manual ? 'transactions.by_hand' : 'entry.from_bank'),
  );
  const inside = $derived(isInside(tx, desk.accounts));
  // A credit that counts can be the salary, or money back on something.
  const credit = $derived(
    !tx.deleted &&
      !inside &&
      !tx.main_income &&
      tx.amount_minor > 0 &&
      (tx.flow === 'income' || tx.flow === 'expense'),
  );
  /** The plan item it counts against comes from its category. */
  const byCategory = $derived(
    tx.category_item_id !== null && countsIn(tx) === tx.category_item_id && tx.flow === 'expense',
  );
  const refund = $derived(isRefund(tx, desk.items));
  /** Money in on a credit card pays its statement or gives a purchase back. */
  const onCard = $derived(desk.accountOf(tx.account_id)?.kind === 'credit_card');
  const paysCard = $derived(onCard && tx.amount_minor > 0 && tx.flow === 'transfer');
  const other = $derived(otherSide(tx, desk.accounts));
  const matchedBy = ({ auto, rule_id }: NonNullable<Transaction['transfer']>) =>
    rule_id ? 'entry.matched_rule' : auto ? 'entry.matched_auto' : 'entry.matched_you';
  const fields = $derived([
    [t('entry.date'), weekDay(tx.booked_on)],
    [t('entry.account'), desk.accountOf(tx.account_id)?.name ?? ''],
    ...(other ? [other] : []),
    [t('entry.plan'), inside ? t('invest.not_counted') : whatFor(tx, desk.items, desk.start)],
    ...(tx.transfer ? [[t('entry.matched'), t(matchedBy(tx.transfer))]] : []),
  ]);
</script>

{#snippet salary()}
  <button class="btn btn--secondary" type="button" onclick={() => desk.confirmSalary()}>
    {t('entry.is_salary')}
  </button>
{/snippet}

{#snippet apart()}
  <button
    class="btn btn--secondary"
    type="button"
    onclick={() => desk.show('undo-transfer', tx.id)}
  >
    {t('review.undo')}
  </button>
{/snippet}

{#snippet ignore()}
  <button class="btn btn--secondary" type="button" onclick={() => desk.show('ignore-tx', tx.id)}>
    {t(tx.flow === 'ignored' ? 'entry.count_again' : 'entry.ignore')}
  </button>
{/snippet}

<div class="en-form">
  <Head {desk} {over} title={nameOf(tx) || '—'} />
  <Figure {tx} />
  <CategoryBlock {desk} {tx} />
  <dl class="en-fields">
    {#each fields as [label, value] (label)}
      <div>
        <dt>{label}</dt>
        <dd>
          {value}
          {#if byCategory && label === t('entry.plan')}
            <span class="ca-sub">{t('category.from_category')}</span>
          {/if}
        </dd>
      </div>
    {/each}
  </dl>
  {#if tx.manual}
    <section>
      <p class="overline">{t('entry.history')}</p>
      <ol class="en-hist">
        {#each history as line, i (i)}
          <li
            class:is-now={i === 0 && line.kind !== 'deleted'}
            class:is-void={line.kind === 'deleted'}
          >
            {#each line.what as what, k (k)}
              {#if k > 0}<br />{/if}{what}
            {/each}
            <span>{line.at}</span>
          </li>
        {/each}
      </ol>
    </section>
    <Actions {desk}>
      {#if tx.deleted}
        <button class="btn btn--secondary" type="button" onclick={() => desk.restoreTransaction()}>
          {t('entry.restore')}
        </button>
      {:else}
        {#if tx.transfer}{@render apart()}{/if}
        {#if credit && !refund && !onCard}{@render salary()}{/if}
        <div class="en-acts__row">
          <button
            class="btn btn--secondary"
            type="button"
            onclick={() => desk.show('edit-tx', tx.id)}
          >
            {t('entry.edit')}
          </button>
          <button
            class="btn btn--danger"
            type="button"
            onclick={() => desk.show('delete-tx', tx.id)}
          >
            {t('entry.delete')}
          </button>
        </div>
      {/if}
    </Actions>
  {:else}
    <div class="banner">
      <Icon name="lock" />
      <span>{t('entry.bank_reported')}</span>
    </div>
    {#if tx.transfer}
      <Actions {desk}>
        {@render apart()}
        {#if tx.flow !== 'saving'}{@render ignore()}{/if}
      </Actions>
    {:else if tx.main_income || tx.flow === 'saving' || inside}
      <div class="en-pad"></div>
    {:else}
      <Actions {desk}>
        {#if paysCard}
          <button class="btn btn--secondary" type="button" onclick={() => desk.markRefund(null)}>
            {t('cards.is_refund')}
          </button>
          {@render ignore()}
        {:else if credit && onCard}
          <button class="btn btn--secondary" type="button" onclick={() => desk.markPayment()}>
            {t('cards.is_payment')}
          </button>
          <div class="en-acts__row">
            <button
              class="btn btn--secondary"
              type="button"
              onclick={() => desk.show('refund-tx', tx.id)}
            >
              {t('entry.refund_other')}
            </button>
            {@render ignore()}
          </div>
        {:else if credit && refund}
          <div class="en-acts__row">
            <button class="btn btn--secondary" type="button" onclick={() => desk.markIncome()}>
              {t('entry.is_income')}
            </button>
            <button
              class="btn btn--secondary"
              type="button"
              onclick={() => desk.show('refund-tx', tx.id)}
            >
              {t('entry.refund_other')}
            </button>
          </div>
          {@render ignore()}
        {:else if credit}
          {@render salary()}
          <div class="en-acts__row">
            <button
              class="btn btn--secondary"
              type="button"
              onclick={() => desk.show('refund-tx', tx.id)}
            >
              {t('entry.is_refund')}
            </button>
            {@render ignore()}
          </div>
        {:else}
          {@render ignore()}
        {/if}
      </Actions>
    {/if}
  {/if}
</div>

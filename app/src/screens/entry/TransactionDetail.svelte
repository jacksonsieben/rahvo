<!-- One transaction: what it is, what happened to it, and what can be done. -->
<script lang="ts">
  import {
    ApiError,
    type Api,
    type Transaction,
    type TransactionEvent,
  } from '../../lib/api/client';
  import { hasDays } from '../../lib/cards';
  import { weekDay } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { countsIn, nameOf } from '../../lib/entry/draft';
  import { historyLines, isInside, isRefund, otherSide, whatFor } from '../../lib/entry/text';
  import { t } from '../../lib/i18n/index.svelte';
  import { declinedOf, planCells, planMeta, planWith, statesOf } from '../../lib/instalments';
  import Icon from '../../lib/ui/Icon.svelte';
  import Svg from '../../lib/ui/Svg.svelte';
  import CategoryBlock from '../categories/Block.svelte';
  import Actions from './Actions.svelte';
  import Figure from './Figure.svelte';
  import Head from './Head.svelte';
  import Why from './Why.svelte';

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
  /** It moved to a credit card, or arrived there from another account. */
  const cardPayment = $derived(
    tx.transfer !== null &&
      (onCard || desk.accountOf(tx.transfer.account_id)?.kind === 'credit_card'),
  );
  const plan = $derived(tx.deleted ? undefined : planWith(desk.plans, tx.id));
  /** It reads like an instalment and the person said it is none. */
  const declined = $derived(tx.deleted ? undefined : declinedOf(desk.declined, tx.id));
  const account = $derived(desk.accountOf(tx.account_id));
  const splits = $derived(
    onCard &&
      !tx.deleted &&
      !plan &&
      tx.amount_minor < 0 &&
      tx.flow === 'expense' &&
      account !== undefined &&
      hasDays(account),
  );

  function split() {
    const { id, booked_on: on, currency } = tx;
    const of = { account: tx.account_id, name: nameOf(tx), minor: 0 - tx.amount_minor };
    desk.startSplit({ id, on, currency, ...of });
  }
  /** It can be said to be money between two accounts of the person's. */
  const movable = $derived(tx.flow !== 'ignored' && !plan && desk.accounts.length > 1);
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
    {t(cardPayment ? 'entry.not_card_payment' : 'review.undo')}
  </button>
{/snippet}

{#snippet between()}
  <button
    class="btn btn--secondary"
    type="button"
    disabled={desk.busy}
    onclick={() => desk.startBetween()}
  >
    {t('between.title')}
  </button>
{/snippet}

{#snippet instalments()}
  <button class="btn btn--secondary" type="button" onclick={split}>{t('cards.split')}</button>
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
  {#if plan}
    <section class="cd-in">
      <p class="overline">{t('cards.instalments')}</p>
      <p>{planMeta(plan, tx.currency)}</p>
      <Svg svg={planCells(statesOf(plan))} />
      <button class="mo-act" type="button" onclick={() => desk.show('plan', plan.id)}>
        {t('cards.see_plan')}
      </button>
    </section>
  {:else if declined}
    <section class="cd-in">
      <p class="overline">{t('cards.instalments')}</p>
      <p class="small muted">
        {t('cards.reads_like', { number: declined.number, count: declined.count })}
      </p>
      <button
        class="mo-act"
        type="button"
        disabled={desk.busy}
        onclick={() => desk.acceptInstalment(tx.id)}
      >
        {t('cards.is_instalment')}
      </button>
    </section>
  {/if}
  {#if cardPayment}<p class="small muted">{t('entry.card_payment_text')}</p>{/if}
  {#if tx.transfer?.auto}<Why {api} {tx} />{/if}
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
        {#if splits}{@render instalments()}{/if}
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
        {#if movable}{@render between()}{/if}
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
          {#if splits}{@render instalments()}{/if}
          {@render ignore()}
        {/if}
      </Actions>
    {/if}
  {/if}
</div>

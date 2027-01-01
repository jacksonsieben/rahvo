<!--
  What is behind one line: its transactions, its plan items with planned
  against actual (each opens its payments), or the sum written out. Overrun
  lists the payments of each item that went over. Beside the cascade on a wide screen,
  in a bottom sheet on a phone.
-->
<script lang="ts">
  import type { Month, MonthItem, MonthTransaction } from '../../lib/api/client';
  import { dayOfMonth, daysBetween, listOf, monthName, shortDay } from '../../lib/dates';
  import { TINT } from '../../lib/dm';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { keyOf, planCells } from '../../lib/instalments';
  import { money } from '../../lib/money';
  import { dayStrip, lineValue, mark, type LineKey } from '../../lib/month/cascade';
  import {
    amount,
    daysLine,
    carryShare,
    ending,
    expectedRange,
    isClosed,
    itemsOf,
    lineLabel,
    lineTitle,
    mainIncomeLine,
    overItems,
    sidesOf,
    title,
  } from '../../lib/month/text';
  import { comingLine } from '../../lib/rhythm';
  import { navigate } from '../../lib/router.svelte';
  import Amount from '../../lib/ui/Amount.svelte';
  import Svg from '../../lib/ui/Svg.svelte';
  import ItemList from './ItemList.svelte';
  import SidesPair from './SidesPair.svelte';
  import Sum from './Sum.svelte';
  import TransactionList from './TransactionList.svelte';

  let {
    line,
    month,
    currency,
    busy,
    heading = true,
    onOpenMonth,
    onCarry,
    onUnskip,
    onClearStart,
    onMoveStart,
    onPickSalary,
  }: {
    line: LineKey;
    month: Month;
    currency: string;
    busy: boolean;
    /** Off in a sheet, which shows the line's name in its own header. */
    heading?: boolean;
    onOpenMonth: (period: string) => void;
    onCarry: () => void;
    onUnskip: (item: MonthItem) => void;
    onClearStart: () => void;
    /** Opens the form that moves this month's start. */
    onMoveStart: () => void;
    /** "One of these is my salary", from the credits of the month. */
    onPickSalary: () => void;
  } = $props();

  const cascade = $derived(month.cascade);
  const closed = $derived(isClosed(month));
  const until = $derived(ending(month));
  const value = $derived(lineValue(line, cascade));
  const bad = $derived(
    value !== null && value < 0 && (line === 'free_now' || line === 'free_to_spend'),
  );
  const previous = $derived(month.previous);
  const items = $derived(
    line === 'fixed' || line === 'saving' || line === 'variable' ? itemsOf(month, line) : [],
  );
  const coming = $derived(closed ? [] : month.coming_next.filter(({ type }) => type === line));
  const over = $derived(overItems(month));

  /** Every saving of the period, planned or not. */
  const saved = $derived([
    ...itemsOf(month, 'saving').flatMap(({ payments }) => payments),
    ...month.other_saving,
  ]);
  const pairs = (transactions: MonthTransaction[]) =>
    transactions.flatMap((tx) => {
      const sides = sidesOf(tx, currency);
      return sides ? [{ id: tx.id, sides }] : [];
    });
  /** Money put into investments: both sides of it, and the accounts it is in. */
  const deposits = $derived(
    pairs(saved.filter(({ other_side }) => other_side?.kind === 'investment')),
  );
  const withdrawals = $derived(pairs(month.taken_from_savings));
  const invested = $derived.by(() => {
    const accounts = saved.flatMap(({ other_side }) =>
      other_side?.kind === 'investment'
        ? [{ id: other_side.account_id, name: other_side.account }]
        : [],
    );
    return accounts.filter(({ id }, i) => accounts.findIndex((one) => one.id === id) === i);
  });

  const figures = (minor: number, sign = false) => money(minor, currency, { sign });

  const why = $derived.by(() => {
    switch (line) {
      case 'carried':
        return previous
          ? t('month.why_carried', { month: monthName(previous.month) })
          : t('month.why_carried_first');
      case 'fixed':
        return t(closed ? 'month.why_fixed_closed' : 'month.why_fixed');
      case 'variable':
        return t(closed ? 'month.why_variable_closed' : 'month.why_variable');
      case 'free_now':
        if (closed) return t('month.why_result', { month: monthName(month.period.month) });
        return t(cascade.free_now_minor < 0 ? 'month.why_free_now_bad' : 'month.why_free_now');
      default:
        return t(`month.why_${line}`);
    }
  });

  const share = $derived(previous ? carryShare(month, previous, currency) : '');

  const strip = $derived.by(() => {
    const { start, day, days } = month.period;
    if (day === null) return '';
    const marks = itemsOf(month, 'fixed').flatMap(({ status, last_payment_on, due_on }) => {
      if (status !== 'paid' && status !== 'due' && status !== 'missing') return [];
      const on = status === 'paid' ? last_payment_on : due_on;
      return on ? [{ day: daysBetween(start, on) + 1, status }] : [];
    });
    return dayStrip(days, day, marks);
  });

  const salaryRule = $derived.by(() => {
    const arrived = month.main_income?.arrived_on ?? [];
    const on = month.period.expected?.on;
    if (!on || arrived.length === 0) return '';
    return tn('month.foot_salary', arrived.length, {
      on: shortDay(on),
      days: listOf(arrived.map((day) => String(dayOfMonth(day)))),
    });
  });
</script>

<div class="mo-detail">
  {#if heading}<p class="overline">{title(month)} · {lineTitle(line, month)}</p>{/if}
  <p class="mo-detail__fig amount" class:amount--bad={bad}>
    {#if value === null}
      —
    {:else}
      <Amount
        value={figures(value, line === 'income' || line === 'carried' || line === 'saving')}
      />
    {/if}
  </p>
  <p class="mo-detail__why">{why}</p>

  {#if line === 'income'}
    {#if month.income.length > 0}
      <TransactionList
        transactions={month.income}
        {currency}
        suggested={month.signals.suggestion?.transaction_id ?? null}
      />
    {/if}
    <p class="mo-detail__foot">
      {#if month.main_income}
        {mainIncomeLine(month.main_income, currency)}
      {:else}
        {t('month.no_main_income')}
      {/if}
      {#if month.income.some((credit) => !credit.main_income)}
        <button type="button" class="mo-act" disabled={busy} onclick={onPickSalary}>
          {t(month.main_income ? 'month.salary_other' : 'month.salary_pick')}
        </button>
      {/if}
    </p>
    <p class="mo-detail__foot">
      {#if month.period.start_set}
        {t('month.start_set', { day: shortDay(month.period.start) })}
        <button type="button" class="mo-act" disabled={busy} onclick={onClearStart}>
          {t('month.start_unset')}
        </button>
      {:else}
        {t('month.started_on', { month: title(month), day: shortDay(month.period.start) })}
      {/if}
      <button type="button" class="mo-act" disabled={busy} onclick={onMoveStart}>
        {t('month.move_start')}
      </button>
    </p>
    {#each month.left_invested as left (left.account_id)}
      {@const to = `/accounts/${left.account_id}/dividends` as const}
      <p class="mo-detail__foot">
        {t('month.left_invested', {
          amount: amount(left.amount_minor, currency, { sign: true }),
          month: monthName(month.period.month),
          account: left.account,
        })}
        <a href={to} onclick={(e) => navigate(e, to)}>{t('month.see_them')}</a>
      </p>
    {/each}
  {:else if line === 'carried'}
    {#if previous}
      <Sum
        rows={[
          {
            label: t('month.result_of', { month: monthName(previous.month) }),
            value: figures(previous.result_minor),
          },
          { label: t('month.share'), value: share, plain: true },
          {
            label: t('month.into', { month: monthName(month.period.month) }),
            value: figures(cascade.carried_minor ?? 0),
            total: true,
          },
        ]}
      />
      <div class="mo-detail__acts">
        {#if previous.result_minor !== 0}
          <button type="button" class="btn btn--secondary btn--block" onclick={onCarry}>
            {t('month.carry_change')}
          </button>
        {/if}
        <button
          type="button"
          class="btn btn--ghost btn--block"
          onclick={() => onOpenMonth(previous.start)}
        >
          {t('month.open_month', { month: monthName(previous.month) })}
        </button>
      </div>
      <p class="mo-detail__foot">
        {t('month.carry_recomputes', { month: monthName(previous.month) })}
      </p>
    {/if}
  {:else if line === 'fixed' || line === 'saving' || line === 'variable'}
    {#if items.length > 0}
      <ItemList {items} {month} {currency} {busy} {onUnskip} />
    {/if}
    {#if line === 'fixed' && month.instalments.length > 0}
      <ul class="list">
        {#each month.instalments as one (keyOf(one))}
          <li class="lrow">
            <span class="lrow__lead mo-lead"><Svg svg={mark('square', TINT.square)} /></span>
            <span class="lrow__body">
              <span class="lrow__title d-block">{one.name || '—'}</span>
              <span class="lrow__meta d-block cd-wrap">
                {t('month.instalment_meta', {
                  number: one.number,
                  count: one.states.length,
                  month: monthName(one.month),
                })}
              </span>
              <Svg svg={planCells(one.states)} />
            </span>
            <span class="lrow__trail amount">
              <Amount value={figures(0 - one.amount_minor)} />
            </span>
          </li>
        {/each}
      </ul>
    {/if}
    {#if line === 'saving' && month.other_saving.length > 0}
      <TransactionList transactions={month.other_saving} {currency} />
    {:else if line === 'fixed' && month.instalments.length > 0}
      <!-- The instalments are on it. -->
    {:else if items.length === 0 && month.taken_from_savings.length === 0}
      <p class="mo-detail__foot">{t('month.meta_not_planned')}.</p>
    {/if}
    {#if line === 'saving'}
      {#if month.taken_from_savings.length > 0}
        <ul class="list">
          {#each month.taken_from_savings as tx (tx.id)}
            {@const sides = sidesOf(tx, currency)}
            <li class="lrow">
              <span class="lrow__lead mo-lead"><Svg svg={mark('vbar', TINT.vbar)} /></span>
              <span class="lrow__body">
                <span class="lrow__title d-block">{t('month.taken_from_savings')}</span>
                <span class="lrow__meta d-block">
                  {#if sides}
                    {t('month.taken_meta', {
                      day: shortDay(tx.booked_on),
                      from: sides.from.account,
                      to: sides.to.account,
                    })}
                  {:else}
                    {shortDay(tx.booked_on)}
                  {/if}
                </span>
              </span>
              <span class="lrow__trail amount amount--in">
                <Amount value={figures(Math.abs(tx.amount_minor), true)} />
              </span>
            </li>
          {/each}
        </ul>
      {/if}
      {#each withdrawals as { id, sides } (id)}
        <p class="overline mo-detail__sub">{t('month.withdrawal_sides')}</p>
        <SidesPair {sides} />
      {/each}
      {#if withdrawals.length > 0}
        <p class="mo-detail__foot">{t('month.withdrawal_foot')}</p>
      {/if}
      {#each deposits as { id, sides } (id)}
        <p class="overline mo-detail__sub">{t('month.deposit_sides')}</p>
        <SidesPair {sides} />
      {/each}
      {#if deposits.length > 0}
        <p class="mo-detail__foot">
          {t('month.deposit_foot', {
            account: listOf([...new Set(deposits.map(({ sides }) => sides.to.account))]),
          })}
        </p>
      {/if}
      {#each invested as { id, name } (id)}
        <p class="mo-detail__foot">
          <a href="/accounts/{id}" onclick={(e) => navigate(e, `/accounts/${id}`)}>
            {t('month.open_account', { account: name })}
          </a>
        </p>
      {/each}
    {/if}
    {#if line === 'variable' && items.length > 0}
      <p class="cz__key">{t('month.envelope_key')}</p>
    {:else if line === 'fixed' && items.length > 0 && strip}
      <div class="mo-strip">
        <Svg svg={strip} />
        <p class="cz__key">{t('month.strip_key')}</p>
      </div>
    {/if}
    {#if coming.length > 0}
      <p class="mo-detail__foot">{comingLine(coming, currency)}</p>
    {/if}
    {#if line === 'fixed' && month.committed_next}
      {@const { count, amount_minor } = month.committed_next}
      <p class="mo-detail__foot">
        {tn('month.committed', count, { amount: amount(amount_minor, currency) })}
      </p>
    {/if}
    {#if !closed && line !== 'saving'}
      <div class="mo-detail__acts">
        <a class="btn btn--secondary btn--block" href="/plan" onclick={(e) => navigate(e, '/plan')}>
          {t('plan.edit')}
        </a>
      </div>
    {/if}
  {:else if line === 'free_to_spend'}
    <Sum
      rows={[
        { label: t('month.line_income'), value: figures(cascade.income_minor, true) },
        cascade.carried_minor === null
          ? { label: t('month.line_carried'), value: '—', plain: true }
          : { label: lineTitle('carried', month), value: figures(cascade.carried_minor, true) },
        { label: t('month.line_fixed'), value: figures(0 - cascade.fixed_minor) },
        { label: t('month.line_saving'), value: figures(0 - cascade.saving_minor) },
        { label: t('month.line_variable'), value: figures(0 - cascade.variable_minor) },
        {
          label: t('month.line_free_to_spend'),
          value: figures(cascade.free_to_spend_minor),
          total: true,
        },
      ]}
    />
  {:else if line === 'unplanned'}
    {#if month.unplanned.length > 0}
      <TransactionList transactions={month.unplanned} {currency} />
      {#if !closed}
        <div class="mo-detail__acts">
          <a
            class="btn btn--secondary btn--block"
            href="/unplanned"
            onclick={(e) => navigate(e, '/unplanned')}
          >
            {t('unplanned.see')}
          </a>
        </div>
      {/if}
    {:else}
      <p class="mo-detail__foot">
        {t(closed ? 'month.meta_nothing_closed' : 'month.meta_nothing')}.
      </p>
    {/if}
  {:else if line === 'overrun'}
    {#if over.length > 0}
      <Sum
        rows={[
          ...over.map((item) => ({
            label: `${item.name} · ${t('month.item_spent', {
              actual: amount(item.actual_minor, currency),
              planned: amount(item.planned_minor, currency),
            })}`,
            value: figures(0 - item.over_minor),
          })),
          {
            label: t('month.line_overrun'),
            value: figures(0 - cascade.overrun_minor),
            total: true,
          },
        ]}
      />
      {#each over as item (item.id)}
        {#if item.payments.length > 0}
          <p class="overline mo-detail__sub">{t('month.payments_of', { name: item.name })}</p>
          <TransactionList transactions={item.payments} {currency} />
        {/if}
      {/each}
    {:else}
      <p class="mo-detail__foot">{t('month.meta_not_over')}.</p>
    {/if}
  {:else}
    <Sum
      rows={[
        { label: t('month.line_free_to_spend'), value: figures(cascade.free_to_spend_minor) },
        { label: lineLabel('unplanned', month), value: figures(0 - cascade.unplanned_minor) },
        { label: t('month.line_overrun'), value: figures(0 - cascade.overrun_minor) },
        {
          label: lineLabel('free_now', month),
          value: figures(cascade.free_now_minor),
          total: true,
        },
      ]}
    />
    {#if until === 'late' || until === 'due'}
      <p class="mo-detail__foot">{t('month.foot_late', { range: expectedRange(month) })}</p>
    {:else if until === 'calendar'}
      <p class="mo-detail__foot">{daysLine(month, currency)}. {t('month.foot_calendar')}</p>
    {:else if until === 'salary'}
      <p class="mo-detail__foot">{daysLine(month, currency)}. {salaryRule}</p>
    {/if}
  {/if}
</div>

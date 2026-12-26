<!--
  A purchase in instalments: which statement bills each one, what is still to
  come, and ending it.
-->
<script lang="ts">
  import type { Instalment, InstalmentPlan } from '../../lib/api/client';
  import { monthName, shortDay, weekDay } from '../../lib/dates';
  import { TINT } from '../../lib/dm';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import {
    chargesIn,
    hasTheRest,
    interestText,
    isSplit,
    planCells,
    statesOf,
    sumOf,
    toCome,
  } from '../../lib/instalments';
  import { money } from '../../lib/money';
  import { mark } from '../../lib/month/cascade';
  import { amount } from '../../lib/month/text';
  import Amount from '../../lib/ui/Amount.svelte';
  import Svg from '../../lib/ui/Svg.svelte';
  import Actions from '../entry/Actions.svelte';
  import Head from '../entry/Head.svelte';

  let { desk, plan }: { desk: Desk; plan: InstalmentPlan } = $props();

  const card = $derived(desk.accountOf(plan.account_id));
  const currency = $derived(card?.currency ?? desk.currency);
  const figure = (minor: number) => amount(minor, currency);
  const split = $derived(isSplit(plan));
  const listed = $derived(plan.instalments.filter(({ state }) => state !== 'dropped'));
  const left = $derived(toCome(plan));
  const first = $derived(plan.instalments[0]);
  /** What most of them are: the first has the rounding difference. */
  const each = $derived(plan.instalments[1]?.amount_minor ?? plan.total_minor);
  /** Something is left that could be on one statement. */
  const goesOn = $derived(!plan.ended && left.length > 0);

  const fields = $derived.by(() => {
    const { bought_on, purchase_minor, total_minor, interest, ended, made_on } = plan;
    const rows: { label: string; value: string }[] = [];
    if (bought_on) rows.push({ label: t('cards.plan_bought'), value: weekDay(bought_on) });
    rows.push({
      label: t('cards.plan_purchase'),
      value:
        purchase_minor === null
          ? t('cards.plan_lines')
          : t('cards.plan_whole', { amount: figure(purchase_minor) }),
    });
    if (first)
      rows.push({
        label: t('cards.plan_first'),
        value: t('cards.plan_on', { month: monthName(first.month) }),
      });
    rows.push({
      label: t('cards.plan_counts'),
      value: t('cards.plan_fixed', { amount: figure(each) }),
    });
    if (purchase_minor !== null)
      rows.push({
        label: t('cards.plan_interest'),
        value:
          total_minor > purchase_minor
            ? figure(total_minor - purchase_minor)
            : t('cards.plan_no_interest'),
      });
    if (interest) rows.push({ label: t('cards.plan_rate'), value: interestText(interest) });
    if (ended) {
      const key = ended.why === 'refunded' ? 'cards.plan_refunded' : 'cards.plan_paid_off';
      rows.push({ label: t('cards.plan_ended'), value: t(key, { month: monthName(ended.month) }) });
    }
    rows.push({
      label: t('cards.plan_made'),
      value: t(split ? 'cards.plan_split_by' : 'cards.plan_said_by', { day: shortDay(made_on) }),
    });
    return rows;
  });

  /** What an instalment is made of, and who says so. */
  function madeOf(one: Instalment): string {
    const parts: string[] = [];
    if (one.charges) {
      const { interest, tax } = one.charges;
      const seen = interest.transaction_id !== null || tax.transaction_id !== null;
      parts.push(
        t('cards.inst_capital', { amount: figure(one.capital_minor) }),
        t('cards.inst_charges', { amount: figure(chargesIn(one)) }),
        t(seen ? 'cards.charges_from_bank' : 'cards.charges_worked_out'),
      );
    }
    if (one.by_hand) parts.push(t('cards.capital_by_you'));
    return parts.join(' · ');
  }
  /** Of the bank's own lines, and of the rest a plan ends with, there is nothing to say. */
  const corrects = (one: Instalment) => split && (plan.interest !== null || !hasTheRest(plan, one));

  function lead({ state }: Instalment): string {
    if (state === 'billed') return mark('square', TINT.square);
    if (state === 'open') return mark('half', TINT.half);
    return state === 'unseen' ? mark('square', 'var(--ink-3)') : mark('ring', 'var(--ink-3)');
  }
</script>

{#snippet inside(one: Instalment)}
  <span class="lrow__lead"><Svg svg={lead(one)} /></span>
  <span class="lrow__body">
    <span class="lrow__title d-block">
      {t('cards.inst_line', { number: one.number, count: plan.instalments.length })}
    </span>
    <span class="lrow__meta d-block">
      {t('cards.plan_on', { month: monthName(one.month) })} · {shortDay(one.on)} · {t(
        one.state === 'dropped' ? 'cards.state_billed' : `cards.state_${one.state}`,
      )}
    </span>
    {#if madeOf(one)}<span class="lrow__meta d-block">{madeOf(one)}</span>{/if}
  </span>
  <span class="lrow__trail amount">
    <Amount value={money(0 - one.amount_minor, currency)} />
  </span>
{/snippet}

<div class="en-form">
  <Head {desk} over={t('cards.plan_over', { card: card?.name ?? '' })} title={plan.name || '—'} />
  <p class="mo-detail__fig amount">
    <Amount value={money(plan.total_minor, currency)} />
    <span class="small muted">
      {t('cards.plan_in', { count: plan.instalments.length, amount: figure(each) })}
    </span>
  </p>
  <div>
    <Svg svg={planCells(statesOf(plan))} />
    <p class="cz__key">{t('cards.inst_key')}</p>
  </div>
  <dl class="en-fields">
    {#each fields as { label, value } (label)}
      <div>
        <dt>{label}</dt>
        <dd>{value}</dd>
      </div>
    {/each}
  </dl>
  <section>
    <div class="cd-stmt__row">
      <p class="overline">{t('cards.plan_statements')}</p>
      {#if left.length > 0}
        <span class="small muted amount">
          {t('cards.plan_left', { count: left.length, amount: figure(sumOf(left)) })}
        </span>
      {/if}
    </div>
    <ul class="list cd-plan">
      {#each listed as one (one.number)}
        <li>
          {#if corrects(one)}
            <button
              class="lrow"
              type="button"
              disabled={desk.busy}
              onclick={() => desk.startCorrection(one.number)}
            >
              {@render inside(one)}
            </button>
          {:else}
            <div class="lrow">{@render inside(one)}</div>
          {/if}
        </li>
      {/each}
    </ul>
    {#if split}<p class="small muted">{t('cards.correct_hint')}</p>{/if}
  </section>
  {#if split && first}
    <p class="small muted">
      {t('cards.unsplit_text', {
        amount: figure(plan.purchase_minor ?? 0),
        month: monthName(first.month),
      })}
    </p>
  {/if}
  <Actions {desk}>
    {#if goesOn}
      <button class="btn btn--secondary" type="button" onclick={() => desk.startEnd('paid_off')}>
        {t('cards.end_paid_off')}
      </button>
      <button class="btn btn--secondary" type="button" onclick={() => desk.startEnd('refunded')}>
        {t('cards.end_refunded')}
      </button>
    {:else if plan.ended}
      <button
        class="btn btn--secondary"
        type="button"
        disabled={desk.busy}
        onclick={() => desk.resumePlan()}
      >
        {t('cards.end_undo')}
      </button>
    {/if}
    <button
      class="btn btn--danger"
      type="button"
      disabled={desk.busy}
      onclick={() => desk.undoPlan()}
    >
      {t(split ? 'cards.unsplit' : 'cards.not_instalments')}
    </button>
  </Actions>
</div>

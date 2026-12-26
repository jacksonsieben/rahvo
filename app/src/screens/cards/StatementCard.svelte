<!-- One statement: where it stands, what adds up to it, what paid it and its lines. -->
<script lang="ts">
  import type { StatementDetail, StatementLine } from '../../lib/api/client';
  import { byDay, lineMark, statementTitle, statusChip } from '../../lib/cards';
  import { addDays, dayRange, monthName, shortDay, weekDay } from '../../lib/dates';
  import { TINT } from '../../lib/dm';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { versionOf } from '../../lib/entry/draft';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { chargesIn, isSplit } from '../../lib/instalments';
  import { money } from '../../lib/money';
  import { mark } from '../../lib/month/cascade';
  import { amount } from '../../lib/month/text';
  import Amount from '../../lib/ui/Amount.svelte';
  import Svg from '../../lib/ui/Svg.svelte';
  import Sum from '../month/Sum.svelte';

  let {
    desk,
    detail,
    currency,
    paidBy,
    onMove,
    onSplit,
  }: {
    desk: Desk;
    detail: StatementDetail;
    currency: string;
    /** The last day a payment of it can reach the card; null while it is open. */
    paidBy: string | null;
    /** Moves its closing date. */
    onMove: () => void;
    /** Picks one of its purchases to split in instalments. */
    onSplit: () => void;
  } = $props();

  const statement = $derived(detail.statement);
  const open = $derived(statement.status === 'open');
  const chip = $derived(statusChip(statement, detail.payments[0]?.on ?? null));

  const rows = $derived.by(() => {
    const figure = (minor: number) => money(minor, currency);
    const { purchases, carried_minor, refunds_minor, total_minor } = statement;
    const list: { label: string; value: string; total?: boolean }[] = [
      { label: tn('cards.purchases', purchases), value: figure(statement.purchases_minor) },
    ];
    if (statement.instalments > 0)
      list.push({
        label: tn('cards.inst_billed', statement.instalments),
        value: figure(statement.instalments_minor),
      });
    // `0 - 0` and not `-0`, which would print as a minus.
    if (refunds_minor !== 0)
      list.push({ label: t('cards.refunds'), value: figure(0 - refunds_minor) });
    if (carried_minor !== 0) {
      const month = monthName(addDays(statement.month, -1));
      const key = carried_minor > 0 ? 'cards.unpaid_from' : 'cards.credit_from';
      list.push({ label: t(key, { month }), value: figure(carried_minor) });
    }
    list.push({
      label: t(open ? 'cards.total_so_far' : 'cards.total'),
      value: figure(total_minor),
      total: true,
    });
    const bank = detail.bank_total_minor;
    if (bank !== null) {
      list.push({ label: t('cards.bank_says'), value: figure(bank) });
      if (bank !== total_minor)
        list.push({ label: t('cards.off'), value: figure(bank - total_minor) });
    }
    if (statement.status !== 'open' && statement.status !== 'due') {
      list.push({
        label: paidBy ? t('cards.paid_by', { day: shortDay(paidBy) }) : t('cards.paid'),
        value: figure(statement.paid_minor),
      });
      const left = statement.left_minor;
      const key = left > 0 ? 'cards.left_to_pay' : left < 0 ? 'cards.paid_over' : 'cards.left';
      list.push({ label: t(key), value: figure(Math.abs(left)), total: true });
    }
    return list;
  });

  const itemOf = (line: StatementLine) => desk.items.find(({ id }) => id === line.plan_item_id);
  /** Of a purchase booked whole: it is billed when the statement closes. */
  const splitOf = (line: StatementLine) =>
    desk.plans.find((plan) => plan.id === line.instalment?.plan_id && isSplit(plan));
  function about(line: StatementLine): string {
    if (line.instalment) {
      const { number, count } = line.instalment;
      const plan = splitOf(line);
      const bought = plan?.bought_on;
      const one = plan?.instalments.find((other) => other.number === number);
      const charges = one ? chargesIn(one) : 0;
      return [
        t('cards.inst_line', { number, count }),
        charges > 0 && t('cards.inst_charges', { amount: amount(charges, currency) }),
        bought && t('cards.inst_bought', { day: shortDay(bought) }),
        t('month.line_fixed'),
      ]
        .filter(Boolean)
        .join(' · ');
    }
    const item = itemOf(line);
    const name = item && versionOf(item, desk.start)?.name;
    const parts = [line.amount_minor > 0 ? t('cards.refund') : (name ?? t('entry.not_planned'))];
    if (line.booked_on !== line.on) {
      const days = { bought: weekDay(line.on), booked: weekDay(line.booked_on) };
      parts.push(t('cards.bought_booked', days));
    }
    return parts.join(' · ');
  }
  /** The newest transactions are at hand; an older one can't be opened here. */
  const known = (line: StatementLine) =>
    line.instalment
      ? planOf(line) !== undefined
      : desk.transactions.some(({ id }) => id === line.id);
  const planOf = (line: StatementLine) =>
    desk.plans.find(({ id }) => id === line.instalment?.plan_id);
  /** The panel a line opens is about this. */
  const idOf = (line: StatementLine) => line.instalment?.plan_id ?? line.id;
  /** A purchase can bill several at once when it was paid off early. */
  const keyOf = (line: StatementLine) => `${line.id} ${line.instalment?.number ?? ''}`;
  /** Only what is billed because the statement closes. */
  const atClosing = (day: string, lines: readonly StatementLine[]) =>
    day === statement.closes_on && lines.every((line) => splitOf(line) !== undefined);
</script>

{#snippet inside(line: StatementLine, svg: string, title: string, meta: string)}
  <span class="lrow__lead"><Svg {svg} /></span>
  <span class="lrow__body">
    <span class="lrow__title d-block">{title}</span>
    <span class="lrow__meta d-block">{meta}</span>
  </span>
  <span class="lrow__trail">
    <span class="amount" class:amount--in={line.amount_minor > 0}>
      {amount(line.amount_minor, currency, { sign: true })}
    </span>
  </span>
{/snippet}

{#snippet row(line: StatementLine, svg: string, title: string, meta: string)}
  <li>
    {#if known(line)}
      <button
        class="lrow"
        type="button"
        data-row={idOf(line)}
        aria-current={desk.id === idOf(line) ? 'true' : undefined}
        onclick={() => desk.show(line.instalment ? 'plan' : 'tx', idOf(line))}
      >
        {@render inside(line, svg, title, meta)}
      </button>
    {:else}
      <div class="lrow">{@render inside(line, svg, title, meta)}</div>
    {/if}
  </li>
{/snippet}

<section class="card cd-stmt" aria-labelledby="statement-title">
  <div class="cd-stmt__head">
    <p class="overline">
      {t('cards.statement')} · {dayRange(statement.from, statement.closes_on)}
    </p>
    <div class="cd-stmt__row">
      <h3 id="statement-title">{statementTitle(statement)}</h3>
      <span class="chip chip--{chip.kind}">{chip.text}</span>
    </div>
    <div class="cd-stmt__row">
      <span class="cd-stmt__total amount">
        <Amount value={money(statement.total_minor, currency)} />
      </span>
      <span class="small muted">
        {t(open ? 'cards.closes_due' : 'cards.closed_due', {
          day: shortDay(statement.closes_on),
          due: shortDay(statement.due_on),
        })}
      </span>
    </div>
    {#if statement.closes_on !== statement.usually_closes_on}
      <p class="small muted">
        {t('cards.usually', { day: shortDay(statement.usually_closes_on) })}
      </p>
    {/if}
  </div>
  <Sum {rows} />
  {#if detail.payments.length > 0}
    <p class="cd-day">{t('cards.payments')}</p>
    <ul class="list">
      {#each detail.payments as line (line.id)}
        {@render row(
          line,
          mark('bar', TINT.bar),
          `${line.name || '—'} · ${shortDay(line.on)}`,
          t('cards.payment_text'),
        )}
      {/each}
    </ul>
  {/if}
  {#each byDay(detail.lines) as { day, lines } (day)}
    <p class="cd-day">
      {atClosing(day, lines) ? t('cards.closing_heading', { day: shortDay(day) }) : weekDay(day)}
    </p>
    <ul class="list">
      {#each lines as line (keyOf(line))}
        {@render row(line, lineMark(line, itemOf(line)?.type), line.name || '—', about(line))}
      {/each}
    </ul>
  {:else}
    <p class="cd-empty small muted">{t('cards.no_lines')}</p>
  {/each}
  {#if !open || detail.lines.length > 0}
    <div class="cd-stmt__foot">
      {#if !open}
        <button class="mo-act" type="button" onclick={onMove}>{t('cards.move_title')}</button>
      {/if}
      {#if detail.lines.length > 0}
        <button class="mo-act" type="button" onclick={onSplit}>{t('cards.split_pick')}</button>
      {/if}
    </div>
  {/if}
</section>

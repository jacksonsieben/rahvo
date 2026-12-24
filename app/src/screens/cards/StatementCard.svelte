<!-- One statement: where it stands, what adds up to it, what paid it and its lines. -->
<script lang="ts">
  import type { StatementDetail, StatementLine } from '../../lib/api/client';
  import { byDay, lineMark, statementTitle, statusChip } from '../../lib/cards';
  import { addDays, dayRange, monthName, shortDay, weekDay } from '../../lib/dates';
  import { TINT } from '../../lib/dm';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { versionOf } from '../../lib/entry/draft';
  import { t, tn } from '../../lib/i18n/index.svelte';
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
  }: {
    desk: Desk;
    detail: StatementDetail;
    currency: string;
    /** The last day a payment of it can reach the card; null while it is open. */
    paidBy: string | null;
    /** Moves its closing date. */
    onMove: () => void;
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
  function about(line: StatementLine): string {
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
  const known = (line: StatementLine) => desk.transactions.some(({ id }) => id === line.id);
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
        data-row={line.id}
        aria-current={desk.id === line.id ? 'true' : undefined}
        onclick={() => desk.show('tx', line.id)}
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
    <p class="cd-day">{weekDay(day)}</p>
    <ul class="list">
      {#each lines as line (line.id)}
        {@render row(line, lineMark(line, itemOf(line)?.type), line.name || '—', about(line))}
      {/each}
    </ul>
  {:else}
    <p class="cd-empty small muted">{t('cards.no_lines')}</p>
  {/each}
  {#if !open}
    <div class="cd-stmt__foot">
      <button class="mo-act" type="button" onclick={onMove}>{t('cards.move_title')}</button>
    </div>
  {/if}
</section>

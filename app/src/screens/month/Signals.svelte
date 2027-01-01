<!--
  What the month points out: heavier than usual, a late salary, a bill nobody
  paid, what falls next month, what is owed on a credit card.
-->
<script lang="ts">
  import { cardQuery } from '../../lib/address';
  import type { CardSignal, Month, MonthItem } from '../../lib/api/client';
  import { dayOfMonth, monthName, nextMonth, ordinal, shortDay } from '../../lib/dates';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import type { LineKey } from '../../lib/month/cascade';
  import { amount, dayList, ending, expectedRange, incomeName } from '../../lib/month/text';
  import { setSeen, wasSeen } from '../../lib/month/seen.svelte';
  import { comingText, lateText, skipWords } from '../../lib/rhythm';
  import { navigate } from '../../lib/router.svelte';
  import Signal from './Signal.svelte';

  let {
    questions,
    month,
    currency,
    busy,
    onSelect,
    onArrived,
    onSetStart,
    onLink,
    onSkip,
    onEdit,
    onSuggestion,
  }: {
    /** How many wait in Review: their answers may change the month. */
    questions: number;
    month: Month;
    currency: string;
    busy: boolean;
    onSelect: (key: LineKey) => void;
    onArrived: () => void;
    onSetStart: () => void;
    onLink: (item: MonthItem) => void;
    onSkip: (item: MonthItem) => void;
    /** Opens the item in the plan, to change its date or how often it comes. */
    onEdit: (item: MonthItem) => void;
    onSuggestion: (transactionId: string, isSalary: boolean) => void;
  } = $props();

  const late = $derived(ending(month) === 'late');
  const heavier = $derived(month.signals.heavier);
  const suggestion = $derived(month.signals.suggestion);
  const cards = $derived(month.signals.cards);

  /** What a card's statement asks for; its purchases already counted. */
  function cardSignal({ name, statement }: CardSignal) {
    const values = {
      card: name,
      month: monthName(statement.month),
      left: amount(statement.left_minor, currency),
      day: shortDay(statement.due_on),
      free: amount(month.cascade.free_now_minor, currency),
    };
    if (statement.status === 'overdue')
      return {
        warn: true,
        title: t('cards.month_overdue_title', values),
        text: t('cards.month_overdue', values),
      };
    if (statement.rolls_over)
      return {
        warn: true,
        title: t('cards.partial_title', values),
        text: t('cards.month_partial', values),
      };
    const text = t(statement.status === 'open' ? 'cards.month_open' : 'cards.month_due', values);
    return { warn: false, title: t('cards.month_title'), text };
  }
  const missing = $derived(month.items.filter((item) => month.signals.missing.includes(item.id)));
  const coming = $derived(
    month.coming_next.filter((one) => month.signals.coming_up.includes(one.id) && !wasSeen(one)),
  );
  const any = $derived(
    late ||
      heavier !== null ||
      suggestion !== null ||
      missing.length + coming.length + cards.length + questions > 0,
  );

  /** Another date for what follows the calendar; another rhythm for the weeks. */
  function editLabel(item: MonthItem) {
    const kind = item.rhythm?.repeat?.kind;
    const weeks = kind === 'about_weeks' || kind === 'every_weeks';
    return t(weeks ? 'repeat.change' : 'repeat.move_date');
  }
</script>

{#if any}
  <div class="mo-signals">
    {#if questions > 0}
      <Signal
        warn={false}
        title={tn('review.month_title', questions)}
        text={t('review.month_text')}
      >
        {#snippet actions()}
          <a class="mo-act" href="/review" onclick={(e) => navigate(e, '/review')}>
            {t('review.month_open')}
          </a>
        {/snippet}
      </Signal>
    {/if}
    {#if heavier}
      <Signal
        title={t('month.heavier_title')}
        text={t('month.heavier_text', {
          so_far: amount(heavier.so_far_minor, currency),
          usual: amount(heavier.usual_minor, currency),
          day: heavier.day,
        })}
      >
        {#snippet actions()}
          <button type="button" class="mo-act" onclick={() => onSelect('unplanned')}>
            {t('month.see_unplanned')}
          </button>
          <button type="button" class="mo-act" onclick={() => onSelect('overrun')}>
            {t('month.see_overrun')}
          </button>
        {/snippet}
      </Signal>
    {/if}

    {#if late}
      <Signal
        title={t('month.late_title')}
        text={t('month.late_text', {
          payer: month.main_income ? incomeName(month.main_income) : t('month.main_income'),
          range: expectedRange(month),
          month: monthName(month.period.month),
        })}
      >
        {#snippet actions()}
          <button type="button" class="mo-act" onclick={onArrived}>
            {t('month.late_other_account')}
          </button>
          <button type="button" class="mo-act" onclick={onSetStart}>
            {t('month.start_title', { month: monthName(nextMonth(month.period.month)) })}
          </button>
        {/snippet}
      </Signal>
    {/if}

    {#each missing as item (item.id)}
      {@const said = lateText(item, month, currency)}
      <Signal
        title={said?.title ?? t('month.missing_title', { name: item.name })}
        text={said?.text ??
          t('month.missing_text', {
            amount: amount(item.planned_minor, currency),
            day: item.due_on ? ordinal(dayOfMonth(item.due_on)) : '—',
          })}
      >
        {#snippet actions()}
          <button type="button" class="mo-act" onclick={() => onLink(item)}>
            {t('month.link_payment')}
          </button>
          <button type="button" class="mo-act" disabled={busy} onclick={() => onSkip(item)}>
            {said ? skipWords(item, item.name, '').label : t('month.skip')}
          </button>
          {#if said}
            <button type="button" class="mo-act" onclick={() => onEdit(item)}>
              {editLabel(item)}
            </button>
          {/if}
        {/snippet}
      </Signal>
    {/each}

    {#each coming as one (one.id)}
      <Signal
        warn={false}
        shape="half"
        {...comingText(one, month, currency)}
        onClose={() => setSeen(one)}
      >
        {#snippet actions()}
          <a class="mo-act" href="/plan" onclick={(e) => navigate(e, '/plan')}>
            {t('repeat.see_plan')}
          </a>
        {/snippet}
      </Signal>
    {/each}

    {#each cards as card (card.account_id)}
      {@const query = cardQuery(card.account_id)}
      <Signal {...cardSignal(card)}>
        {#snippet actions()}
          <a class="mo-act" href="/card{query}" onclick={(e) => navigate(e, '/card', query)}>
            {t('cards.see_card')}
          </a>
        {/snippet}
      </Signal>
    {/each}

    {#if suggestion}
      <Signal
        warn={false}
        title={t('month.suggest_title')}
        text={suggestion.account
          ? t('month.suggest_text_described', {
              description: suggestion.payer,
              account: suggestion.account,
              amount: amount(suggestion.amount_minor, currency),
              days: dayList(suggestion.arrived_on.slice(0, 3)),
            })
          : t('month.suggest_text', {
              payer: suggestion.payer,
              amount: amount(suggestion.amount_minor, currency),
              days: dayList(suggestion.arrived_on.slice(0, 3)),
            })}
      >
        {#snippet actions()}
          <button
            type="button"
            class="mo-act"
            disabled={busy}
            onclick={() => onSuggestion(suggestion.transaction_id, true)}
          >
            {t('month.suggest_yes')}
          </button>
          <button
            type="button"
            class="mo-act"
            disabled={busy}
            onclick={() => onSuggestion(suggestion.transaction_id, false)}
          >
            {t('month.suggest_no')}
          </button>
        {/snippet}
      </Signal>
    {/if}
  </div>
{/if}

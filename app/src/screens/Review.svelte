<!--
  What Rahvo isn't sure about, one question at a time; under it, what has no
  category, the rules the answers made and what was said to be no transfer.
-->
<script lang="ts">
  import { tick } from 'svelte';
  import type { Api, CategoryQuestion, ReviewQuestion } from '../lib/api/client';
  import { groupTitle } from '../lib/category-rules';
  import { capital, shortDay } from '../lib/dates';
  import type { Desk, Mode } from '../lib/entry/desk.svelte';
  import { t, tn } from '../lib/i18n/index.svelte';
  import { mark } from '../lib/month/cascade';
  import { rejectedText, ruleText, shortIban, sideAmount } from '../lib/review';
  import { amount } from '../lib/month/text';
  import { rhythmName } from '../lib/rhythm';
  import EmptyState from '../lib/ui/EmptyState.svelte';
  import ErrorBanner from '../lib/ui/ErrorBanner.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import Svg from '../lib/ui/Svg.svelte';
  import Chip from './categories/Chip.svelte';
  import Failed from './entry/Failed.svelte';
  import Panel from './entry/Panel.svelte';
  import CardPayment from './review/CardPayment.svelte';
  import Instalments from './review/Instalments.svelte';
  import PlanItem from './review/PlanItem.svelte';
  import Question from './review/Question.svelte';

  let { api, desk, onRetry }: { api: Api; desk: Desk; onRetry: () => void } = $props();

  const MODES: Mode[] = ['new-rule', 'edit-rule', 'category-group', 'between-tx', 'new-item'];

  const questions = $derived(desk.questions ?? []);
  const error = $derived(desk.reviewError ?? desk.error);

  /** The question on the card, by its key: the first until another is chosen. */
  let chosen = $state<string | null>(null);
  const place = $derived(
    Math.max(
      0,
      questions.findIndex((one) => keyOf(one) === chosen),
    ),
  );
  const open = $derived(questions[place]);

  function keyOf(question: ReviewQuestion): string {
    switch (question.question) {
      case 'pair':
        return question.none.map((p) => p.debit_transaction_id + p.credit_transaction_id).join();
      case 'not_arrived':
        return question.debit.id;
      case 'own_account':
        return question.iban;
      case 'card_payment':
        return question.debits.map(({ id }) => id).join();
      case 'instalments':
        return question.transaction.id;
      case 'plan_item':
        return question.payments.map(({ id }) => id).join();
    }
  }

  const nameOf = (account: string) => desk.accountOf(account)?.name ?? '—';

  function lineOf(question: ReviewQuestion): { title: string; meta: string; amount: string } {
    if (question.question === 'own_account') {
      const [debit] = question.debits;
      return {
        title: t('review.own_account', { iban: shortIban(question.iban) }),
        meta: tn('review.own_account_sent', question.debits.length),
        amount: debit ? sideAmount(debit) : '',
      };
    }
    if (question.question === 'instalments') {
      const { transaction: tx, number, instalments } = question;
      const which = t('cards.inst_line', { number, count: instalments.length });
      return {
        title: question.name || '—',
        meta: `${t('review.line_instalments')} · ${which}`,
        amount: sideAmount(tx),
      };
    }
    if (question.question === 'plan_item') {
      const { name, repeat, amount_minor, payments } = question;
      const [newest] = payments;
      const rhythm = repeat ? rhythmName(repeat) : t('repeat.choice_month');
      return {
        title: name || '—',
        meta: `${t('review.line_plan_item')} · ${rhythm}`,
        amount: newest ? amount(-amount_minor, newest.currency) : '',
      };
    }
    if (question.question === 'card_payment') {
      const [debit] = question.debits;
      const [to] = question.account_ids;
      if (!debit || !to) return { title: '', meta: '', amount: '' };
      return {
        title: `${nameOf(debit.account_id)} → ${nameOf(to)}`,
        meta: `${t('review.line_card_payment')} · ${shortDay(debit.booked_on)}`,
        amount: sideAmount(debit),
      };
    }
    const [debit, to] =
      question.question === 'pair'
        ? [question.choices[0]?.debit, question.choices[0]?.credit.account_id]
        : [question.debit, question.account_id];
    if (!debit || !to) return { title: '', meta: '', amount: '' };
    const what = question.question === 'pair' ? 'review.line_pair' : 'review.line_not_arrived';
    return {
      title: `${nameOf(debit.account_id)} → ${nameOf(to)}`,
      meta: `${t(what)} · ${shortDay(debit.booked_on)}`,
      amount: sideAmount(debit),
    };
  }

  /** "−€10.50 in all · last 16 Dec" */
  function aboutGroup({ transactions }: CategoryQuestion): string {
    const [newest] = transactions;
    if (!newest) return '';
    // Of one payee, but maybe not of one currency.
    const totals: Record<string, number> = {};
    for (const { currency, amount_minor } of transactions)
      totals[currency] = (totals[currency] ?? 0) + amount_minor;
    const figures = Object.entries(totals).map(([currency, total]) =>
      amount(total, currency, { sign: true }),
    );
    return t('groups.meta', { amount: figures.join(' + '), day: shortDay(newest.booked_on) });
  }

  async function focusCard() {
    await tick();
    document.getElementById('review-title')?.focus();
  }

  function choose(question: ReviewQuestion) {
    chosen = keyOf(question);
    void focusCard();
  }
</script>

{#snippet idle()}
  <p class="overline">{t('rules.title')}</p>
  <p class="small muted">{t('rules.choose')}</p>
{/snippet}

{#if error}<Failed {error} {onRetry} />{/if}

{#if desk.questions && desk.loaded}
  <div class="mo stack-lg en-screen">
    <div class="stack-lg">
      {#if desk.failed && desk.mode === null}<ErrorBanner message={desk.failed} />{/if}
      {#if open}
        {#key keyOf(open)}
          {@const at = t('review.at', { at: place + 1, of: questions.length })}
          {#if open.question === 'instalments'}
            <Instalments {api} {desk} question={open} {at} onAnswered={focusCard} />
          {:else if open.question === 'plan_item'}
            <PlanItem {desk} question={open} {at} onAnswered={focusCard} />
          {:else if open.question === 'card_payment'}
            <CardPayment {api} {desk} question={open} {at} onAnswered={focusCard} />
          {:else}
            <Question {api} {desk} question={open} {at} onAnswered={focusCard} />
          {/if}
        {/key}
        <p class="en-foot">
          {t(open.question === 'plan_item' ? 'review.plan_honest' : 'review.honest')}
        </p>
      {:else}
        <section class="card lattice">
          <EmptyState art="pair" title={t('review.empty_title')} text={t('review.empty_text')} />
        </section>
      {/if}

      {#if questions.length > 1}
        <section>
          <div class="section-title"><h2>{t('review.also')}</h2></div>
          <div class="card card--flush">
            <ul class="list">
              {#each questions as question (keyOf(question))}
                {@const line = lineOf(question)}
                {#if question !== open}
                  <li>
                    <button
                      type="button"
                      class="lrow en-row rv-row"
                      onclick={() => choose(question)}
                    >
                      <span class="lrow__lead"><Svg svg={mark('diamond')} /></span>
                      <span class="lrow__body">
                        <span class="lrow__title d-block">{line.title}</span>
                        <span class="lrow__meta d-block">{line.meta}</span>
                      </span>
                      <span class="lrow__trail"><span class="amount">{line.amount}</span></span>
                    </button>
                  </li>
                {/if}
              {/each}
            </ul>
          </div>
        </section>
      {/if}

      {#if desk.groups.length > 0}
        <section>
          <div class="section-title">
            <h2>{t('groups.title')}</h2>
            <span class="badge" aria-hidden="true">{desk.groups.length}</span>
            <span class="sr-only">{tn('groups.count', desk.groups.length)}</span>
          </div>
          <p class="small muted rv-note">{t('groups.note')}</p>
          <div class="card card--flush">
            <ul class="list">
              {#each desk.groups as group (group.transactions[0]?.id)}
                {@const id = group.transactions[0]?.id ?? ''}
                {@const maybe = desk.categoryOf(group.suggestion?.category ?? null)}
                <li>
                  <button
                    type="button"
                    class="lrow en-row rv-row"
                    data-row={id}
                    aria-current={desk.id === id ? 'true' : undefined}
                    onclick={() => desk.show('category-group', id)}
                  >
                    <span class="lrow__body">
                      <span class="lrow__title d-block">
                        {groupTitle(group)}
                        {#if maybe}<Chip category={maybe} ask />{/if}
                      </span>
                      <span class="lrow__meta d-block">{aboutGroup(group)}</span>
                    </span>
                    <Icon name="chevron" class="lrow__chev" />
                  </button>
                </li>
              {/each}
            </ul>
          </div>
        </section>
      {/if}

      {#if desk.accounts.length > 1}
        <section>
          <div class="section-title">
            <h2>{t('rules.title')}</h2>
            <button class="mo-act" type="button" onclick={() => desk.show('new-rule')}>
              {t('rules.new')}
            </button>
          </div>
          <p class="small muted rv-note">
            {t(desk.rules.length > 0 ? 'rules.order' : 'rules.none')}
          </p>
          {#if desk.rules.length > 0}
            <div class="card card--flush">
              <ul class="list">
                {#each desk.rules as rule (rule.id)}
                  <li>
                    <button
                      type="button"
                      class="lrow en-row rv-row"
                      data-row={rule.id}
                      aria-current={desk.id === rule.id ? 'true' : undefined}
                      onclick={() => desk.show('edit-rule', rule.id)}
                    >
                      <span class="lrow__body">
                        <span class="lrow__title d-block">
                          {capital(ruleText(rule, desk.accounts))}
                        </span>
                        {#if rule.to_account_id}
                          <span class="lrow__meta d-block">
                            {tn('rules.matched', rule.transfers)}
                          </span>
                        {/if}
                      </span>
                    </button>
                  </li>
                {/each}
              </ul>
            </div>
          {/if}
        </section>
      {/if}

      {#if desk.rejected.length > 0}
        <section>
          <div class="section-title"><h2>{t('review.rejected')}</h2></div>
          <p class="small muted rv-note">{t('review.rejected_text')}</p>
          <div class="card card--flush">
            <ul class="list">
              {#each desk.rejected as no (no.id)}
                <li class="lrow rv-row">
                  <span class="lrow__body">
                    <span class="lrow__title d-block">{rejectedText(no, desk.accounts)}</span>
                  </span>
                  <button
                    class="mo-act"
                    type="button"
                    disabled={desk.busy}
                    onclick={() => desk.forgetRejected(no.id)}
                  >
                    {t('review.forget')}
                  </button>
                </li>
              {/each}
            </ul>
          </div>
        </section>
      {/if}
    </div>

    <Panel {api} {desk} modes={MODES} {idle} />
  </div>
{:else if !error}
  <p class="sr-only" role="status">{t('app.loading')}</p>
{/if}

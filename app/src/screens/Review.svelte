<!--
  What Rahvo isn't sure about, one question at a time; under it, the rules the
  answers made and what was said to be no transfer.
-->
<script lang="ts">
  import { tick } from 'svelte';
  import type { Api, ReviewQuestion } from '../lib/api/client';
  import { capital, shortDay } from '../lib/dates';
  import type { Desk, Mode } from '../lib/entry/desk.svelte';
  import { t, tn } from '../lib/i18n/index.svelte';
  import { mark } from '../lib/month/cascade';
  import { rejectedText, ruleText, shortIban, sideAmount } from '../lib/review';
  import EmptyState from '../lib/ui/EmptyState.svelte';
  import ErrorBanner from '../lib/ui/ErrorBanner.svelte';
  import Svg from '../lib/ui/Svg.svelte';
  import Failed from './entry/Failed.svelte';
  import Panel from './entry/Panel.svelte';
  import Question from './review/Question.svelte';

  let { api, desk, onRetry }: { api: Api; desk: Desk; onRetry: () => void } = $props();

  const MODES: Mode[] = ['edit-rule'];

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
          <Question
            {api}
            {desk}
            question={open}
            at={t('review.at', { at: place + 1, of: questions.length })}
            onAnswered={focusCard}
          />
        {/key}
        <p class="en-foot">{t('review.honest')}</p>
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

      {#if desk.rules.length > 0}
        <section>
          <div class="section-title"><h2>{t('rules.title')}</h2></div>
          <p class="small muted rv-note">{t('rules.order')}</p>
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

<!-- "Is this instalment 2 of 4?": a line of a card that reads like one. -->
<script lang="ts">
  import type { Api, ReviewQuestion } from '../../lib/api/client';
  import { capital, monthName } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { planCells } from '../../lib/instalments';
  import { amount } from '../../lib/month/text';
  import { sideAmount, sideText } from '../../lib/review';
  import Svg from '../../lib/ui/Svg.svelte';
  import Effects from '../entry/Effects.svelte';

  let {
    api,
    desk,
    question,
    at,
    onAnswered,
  }: {
    api: Api;
    desk: Desk;
    question: Extract<ReviewQuestion, { question: 'instalments' }>;
    /** "1 of 3" */
    at: string;
    onAnswered: () => void;
  } = $props();

  const tx = $derived(question.transaction);
  const card = $derived(desk.accountOf(tx.account_id)?.name ?? '—');
  const count = $derived(question.instalments.length);
  const left = $derived(question.instalments.filter(({ state }) => state === 'to_come').length);
  const text = $derived.by(() => {
    const values = { total: amount(question.total_minor, tx.currency), of: count };
    return left === 0 ? t('review.inst_text_last', values) : tn('review.inst_text', left, values);
  });
  const yes = $derived({ answer: 'instalments' as const, transaction_id: tx.id });

  async function send(answer: 'instalments' | 'not_instalments') {
    if (await desk.answer({ answer, transaction_id: tx.id })) onAnswered();
  }
</script>

<section class="card rv-q" aria-labelledby="review-title" aria-busy={desk.busy}>
  <p class="overline">{t('review.inst_over', { card })} · {at}</p>
  <h2 id="review-title" tabindex="-1">
    {t('review.inst_ask', { number: question.number, count })}
  </h2>
  <p>
    <b class="amount">{sideAmount(tx)}</b> · {sideText(tx)}
  </p>
  <p class="small muted">{text}</p>
  <div class="cd-preview">
    <Svg svg={planCells(question.instalments.map(({ state }) => state))} />
    <dl class="mo-sum">
      {#each question.instalments as one (one.number)}
        <div class:is-this={one.number === question.number}>
          <dt>
            {t('cards.inst_line', { number: one.number, count })} · {capital(monthName(one.month))} ·
            {one.number === question.number
              ? t('review.inst_this')
              : t(one.state === 'dropped' ? 'cards.state_billed' : `cards.state_${one.state}`)}
          </dt>
          <dd class="amount">{amount(one.amount_minor, tx.currency)}</dd>
        </div>
      {/each}
    </dl>
    {#if left > 0}<p>{t('review.inst_next')}</p>{/if}
  </div>
  <Effects {api} change={{ change: 'answer_review', answer: yes }} today={desk.today()} />
  <div class="rv-acts">
    <button class="btn" type="button" disabled={desk.busy} onclick={() => send('instalments')}>
      {t('review.inst_yes', { count })}
    </button>
    <button
      class="btn btn--secondary"
      type="button"
      disabled={desk.busy}
      onclick={() => send('not_instalments')}
    >
      {t('review.inst_no')}
    </button>
  </div>
</section>

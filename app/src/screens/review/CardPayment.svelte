<!--
  "Did this pay the Gold card?": money that left for a card kept by hand, whose
  other side no bank will ever bring.
-->
<script lang="ts">
  import type { Api, NewRule, ReviewAnswer, ReviewQuestion } from '../../lib/api/client';
  import { shortDay } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { sideAmount, sideText } from '../../lib/review';
  import Effects from '../entry/Effects.svelte';
  import KeepRule from './KeepRule.svelte';

  let {
    api,
    desk,
    question,
    at,
    onAnswered,
  }: {
    api: Api;
    desk: Desk;
    question: Extract<ReviewQuestion, { question: 'card_payment' }>;
    /** "1 of 3" */
    at: string;
    onAnswered: () => void;
  } = $props();

  let saying = $state<'yes' | 'no'>('yes');
  /** The card picked, by its place: the likeliest at first. */
  let picked = $state(0);
  let keep = $state(true);
  /** The words of the rule once changed; null while they are the ones offered. */
  let changed = $state<string | null>(null);

  const nameOf = (account: string) => desk.accountOf(account)?.name ?? '—';
  const several = $derived(question.account_ids.length > 1);
  const card = $derived(question.account_ids[picked] ?? question.account_ids[0] ?? '');
  const ids = $derived(question.debits.map(({ id }) => id));

  const offered = $derived.by((): NewRule | null => {
    const { rule } = question;
    if (!rule) return null;
    return {
      ...rule,
      description: rule.description === null ? null : (changed ?? rule.description),
      to_account_id: saying === 'no' ? null : card,
    };
  });
  const rule = $derived(keep ? offered : null);
  const yesWith = (rule: NewRule | null): ReviewAnswer => ({
    answer: 'card_payment',
    transaction_ids: ids,
    account_id: card,
    rule,
  });
  const yes = $derived(yesWith(rule));
  /** To try it, a rule still being typed is left out. */
  const tried = $derived.by(() => {
    const words = rule?.description ?? null;
    const typing = words !== null && (words.match(/\p{L}/gu)?.length ?? 0) < 3;
    return typing ? yesWith(null) : yes;
  });

  async function send(answer: ReviewAnswer) {
    if (await desk.answer(answer)) onAnswered();
  }

  function back() {
    saying = 'yes';
    changed = null;
    keep = true;
  }
</script>

{#snippet words()}
  {#if offered}
    <KeepRule
      rule={offered}
      accounts={desk.accounts}
      bind:keep
      bind:words={() => offered?.description ?? '', (text) => (changed = text)}
    />
  {/if}
{/snippet}

<section class="card rv-q" aria-labelledby="review-title" aria-busy={desk.busy}>
  <p class="overline">{t('review.pay_over')} · {at}</p>
  <h2 id="review-title" tabindex="-1">
    {#if saying === 'no'}
      {t('entry.not_card_payment')}
    {:else}
      {several ? t('review.pay_which') : t('review.pay_ask', { card: nameOf(card) })}
    {/if}
  </h2>
  <ul class="rv-list">
    {#each question.debits as debit (debit.id)}
      <li>
        <b class="amount">{sideAmount(debit)}</b> · {nameOf(debit.account_id)} · {shortDay(
          debit.booked_on,
        )} · {sideText(debit)}
      </li>
    {/each}
  </ul>
  {#if saying === 'no'}
    <p class="small muted">{t(offered ? 'review.no_text_rule' : 'review.no_text_plain')}</p>
    {@render words()}
    <div class="rv-acts">
      <button
        class="btn"
        type="button"
        disabled={desk.busy}
        onclick={() => send({ answer: 'not_card_payment', transaction_ids: ids, rule })}
      >
        {t('entry.not_card_payment')}
      </button>
      <button class="btn btn--secondary" type="button" onclick={back}>{t('entry.back')}</button>
    </div>
  {:else}
    {#if several}
      <div class="rv-picks" role="radiogroup" aria-labelledby="review-title">
        {#each question.account_ids as account, i (account)}
          <label class="rv-pick">
            <input
              type="radio"
              name="review-card"
              checked={picked === i}
              onchange={() => (picked = i)}
            />
            <span>{nameOf(account)}</span>
          </label>
        {/each}
      </div>
    {/if}
    <p class="small muted">{tn('review.pay_text', question.debits.length)}</p>
    {@render words()}
    <Effects {api} change={{ change: 'answer_review', answer: tried }} today={desk.today()} />
    <div class="rv-acts">
      <button class="btn" type="button" disabled={desk.busy} onclick={() => send(yes)}>
        {t('review.pay_yes')}
      </button>
      <button
        class="btn btn--secondary"
        type="button"
        disabled={desk.busy}
        onclick={() => (saying = 'no')}
      >
        {t('review.pay_no')}
      </button>
    </div>
  {/if}
</section>

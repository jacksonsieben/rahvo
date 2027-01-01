<!--
  One question of the review queue, with what answering "yes" changes in the
  month and the rule that saves asking again.
-->
<script lang="ts">
  import type {
    AccountKind,
    Api,
    NewRule,
    ReviewAnswer,
    ReviewQuestion,
    ReviewTransaction,
  } from '../../lib/api/client';
  import { shortDay } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { amount } from '../../lib/month/text';
  import {
    betweenOf,
    namedChoices,
    shortIban,
    sideAmount,
    sideText,
    whyText,
    type NamedChoice,
  } from '../../lib/review';
  import Choice from '../entry/Choice.svelte';
  import Effects from '../entry/Effects.svelte';
  import Field from '../entry/Field.svelte';
  import KeepRule from './KeepRule.svelte';
  import Pair from './Pair.svelte';

  let {
    api,
    desk,
    question,
    at,
    onAnswered,
  }: {
    api: Api;
    desk: Desk;
    /** The others have a card of their own. */
    question: Exclude<ReviewQuestion, { question: 'instalments' | 'card_payment' | 'plan_item' }>;
    /** "1 of 3" */
    at: string;
    onAnswered: () => void;
  } = $props();

  /** The payments of an unknown account shown one by one. */
  const SHOWN = 3;

  let step = $state<'ask' | 'other' | 'no' | 'declare'>('ask');
  /** The choice or the credit picked, by its place. */
  let picked = $state<number | null>(null);
  let keep = $state(true);
  /** The words of the rule once changed; null while they are the ones offered. */
  let changed = $state<string | null>(null);
  let name = $state('');
  let kind = $state<AccountKind>('checking');
  let nameError = $state('');

  const nameOf = (account: string) => desk.accountOf(account)?.name ?? '—';
  const positive = (tx: ReviewTransaction) => amount(Math.abs(tx.amount_minor), tx.currency);

  /** Whether the pair has to be picked from several. */
  const picking = $derived(
    question.question === 'pair' && (question.ambiguous || step === 'other'),
  );
  const chosen = $derived.by(() => {
    if (question.question !== 'pair') return null;
    if (!picking) return question.choices[0] ?? null;
    return picked === null ? null : (question.choices[picked] ?? null);
  });
  /** The rule a "yes" makes, and the opposite one for a "no". */
  const offered = $derived.by((): NewRule | null => {
    if (question.question !== 'pair') return null;
    const rule = step === 'no' ? (question.choices[0]?.rule ?? null) : (chosen?.rule ?? null);
    if (!rule) return null;
    return {
      ...rule,
      description: rule.description === null ? null : (changed ?? rule.description),
      to_account_id: step === 'no' ? null : rule.to_account_id,
    };
  });
  const kept = $derived(keep ? offered : null);

  /** The "yes" as it stands; null while there is nothing to say yes to. */
  const yes = $derived.by((): ReviewAnswer | null => {
    if (question.question === 'pair')
      return chosen && { answer: 'pair', pairs: chosen.pairs, rule: kept };
    if (question.question === 'not_arrived') {
      const credit = picked === null ? undefined : question.credits[picked];
      if (!credit) return null;
      const pair = {
        debit_transaction_id: question.debit.id,
        credit_transaction_id: credit.id,
      };
      return { answer: 'pair', pairs: [pair], rule: null };
    }
    const debit = question.debits[0];
    if (!debit) return null;
    const { iban } = question;
    const account = {
      name: name.trim(),
      kind,
      currency: debit.currency,
      balance_minor: null,
      iban,
    };
    return { answer: 'own_account', account };
  });
  /** To try it, a rule still being typed and a missing name are left out. */
  const tried = $derived.by((): ReviewAnswer | null => {
    if (!yes) return null;
    if (yes.answer === 'pair') {
      const words = yes.rule?.description ?? null;
      const typing = words !== null && (words.match(/\p{L}/gu)?.length ?? 0) < 3;
      return typing ? { ...yes, rule: null } : yes;
    }
    if (yes.answer === 'own_account') return { ...yes, account: { ...yes.account, name: '—' } };
    return yes;
  });

  const title = $derived.by(() => {
    switch (question.question) {
      case 'pair': {
        const first = question.choices[0];
        if (step === 'no') return t('review.no_title');
        if (picking || !first) return t('review.which');
        const names = { from: nameOf(first.debit.account_id), to: nameOf(first.credit.account_id) };
        const count = first.pairs.length;
        return count > 1 ? t('review.ask_several', { ...names, count }) : t('review.ask', names);
      }
      case 'not_arrived':
        return t('review.not_arrived', {
          amount: positive(question.debit),
          from: nameOf(question.debit.account_id),
          to: nameOf(question.account_id),
          day: shortDay(question.debit.booked_on),
        });
      case 'own_account':
        return t('review.own_account', { iban: shortIban(question.iban) });
    }
  });

  /** "Another of my accounts…": the transaction whose other side wasn't offered. */
  const elsewhere = $derived(
    question.question === 'pair' ? betweenOf(question, desk.accounts) : null,
  );

  function another() {
    if (!elsewhere) return;
    const { tx, not } = elsewhere;
    void desk.startBetweenOf(tx.id, tx.booked_on, not);
  }

  /** "Went to Savings", by choice: its own transaction names an account kept by hand. */
  const named = $derived(question.question === 'pair' ? namedChoices(question, desk.accounts) : []);

  function wentTo({ tx, account, not }: NamedChoice) {
    void desk.startBetweenOf(tx.id, tx.booked_on, not, account);
  }

  async function send(answer: ReviewAnswer | null) {
    if (answer && (await desk.answer(answer))) onAnswered();
  }

  function declare(event: SubmitEvent) {
    event.preventDefault();
    nameError = name.trim() ? '' : t('plan.name_missing');
    if (!nameError) void send(yes);
  }

  function back() {
    step = 'ask';
    picked = null;
    keep = true;
    changed = null;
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

{#snippet went(choice: NamedChoice | null | undefined)}
  {#if choice}
    <button
      class="btn btn--secondary rv-went"
      type="button"
      disabled={desk.busy}
      onclick={() => wentTo(choice)}
    >
      {t(choice.tx.amount_minor < 0 ? 'review.went_to' : 'review.came_from', {
        account: nameOf(choice.account),
      })}
    </button>
  {/if}
{/snippet}

{#snippet effects(note: string)}
  <Effects
    {api}
    change={tried && { change: 'answer_review', answer: tried }}
    today={desk.today()}
    {note}
  />
{/snippet}

<section class="card rv-q" aria-labelledby="review-title" aria-busy={desk.busy}>
  <p class="overline">{t('review.between')} · {at}</p>
  <h2 id="review-title" tabindex="-1">{title}</h2>

  {#if question.question === 'pair' && step === 'no'}
    <p class="small muted">{t(offered ? 'review.no_text_rule' : 'review.no_text_plain')}</p>
    {@render words()}
    <div class="rv-acts">
      <button
        class="btn"
        type="button"
        disabled={desk.busy}
        onclick={() => send({ answer: 'not_pair', pairs: question.none, rule: kept })}
      >
        {t('review.no_save')}
      </button>
      <button class="btn btn--secondary" type="button" onclick={back}>{t('entry.back')}</button>
    </div>
  {:else if question.question === 'pair'}
    {#if picking}
      <div class="rv-picks" role="radiogroup" aria-labelledby="review-title">
        {#each question.choices as choice, i (choice.debit.id + choice.credit.id)}
          <div class="rv-choice">
            <label class="rv-pick">
              <input
                type="radio"
                name="review-choice"
                checked={picked === i}
                onchange={() => {
                  picked = i;
                  changed = null;
                }}
              />
              <span>
                <Pair debit={choice.debit} credit={choice.credit} {nameOf} />
                <span class="small muted d-block">{whyText(choice)}</span>
              </span>
            </label>
            {@render went(named[i])}
          </div>
        {/each}
      </div>
    {:else if chosen}
      <Pair debit={chosen.debit} credit={chosen.credit} {nameOf} />
      <p class="small muted">{whyText(chosen)}</p>
      {@render went(named[0])}
    {/if}
    {@render words()}
    {@render effects(t('review.fx_pick'))}
    <div class="rv-acts">
      <button class="btn" type="button" disabled={desk.busy || !yes} onclick={() => send(yes)}>
        {t(picking ? 'review.yes_this' : 'review.yes')}
      </button>
      {#if step === 'other'}
        <button class="btn btn--secondary" type="button" onclick={back}>{t('entry.back')}</button>
      {:else}
        <button
          class="btn btn--secondary"
          type="button"
          disabled={desk.busy}
          onclick={() => (step = 'no')}
        >
          {t(question.ambiguous ? 'review.none' : 'review.no')}
        </button>
        {#if !question.ambiguous && question.choices.length > 1}
          <button class="btn btn--secondary" type="button" onclick={() => (step = 'other')}>
            {t('review.another')}
          </button>
        {/if}
        {#if elsewhere}
          <button class="btn btn--secondary" type="button" disabled={desk.busy} onclick={another}>
            {t('review.my_account')}
          </button>
        {/if}
      {/if}
    </div>
  {:else if question.question === 'not_arrived'}
    <p class="small muted">{sideText(question.debit)}</p>
    {#if question.credits.length > 0}
      <p>{t('review.arrived_pick', { to: nameOf(question.account_id) })}</p>
      <div class="rv-picks" role="radiogroup" aria-labelledby="review-title">
        {#each question.credits as credit, i (credit.id)}
          <label class="rv-pick">
            <input
              type="radio"
              name="review-choice"
              checked={picked === i}
              onchange={() => (picked = i)}
            />
            <span>
              <b class="amount">{sideAmount(credit)}</b> · {shortDay(credit.booked_on)}
              <span class="small muted d-block">{sideText(credit)}</span>
            </span>
          </label>
        {/each}
      </div>
      {@render effects(t('review.fx_pick'))}
    {:else}
      <p>{t('review.arrived_none', { to: nameOf(question.account_id) })}</p>
    {/if}
    <div class="rv-acts">
      {#if question.credits.length > 0}
        <button class="btn" type="button" disabled={desk.busy || !yes} onclick={() => send(yes)}>
          {t('review.arrived_this')}
        </button>
      {/if}
      <button
        class="btn btn--secondary"
        type="button"
        disabled={desk.busy}
        onclick={() => send({ answer: 'wait', transaction_id: question.debit.id })}
      >
        {t('review.wait')}
      </button>
      <button
        class="btn btn--secondary"
        type="button"
        disabled={desk.busy}
        onclick={() =>
          send({
            answer: 'elsewhere',
            transaction_id: question.debit.id,
            account_id: question.account_id,
          })}
      >
        {t('review.elsewhere')}
      </button>
    </div>
  {:else}
    <p>{tn('review.own_account_sent', question.debits.length)}</p>
    <ul class="rv-list">
      {#each question.debits.slice(0, SHOWN) as debit (debit.id)}
        <li>
          <b class="amount">{sideAmount(debit)}</b> · {nameOf(debit.account_id)} · {shortDay(
            debit.booked_on,
          )} · {sideText(debit)}
        </li>
      {/each}
    </ul>
    {#if step === 'declare'}
      <form class="stack" novalidate onsubmit={declare}>
        <Field id="review-name" label={t('plan.name')} error={nameError || undefined}>
          {#snippet control(props)}
            <input
              {...props}
              maxlength="80"
              autocomplete="off"
              placeholder={t('accounts.name_example')}
              bind:value={name}
            />
          {/snippet}
        </Field>
        <Choice
          name="review-kind"
          label={t('accounts.type')}
          value={kind}
          options={[
            { value: 'checking', label: t('accounts.type_checking') },
            { value: 'savings', label: t('accounts.type_savings') },
            { value: 'investment', label: t('accounts.type_investment') },
          ]}
          onChange={(next) => (kind = next)}
        />
        {@render effects('')}
        <div class="rv-acts">
          <button class="btn" type="submit" disabled={desk.busy}>{t('accounts.add')}</button>
          <button class="btn btn--secondary" type="button" onclick={back}>{t('entry.back')}</button>
        </div>
      </form>
    {:else}
      <p class="small muted">{t('review.own_account_text')}</p>
      <div class="rv-acts">
        <button class="btn" type="button" onclick={() => (step = 'declare')}>
          {t('review.own_account_yes')}
        </button>
        <button
          class="btn btn--secondary"
          type="button"
          disabled={desk.busy}
          onclick={() => send({ answer: 'not_own_account', iban: question.iban })}
        >
          {t('review.own_account_no')}
        </button>
      </div>
    {/if}
  {/if}
</section>

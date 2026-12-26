<!--
  A purchase the bank booked whole, paid in instalments: in how many, from which
  statement on, and what each statement and each month will count.
-->
<script lang="ts">
  import type { Api } from '../../lib/api/client';
  import { shortDay, shortMonth, weekDay, capital, monthName } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { checkSplit, countOf, splitBody } from '../../lib/entry/draft';
  import { previewOf } from '../../lib/entry/preview.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { chargesIn, eachText, planCells } from '../../lib/instalments';
  import { typedMoney } from '../../lib/money';
  import { amount } from '../../lib/month/text';
  import Svg from '../../lib/ui/Svg.svelte';
  import Actions from '../entry/Actions.svelte';
  import Choice from '../entry/Choice.svelte';
  import Effects from '../entry/Effects.svelte';
  import Field from '../entry/Field.svelte';
  import Head from '../entry/Head.svelte';

  let { api, desk }: { api: Api; desk: Desk } = $props();

  const draft = $derived(desk.split);
  const count = $derived(countOf(draft));
  const card = $derived(desk.accountOf(draft.account)?.name ?? '');
  const figure = (minor: number) => amount(minor, draft.currency);
  /** The fewest there can be: enough to ask which statements may bill the first. */
  const FEWEST = 2;

  const tried = previewOf(
    () => splitBody(draft, count ?? FEWEST),
    (body) => api.previewSplit(desk.today(), body),
  );
  const firsts = $derived(tried.answer?.first_statements ?? []);
  const fits = $derived(Object.keys(checkSplit(draft)).length === 0);
  const shown = $derived(
    fits && tried.answer?.instalments.length === count ? tried.answer.instalments : [],
  );
  const interest = $derived(shown.reduce((sum, one) => sum + chargesIn(one), 0));

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void desk.saveSplit();
  }
</script>

<form class="en-form" novalidate onsubmit={submit}>
  <Head {desk} over={t('cards.split_over', { card })} title={draft.name || '—'} />
  <p class="small muted">
    {t('cards.split_bought', { day: weekDay(draft.on), amount: figure(draft.minor) })}
  </p>
  <div class="cd-two">
    <Field id="entry-count" label={t('cards.split_count')} error={desk.errors.count}>
      {#snippet control(props)}
        <input
          {...props}
          inputmode="numeric"
          autocomplete="off"
          maxlength="2"
          placeholder="6"
          bind:value={desk.split.count}
        />
      {/snippet}
    </Field>
    <Field id="entry-first" label={t('cards.split_first')}>
      {#snippet control(props)}
        <select
          {...props}
          disabled={firsts.length === 0}
          value={draft.first || (firsts[0]?.month ?? '')}
          onchange={(e) => (desk.split.first = e.currentTarget.value)}
        >
          {#each firsts as { month, closes_on } (month)}
            <option value={month}>
              {t('cards.split_first_option', {
                month: capital(monthName(month)),
                day: shortDay(closes_on),
              })}
            </option>
          {/each}
        </select>
      {/snippet}
    </Field>
  </div>
  <Choice
    name="entry-method"
    label={t('cards.method')}
    value={draft.method}
    options={[
      { value: 'even', label: t('cards.method_even') },
      { value: 'fixed', label: t('cards.method_fixed') },
    ]}
    onChange={(method) => (desk.split.method = method)}
  />
  {#if draft.method === 'fixed'}
    <div class="cd-two">
      <Field id="entry-rate" label={t('cards.rate')} error={desk.errors.rate}>
        {#snippet control(props)}
          <input
            {...props}
            inputmode="decimal"
            autocomplete="off"
            placeholder={t('cards.rate_example')}
            bind:value={desk.split.rate}
          />
        {/snippet}
      </Field>
      <Field
        id="entry-interest-tax"
        label={t('cards.interest_tax')}
        error={desk.errors.interestTax}
      >
        {#snippet control(props)}
          <input
            {...props}
            inputmode="decimal"
            autocomplete="off"
            placeholder="4"
            bind:value={desk.split.interestTax}
          />
        {/snippet}
      </Field>
    </div>
    <p class="small muted">{t('cards.method_fixed_text')}</p>
  {:else}
    <Field
      id="entry-total"
      label={t('cards.split_total')}
      hint={t('cards.split_total_hint')}
      error={desk.errors.total}
    >
      {#snippet control(props)}
        <input
          {...props}
          inputmode="decimal"
          autocomplete="off"
          placeholder={typedMoney(draft.minor, draft.currency)}
          bind:value={desk.split.total}
        />
      {/snippet}
    </Field>
  {/if}
  {#if shown.length > 0}
    {@const last = shown.at(-1)}
    <div class="cd-preview" aria-live="polite">
      <Svg svg={planCells(shown.map(({ state }) => state))} />
      <dl class="mo-sum">
        <div>
          <dt>
            {t('cards.split_each', {
              count: shown.length,
              first: shortMonth(shown[0]?.month ?? ''),
              last: shortMonth(last?.month ?? ''),
            })}
          </dt>
          <dd class="amount">{eachText(shown, draft.currency)}</dd>
        </div>
        {#if interest > 0}
          <div>
            <dt>{t('cards.split_interest')}</dt>
            <dd class="amount">{figure(interest)}</dd>
          </div>
        {/if}
      </dl>
      <p>{t('cards.split_text', { count: shown.length, amount: figure(draft.minor) })}</p>
    </div>
  {/if}
  <Effects
    {api}
    change={desk.change}
    today={desk.today()}
    note={draft.currency === desk.currency
      ? t('cards.split_note')
      : t('entry.fx_currency', { currency: desk.currency })}
  />
  <Actions {desk}>
    <button class="btn" type="submit" disabled={desk.busy}>
      {#if desk.failed}
        {t('entry.try_again')}
      {:else}
        {count === null ? t('cards.split') : t('cards.split_button', { count })}
      {/if}
    </button>
  </Actions>
</form>

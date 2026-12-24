<!-- A rule about categories: its conditions, what it sets, and what that moves. -->
<script lang="ts">
  import type { Api, CategoryRule } from '../../lib/api/client';
  import { CONDITIONS, type Condition } from '../../lib/category-rules';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { previewOf } from '../../lib/entry/preview.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import Actions from '../entry/Actions.svelte';
  import Field from '../entry/Field.svelte';
  import Head from '../entry/Head.svelte';
  import Options from './Options.svelte';
  import RuleEffects from './RuleEffects.svelte';

  let { api, desk, rule }: { api: Api; desk: Desk; rule: CategoryRule } = $props();

  let adding = $state(false);

  const draft = $derived(desk.categoryRule);
  const old = $derived(desk.categoryOf(rule.category));
  const place = $derived(desk.categoryRules.indexOf(rule) + 1);
  const shown = $derived(CONDITIONS.filter((one) => draft.shown.includes(one)));
  const more = $derived(CONDITIONS.filter((one) => !draft.shown.includes(one)));

  const tried = previewOf(
    () => desk.categoryRuleChange,
    (change) => api.previewCategoryRule(desk.today(), change),
  );

  function add(one: Condition) {
    desk.categoryRule.shown = [...draft.shown, one];
    if (one === 'account') desk.categoryRule.account ||= desk.accounts[0]?.id ?? '';
    adding = false;
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void desk.saveCategoryRule();
  }
</script>

{#snippet typed(one: 'payee' | 'iban' | 'description' | 'above' | 'below')}
  <input
    class="input"
    class:input--error={desk.errors[one]}
    aria-label={t(`crules.${one}`)}
    aria-invalid={desk.errors[one] ? 'true' : undefined}
    aria-describedby={desk.errors[one] ? `crule-${one}-error` : undefined}
    autocomplete="off"
    maxlength="254"
    inputmode={one === 'above' || one === 'below' ? 'decimal' : undefined}
    bind:value={desk.categoryRule[one]}
  />
{/snippet}

{#snippet day(which: 'from' | 'to')}
  <input
    class="input"
    class:input--error={desk.errors.days}
    aria-label={t(`crules.day_${which}`)}
    aria-invalid={desk.errors.days ? 'true' : undefined}
    aria-describedby={desk.errors.days ? 'crule-days-error' : undefined}
    autocomplete="off"
    maxlength="2"
    inputmode="numeric"
    bind:value={desk.categoryRule[which]}
  />
{/snippet}

<form class="en-form" novalidate onsubmit={submit}>
  <Head {desk} over={t('crules.one', { n: place })} title={t('crules.edit')} />
  {#if old?.archived_at}
    <p class="small muted">{t('crules.archived_text')}</p>
  {/if}
  <fieldset class="en-set">
    <legend class="field__label">{t('offer.when')}</legend>
    <div class="ca-conds">
      {#each shown as one (one)}
        <div>
          <div class="ca-cond-row">
            <span class="ca-cond-k" aria-hidden="true">{t(`crules.${one}`)}</span>
            {#if one === 'account'}
              <select
                class="input"
                aria-label={t('crules.account')}
                bind:value={desk.categoryRule.account}
              >
                {#each desk.accounts as account (account.id)}
                  <option value={account.id}>{account.name}</option>
                {/each}
              </select>
            {:else if one === 'side'}
              <select
                class="input"
                aria-label={t('crules.side')}
                bind:value={desk.categoryRule.side}
              >
                <option value="out">{t('categories.kind_expense')}</option>
                <option value="in">{t('categories.kind_income')}</option>
              </select>
            {:else if one === 'days'}
              {@render day('from')}
              <span aria-hidden="true">–</span>
              {@render day('to')}
            {:else}
              {@render typed(one)}
            {/if}
            <button
              class="icon-btn"
              type="button"
              aria-label={t('crules.remove', { what: t(`crules.${one}`) })}
              onclick={() =>
                (desk.categoryRule.shown = draft.shown.filter((other) => other !== one))}
            >
              ✕
            </button>
          </div>
          {#if one !== 'side' && one !== 'account' && desk.errors[one]}
            <span class="field__error" id="crule-{one}-error">{desk.errors[one]}</span>
          {/if}
        </div>
      {/each}
    </div>
    {#if desk.errors.shown}
      <p class="field__error" role="alert">{desk.errors.shown}</p>
    {/if}
    {#if shown.includes('above') || shown.includes('below')}
      <p class="field__hint">{t('crules.amounts_in', { currency: draft.currency })}</p>
    {/if}
    {#if more.length > 0}
      <button
        class="mo-act"
        type="button"
        aria-expanded={adding}
        onclick={() => (adding = !adding)}
      >
        {t('crules.add_condition')}
      </button>
      {#if adding}
        <div class="ca-filters">
          {#each more as one (one)}
            <button class="en-quick" type="button" onclick={() => add(one)}>
              {t(`crules.${one}`)}
            </button>
          {/each}
        </div>
      {/if}
    {/if}
  </fieldset>
  <Field id="crule-category" label={t('crules.then')}>
    {#snippet control(props)}
      <select {...props} bind:value={desk.categoryRule.category}>
        <Options
          categories={desk.categories}
          kind={old?.kind ?? 'expense'}
          current={rule.category}
        />
      </select>
    {/snippet}
  </Field>
  {#if tried.asked && tried.answer?.narrows}
    <label class="rv-check">
      <input type="checkbox" bind:checked={desk.categoryRule.keepRest} />
      <span>
        {t('crules.keep_rest', { name: old?.name ?? '' })}
        <span class="field__hint">{t('crules.keep_rest_text')}</span>
      </span>
    </label>
  {/if}
  <RuleEffects {desk} asked={tried.asked} failed={tried.failed} preview={tried.answer} />
  <Actions {desk}>
    <div class="en-acts__row">
      <button class="btn" type="submit">
        {t(desk.failed ? 'entry.try_again' : 'crules.save')}
      </button>
      <button class="btn btn--ghost" type="button" onclick={() => desk.deleteCategoryRule()}>
        {t('crules.delete')}
      </button>
    </div>
  </Actions>
</form>

<!-- A credit card kept by hand, or the settings of one there is. -->
<script lang="ts">
  import { CURRENCIES, type Desk } from '../../lib/entry/desk.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { moneyParts, typedMoney } from '../../lib/money';
  import { amount } from '../../lib/month/text';
  import Actions from '../entry/Actions.svelte';
  import Field from '../entry/Field.svelte';
  import Head from '../entry/Head.svelte';

  let { desk }: { desk: Desk } = $props();

  const old = $derived(desk.mode === 'edit-card' ? desk.accountOf(desk.id ?? '') : undefined);
  const payers = $derived(
    desk.accounts.filter(
      ({ kind, currency }) => kind !== 'credit_card' && currency === desk.card.currency,
    ),
  );
  /** What the bank says the limit is; undefined for a card kept by hand. */
  const bankLimit = $derived(old && !old.by_hand ? old.card?.bank_limit_minor : undefined);
  const limitHint = $derived.by(() => {
    if (bankLimit === undefined) return undefined;
    if (bankLimit === null) return t('cards.limit_no_bank');
    return t('cards.limit_bank', { amount: amount(bankLimit, desk.card.currency) });
  });
  const days = Array.from({ length: 31 }, (_, i) => String(i + 1));
  const ENTRIES = [
    { value: 'purchases', label: 'cards.each_purchase', text: 'cards.each_purchase_text' },
    { value: 'statements', label: 'cards.each_statement', text: 'cards.each_statement_text' },
  ] as const;

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void desk.saveCard();
  }
</script>

{#snippet day(id: string, label: string, key: 'closing' | 'due')}
  <Field {id} {label} error={desk.errors[key]}>
    {#snippet control(props)}
      <select {...props} bind:value={desk.card[key]}>
        <option value="">{t('cards.pick_day')}</option>
        {#each days as one (one)}<option value={one}>{one}</option>{/each}
      </select>
    {/snippet}
  </Field>
{/snippet}

{#snippet weight(id: string, label: string, key: 'payerSignal' | 'totalSignal')}
  <Field {id} {label} error={desk.errors[key]}>
    {#snippet control(props)}
      <input
        {...props}
        inputmode="numeric"
        autocomplete="off"
        maxlength="3"
        bind:value={desk.card[key]}
      />
    {/snippet}
  </Field>
{/snippet}

{#snippet limit()}
  <Field
    id="entry-limit"
    label={t('cards.limit_optional')}
    hint={limitHint}
    error={desk.errors.limit}
  >
    {#snippet control(props)}
      <input
        {...props}
        inputmode="decimal"
        autocomplete="off"
        placeholder={typedMoney(bankLimit ?? 150000, desk.card.currency)}
        bind:value={desk.card.limit}
      />
    {/snippet}
  </Field>
  {#if typeof bankLimit === 'number' && desk.card.limit.trim()}
    <button class="mo-act" type="button" onclick={() => (desk.card.limit = '')}>
      {t('cards.limit_use_bank')}
    </button>
  {/if}
{/snippet}

<form class="en-form" novalidate onsubmit={submit}>
  <Head
    {desk}
    over={old ? old.name : t('accounts.kept')}
    title={t(old ? 'cards.settings' : 'cards.new')}
  />
  {#if old}
    {@render limit()}
  {:else}
    <Field id="entry-name" label={t('plan.name')} error={desk.errors.name}>
      {#snippet control(props)}
        <input
          {...props}
          maxlength="80"
          autocomplete="off"
          placeholder={t('cards.name_example')}
          bind:value={desk.card.name}
        />
      {/snippet}
    </Field>
    <div class="cd-two">
      <Field id="entry-currency" label={t('accounts.currency')}>
        {#snippet control(props)}
          <select
            {...props}
            bind:value={desk.card.currency}
            onchange={() => (desk.card.payer = '')}
          >
            {#each CURRENCIES as code (code)}
              <option value={code}>{code} · {moneyParts(0, code).currency}</option>
            {/each}
          </select>
        {/snippet}
      </Field>
      {@render limit()}
    </div>
  {/if}
  <div class="cd-two">
    {@render day('entry-closing', t('cards.closing_day'), 'closing')}
    {@render day('entry-due', t('cards.due_day'), 'due')}
  </div>
  <p class="field__hint">{t('cards.days_hint')}</p>
  <Field id="entry-payer" label={t('cards.payer')} hint={t('cards.payer_hint')}>
    {#snippet control(props)}
      <select {...props} bind:value={desk.card.payer}>
        <option value="">{t('cards.payer_none')}</option>
        {#each payers as account (account.id)}
          <option value={account.id}>{account.name}</option>
        {/each}
      </select>
    {/snippet}
  </Field>
  {#if !old}
    <Field
      id="entry-owed"
      label={t('cards.owed_today')}
      hint={t('cards.owed_hint')}
      error={desk.errors.balance}
    >
      {#snippet control(props)}
        <input
          {...props}
          inputmode="decimal"
          autocomplete="off"
          placeholder={typedMoney(8600, desk.card.currency)}
          bind:value={desk.card.owed}
        />
      {/snippet}
    </Field>
  {/if}
  {#if !old || old.by_hand}
    <fieldset class="en-set">
      <legend class="field__label">{t('cards.how')}</legend>
      <div class="en-radio">
        {#each ENTRIES as { value, label, text } (value)}
          <label>
            <input type="radio" name="entry-how" {value} bind:group={desk.card.entry} />
            <span><b>{t(label)}</b><span>{t(text)}</span></span>
          </label>
        {/each}
      </div>
    </fieldset>
  {/if}
  {#if old}
    <fieldset class="en-set">
      <legend class="field__label">{t('cards.weights')}</legend>
      <div class="cd-two cd-weights">
        {@render weight('entry-weight-payer', t('cards.weight_payer'), 'payerSignal')}
        {@render weight('entry-weight-total', t('cards.weight_total'), 'totalSignal')}
      </div>
      <p class="field__hint">{t('cards.weights_hint')}</p>
    </fieldset>
  {/if}
  <Actions {desk}>
    <button class="btn" type="submit">
      {t(desk.failed ? 'entry.try_again' : old ? 'entry.save' : 'cards.add')}
    </button>
  </Actions>
</form>

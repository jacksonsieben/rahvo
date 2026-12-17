<!-- An account no bank connection reaches. -->
<script lang="ts">
  import { CURRENCIES, type Desk } from '../../lib/entry/desk.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { moneyParts, typedMoney } from '../../lib/money';
  import Icon from '../../lib/ui/Icon.svelte';
  import Actions from './Actions.svelte';
  import Choice from './Choice.svelte';
  import Field from './Field.svelte';
  import Head from './Head.svelte';

  let { desk }: { desk: Desk } = $props();

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void desk.saveAccount();
  }
</script>

<form class="en-form" novalidate onsubmit={submit}>
  <Head {desk} over={t('accounts.kept')} title={t('accounts.new')} />
  <Field id="entry-name" label={t('plan.name')} error={desk.errors.name}>
    {#snippet control(props)}
      <input
        {...props}
        maxlength="80"
        autocomplete="off"
        placeholder={t('accounts.name_example')}
        bind:value={desk.account.name}
      />
    {/snippet}
  </Field>
  <Choice
    name="entry-kind"
    label={t('accounts.type')}
    value={desk.account.kind}
    options={[
      { value: 'checking', label: t('accounts.type_checking') },
      { value: 'savings', label: t('accounts.type_savings') },
      { value: 'investment', label: t('accounts.type_investment') },
    ]}
    onChange={(kind) => (desk.account.kind = kind)}
  />
  <Field id="entry-currency" label={t('accounts.currency')} hint={t('accounts.currency_hint')}>
    {#snippet control(props)}
      <select {...props} bind:value={desk.account.currency}>
        {#each CURRENCIES as code (code)}
          <option value={code}>{code} · {moneyParts(0, code).currency}</option>
        {/each}
      </select>
    {/snippet}
  </Field>
  <Field
    id="entry-balance"
    label={t('accounts.balance')}
    hint={t('accounts.balance_hint')}
    error={desk.errors.balance}
  >
    {#snippet control(props)}
      <input
        {...props}
        inputmode="decimal"
        autocomplete="off"
        placeholder={typedMoney(5000, desk.account.currency)}
        bind:value={desk.account.balance}
      />
    {/snippet}
  </Field>
  <div class="banner">
    <Icon name="info" />
    <span>{t('accounts.connect_instead')}</span>
  </div>
  <Actions {desk}>
    <button class="btn" type="submit">
      {t(desk.failed ? 'entry.try_again' : 'accounts.add')}
    </button>
  </Actions>
</form>

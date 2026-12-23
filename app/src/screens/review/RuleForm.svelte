<!-- A rule about money between the person's accounts: change it or delete it. -->
<script lang="ts">
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { NEVER } from '../../lib/review';
  import Actions from '../entry/Actions.svelte';
  import Choice from '../entry/Choice.svelte';
  import Field from '../entry/Field.svelte';
  import Head from '../entry/Head.svelte';

  let { desk, transfers }: { desk: Desk; transfers: number } = $props();

  const others = $derived(desk.accounts.filter(({ id }) => id !== desk.rule.account));

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void desk.saveRule();
  }
</script>

<form class="en-form" novalidate onsubmit={submit}>
  <Head {desk} over={t('rules.one')} title={t('rules.edit')} />
  <Field id="rule-from" label={t('rules.from')}>
    {#snippet control(props)}
      <select
        {...props}
        value={desk.rule.account}
        onchange={(e) => {
          const account = e.currentTarget.value;
          const to = desk.rule.to === account ? NEVER : desk.rule.to;
          desk.rule = { ...desk.rule, account, to };
        }}
      >
        {#each desk.accounts as account (account.id)}
          <option value={account.id}>{account.name}</option>
        {/each}
      </select>
    {/snippet}
  </Field>
  <Choice
    name="rule-by"
    label={t('rules.by')}
    value={desk.rule.by}
    options={[
      { value: 'iban', label: t('rules.by_iban') },
      { value: 'description', label: t('rules.by_text') },
    ]}
    onChange={(by) => (desk.rule = { ...desk.rule, by })}
  />
  <Field
    id="rule-text"
    label={t(desk.rule.by === 'iban' ? 'rules.iban' : 'rules.text')}
    hint={t(desk.rule.by === 'iban' ? 'rules.iban_hint' : 'rules.text_hint')}
    error={desk.errors.text}
  >
    {#snippet control(props)}
      <input {...props} maxlength="254" autocomplete="off" bind:value={desk.rule.text} />
    {/snippet}
  </Field>
  <Field id="rule-to" label={t('rules.is')}>
    {#snippet control(props)}
      <select {...props} bind:value={desk.rule.to}>
        {#each others as account (account.id)}
          <option value={account.id}>{t('rules.is_transfer', { to: account.name })}</option>
        {/each}
        <option value={NEVER}>{t('rules.is_never')}</option>
      </select>
    {/snippet}
  </Field>
  <p class="small muted">{tn('rules.matched', transfers)} {t('rules.history')}</p>
  <Actions {desk}>
    <div class="en-acts__row">
      <button class="btn" type="submit">{t('entry.save')}</button>
      <button class="btn btn--danger" type="button" onclick={() => desk.deleteRule()}>
        {t('rules.delete')}
      </button>
    </div>
  </Actions>
</form>

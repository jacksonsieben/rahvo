<!-- A rule about money between the person's accounts: a new one, or one to change or delete. -->
<script lang="ts">
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { NEVER } from '../../lib/review';
  import Actions from '../entry/Actions.svelte';
  import Choice from '../entry/Choice.svelte';
  import Field from '../entry/Field.svelte';
  import Head from '../entry/Head.svelte';

  let { desk }: { desk: Desk } = $props();

  const old = $derived(desk.mode === 'edit-rule' ? desk.openRule : undefined);
  const out = $derived(desk.rule.way === 'out');
  const others = $derived(desk.accounts.filter(({ id }) => id !== desk.rule.account));

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void desk.saveRule();
  }
</script>

<form class="en-form" novalidate onsubmit={submit}>
  <Head {desk} over={t('rules.one')} title={t(old ? 'rules.edit' : 'rules.new')} />
  <Choice
    name="rule-way"
    label={t('rules.way')}
    value={desk.rule.way}
    options={[
      { value: 'out', label: t('rules.way_out') },
      { value: 'in', label: t('rules.way_in') },
    ]}
    onChange={(way) => (desk.rule = { ...desk.rule, way })}
  />
  <Field id="rule-from" label={t(out ? 'rules.from' : 'rules.into')}>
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
      { value: 'iban', label: t(out ? 'rules.by_iban' : 'rules.by_iban_in') },
      { value: 'description', label: t('rules.by_text') },
    ]}
    onChange={(by) => (desk.rule = { ...desk.rule, by })}
  />
  <Field
    id="rule-text"
    label={t(desk.rule.by !== 'iban' ? 'rules.text' : out ? 'rules.iban' : 'rules.iban_in')}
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
          <option value={account.id}>
            {t(out ? 'rules.is_transfer' : 'rules.is_transfer_in', { to: account.name })}
          </option>
        {/each}
        <option value={NEVER}>{t('rules.is_never')}</option>
      </select>
    {/snippet}
  </Field>
  <p class="small muted">
    {#if old}{tn('rules.matched', old.transfers)}{/if}
    {t(old ? 'rules.history' : 'rules.new_text')}
  </p>
  <Actions {desk}>
    <div class="en-acts__row">
      <button class="btn" type="submit">{t(old ? 'entry.save' : 'crules.save')}</button>
      {#if old}
        <button class="btn btn--danger" type="button" onclick={() => desk.deleteRule()}>
          {t('rules.delete')}
        </button>
      {/if}
    </div>
  </Actions>
</form>

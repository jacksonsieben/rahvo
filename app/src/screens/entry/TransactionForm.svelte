<!-- Writing a transaction, or editing one written by hand. -->
<script lang="ts">
  import type { Api, MonthPreview, PlanItem } from '../../lib/api/client';
  import { monthName } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { versionOf } from '../../lib/entry/draft';
  import { t } from '../../lib/i18n/index.svelte';
  import { parseMoney } from '../../lib/money';
  import Actions from './Actions.svelte';
  import AmountField from './AmountField.svelte';
  import Choice from './Choice.svelte';
  import Effects from './Effects.svelte';
  import Field from './Field.svelte';
  import Head from './Head.svelte';

  let { api, desk }: { api: Api; desk: Desk } = $props();

  const edit = $derived(desk.mode === 'edit-tx');
  const draft = $derived(desk.tx);
  const days = $derived([
    { day: desk.today(), label: t('entry.today') },
    { day: desk.yesterday, label: t('entry.yesterday') },
  ]);

  const named = (item: PlanItem) => versionOf(item, desk.start)?.name ?? '';
  const inPlan = $derived(desk.planItems);
  const groups = $derived.by(() => {
    const out = draft.direction === 'out';
    const of = (type: PlanItem['type']) => inPlan.filter((item) => item.type === type);
    const list = [
      { label: t(out ? 'entry.envelopes' : 'entry.back_envelope'), items: of('variable') },
      { label: t(out ? 'month.line_fixed' : 'entry.back_fixed'), items: of('fixed') },
    ];
    // What it is linked to stays a choice after it left the plan.
    const id = desk.transaction?.plan_item_id;
    const linked = desk.items.find((item) => item.id === id);
    if (edit && linked && !inPlan.includes(linked))
      list.push({ label: t('entry.plan'), items: [linked] });
    return list.filter(({ items }) => items.length > 0);
  });

  const note = $derived.by(() => {
    if (!parseMoney(draft.amount, desk.txCurrency))
      return t('entry.fx_type', { month: desk.monthName });
    if (draft.date > desk.today()) return t('entry.fx_future');
    if (desk.txCurrency !== desk.currency)
      return t('entry.fx_currency', { currency: desk.currency });
    if (draft.date && draft.date < desk.start) {
      const previous = desk.open?.previous;
      return previous && draft.date >= previous.start
        ? t('entry.fx_closed', { month: monthName(previous.month) })
        : t('entry.fx_closed_before');
    }
    return t('entry.date_missing');
  });

  function explain({ before, after }: MonthPreview): string {
    if (draft.what === 'transfer') return t('entry.fx_transfer');
    const envelope = inPlan.some((item) => item.id === draft.what && item.type === 'variable');
    const same = before.month?.cascade.free_now_minor === after.month?.cascade.free_now_minor;
    return envelope && same ? t('entry.fx_set_aside') : '';
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void desk.saveTransaction();
  }
</script>

<form class="en-form" novalidate onsubmit={submit}>
  <Head
    {desk}
    over={t('entry.by_hand')}
    title={t(edit ? 'entry.edit_title' : 'transactions.new')}
  />
  <Choice
    name="entry-direction"
    label={t('entry.direction')}
    value={draft.direction}
    options={[
      { value: 'out', label: t('entry.out') },
      { value: 'in', label: t('entry.in') },
    ]}
    onChange={(direction) => {
      desk.tx.direction = direction;
      desk.tx.what = 'none';
    }}
  />
  <AmountField
    label={t('entry.amount')}
    currency={desk.txCurrency}
    error={desk.errors.amount}
    bind:value={desk.tx.amount}
  />
  <Field id="entry-name" label={t('entry.description')} error={desk.errors.name}>
    {#snippet control(props)}
      <input
        {...props}
        maxlength="140"
        autocomplete="off"
        placeholder={t('entry.description_example')}
        bind:value={desk.tx.name}
      />
    {/snippet}
  </Field>
  <Field id="entry-what" label={t('entry.what')}>
    {#snippet control(props)}
      <select {...props} bind:value={desk.tx.what}>
        <option value="none">
          {t(draft.direction === 'out' ? 'entry.not_planned' : 'entry.income')}
        </option>
        {#if draft.direction === 'in'}
          <option value="transfer">{t('entry.withdrawn')}</option>
        {/if}
        {#each groups as group (group.label)}
          <optgroup label={group.label}>
            {#each group.items as item (item.id)}
              <option value={item.id}>{named(item)}</option>
            {/each}
          </optgroup>
        {/each}
        {#if draft.direction === 'out'}
          <option value="transfer">{t('entry.moved')}</option>
        {/if}
      </select>
    {/snippet}
  </Field>
  <Effects
    {api}
    change={desk.change}
    today={desk.today()}
    {note}
    {explain}
    envelopes={[edit ? (desk.transaction?.plan_item_id ?? null) : null, draft.what]}
  />
  <Field id="entry-date" label={t('entry.date')} error={desk.errors.date}>
    {#snippet control(props)}
      <span class="en-date">
        {#each days as { day, label } (day)}
          <button
            type="button"
            class="en-quick"
            aria-pressed={draft.date === day}
            onclick={() => (desk.tx.date = day)}
          >
            {label}
          </button>
        {/each}
        <input {...props} type="date" max={desk.today()} bind:value={desk.tx.date} />
      </span>
    {/snippet}
  </Field>
  <Field id="entry-account" label={t('entry.account')} hint={t('entry.account_hint')}>
    {#snippet control(props)}
      <select {...props} bind:value={desk.tx.account}>
        {#each desk.handAccounts as account (account.id)}
          <option value={account.id}>{account.name}</option>
        {/each}
      </select>
    {/snippet}
  </Field>
  <Actions {desk}>
    <button class="btn" type="submit">
      {t(desk.failed ? 'entry.try_again' : edit ? 'entry.save' : 'entry.add')}
    </button>
    {#if !edit && !desk.failed}
      <button class="btn btn--ghost" type="button" onclick={() => desk.saveTransaction(true)}>
        {t('entry.add_another')}
      </button>
    {/if}
  </Actions>
</form>

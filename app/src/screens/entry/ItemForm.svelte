<!-- A new fixed item, envelope or saving, or changing one from a month on. -->
<script lang="ts">
  import type { Api, MonthPreview, PlanHistory } from '../../lib/api/client';
  import { capital, dayRange, monthYear } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { hasDay, versionOf } from '../../lib/entry/draft';
  import { t } from '../../lib/i18n/index.svelte';
  import { parseMoney } from '../../lib/money';
  import { amount } from '../../lib/month/text';
  import { skipWords } from '../../lib/rhythm';
  import Actions from './Actions.svelte';
  import AmountField from './AmountField.svelte';
  import Choice from './Choice.svelte';
  import Effects from './Effects.svelte';
  import Field from './Field.svelte';
  import Head from './Head.svelte';
  import ItemHistory from './ItemHistory.svelte';
  import Chip from '../categories/Chip.svelte';
  import Options from '../categories/Options.svelte';
  import Months from './Months.svelte';
  import RepeatFields from './RepeatFields.svelte';

  let { api, desk }: { api: Api; desk: Desk } = $props();

  const edit = $derived(desk.mode === 'edit-item');
  const fixed = $derived(desk.item.kind === 'fixed');
  const saving = $derived(desk.item.kind === 'saving');
  const KIND = {
    fixed: {
      item: 'plan.fixed_item',
      text: 'plan.kind_fixed_text',
      name: 'plan.name_fixed_example',
    },
    variable: {
      item: 'plan.envelope',
      text: 'plan.kind_variable_text',
      name: 'plan.name_variable_example',
    },
    saving: {
      item: 'plan.saving_item',
      text: 'plan.kind_saving_text',
      name: 'plan.name_saving_example',
    },
  } as const;
  const kind = $derived(KIND[desk.item.kind]);
  /** Where it can go, and the one it went to, should that no longer qualify. */
  const accounts = $derived.by(() => {
    const open = desk.savingAccounts;
    const chosen = desk.accountOf(desk.item.account);
    return chosen && !open.includes(chosen) ? [...open, chosen] : open;
  });
  const monthly = $derived(desk.item.repeat.choice === 'month');
  const once = $derived(desk.item.repeat.choice === 'once' && fixed);
  const minor = $derived(parseMoney(desk.item.amount, desk.currency));
  const title = $derived(
    edit && desk.planItem
      ? (versionOf(desk.planItem, desk.start)?.name ?? '')
      : t(once ? 'repeat.new_once' : 'plan.new'),
  );
  const over = $derived(t(edit ? kind.item : 'plan.the_plan'));
  const range = $derived(
    desk.open ? dayRange(desk.open.period.start, desk.open.period.end) : desk.monthName,
  );

  const note = $derived.by(() => {
    if (!minor) return t('plan.fx_type');
    const months = { month: desk.monthName, next: capital(desk.nextName) };
    if (monthly) return t('plan.fx_next', { ...months, amount: amount(minor, desk.currency) });
    return desk.item.when === 'next' ? t('repeat.fx_next', months) : t('repeat.fx_date');
  });

  function explain({ before, after }: MonthPreview): string {
    const now = edit ? desk.monthItem : undefined;
    if (now && now.payments.length > 0 && minor) {
      const paid = amount(now.actual_minor, desk.currency);
      if (fixed) return t('plan.fx_paid', { amount: paid });
      if (saving) return t('plan.fx_saved', { amount: paid });
      if (now.actual_minor > minor) {
        const over = amount(now.actual_minor - minor, desk.currency);
        return t('plan.fx_spent', { spent: paid, over });
      }
    }
    const left = (view: MonthPreview['after']) => view.month?.cascade.free_to_spend_minor ?? 0;
    return left(after) < 0 && left(before) >= 0 ? t('plan.fx_too_much') : '';
  }

  /** A category that can't be added, and why, until another is chosen. */
  let refused = $state<{ id: string; why: string } | null>(null);
  const covered = $derived(desk.item.categories);
  const same = $derived(
    !!desk.planItem &&
      covered.join() === (versionOf(desk.planItem, desk.start)?.categories ?? []).join(),
  );
  /** Covered here already, by itself or through its parent. */
  const has = (id: string) =>
    covered.includes(id) || covered.includes(desk.categoryOf(id)?.parent ?? '');

  function cover(id: string) {
    const why = id ? desk.coverRefused(id) : null;
    refused = why ? { id, why } : null;
    if (!id || why) return;
    const kept = covered.filter((one) => desk.categoryOf(one)?.parent !== id);
    desk.item.categories = [...kept, id];
  }

  /** The closed months from before the plan, the newest first. */
  let history = $state.raw<PlanHistory['months']>([]);
  $effect(() => {
    // Without them the form works all the same: it only can't offer them.
    api
      .planHistory(desk.today())
      .then(({ months }) => (history = [...months].reverse()))
      .catch(() => {});
  });
  /** The month named after the period that starts on `start`. */
  const monthOf = (start: string) => history.find((one) => one.start === start)?.month ?? start;
  const extended = $derived(
    edit ? desk.planItem?.versions.find((one) => one.before_plan && one.active) : undefined,
  );

  /** The form as it was when it asked about the closed months; another asks again. */
  let asked = $state('');
  const typed = $derived(JSON.stringify([desk.mode, desk.id, desk.item]));

  function back() {
    asked = '';
    desk.focus = { on: 'field' };
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!desk.item.since) void desk.saveItem();
    else if (desk.itemValid()) {
      asked = typed;
      desk.focus = { on: 'panel' };
    }
  }
</script>

{#if asked === typed}
  <ItemHistory {api} {desk} onBack={back} />
{:else}
  <form class="en-form" novalidate onsubmit={submit}>
    <Head {desk} {over} {title} />
    {#if !edit}
      <Choice
        name="entry-kind"
        label={t('plan.kind')}
        value={desk.item.kind}
        options={[
          { value: 'fixed', label: t('plan.kind_fixed') },
          { value: 'variable', label: t('plan.kind_variable') },
          // What was paid to someone is not kept.
          ...(desk.suggested ? [] : [{ value: 'saving' as const, label: t('plan.kind_saving') }]),
        ]}
        onChange={(chosen) => {
          desk.item.kind = chosen;
          if (chosen === 'saving' && !desk.item.account)
            desk.item.account = desk.savingAccounts[0]?.id ?? '';
        }}
      />
      <p class="field__hint">{t(kind.text)}</p>
    {/if}
    <Field id="entry-name" label={t('plan.name')} error={desk.errors.name}>
      {#snippet control(props)}
        <input
          {...props}
          maxlength="80"
          autocomplete="off"
          placeholder={t(kind.name)}
          bind:value={desk.item.name}
        />
      {/snippet}
    </Field>
    <AmountField
      label={t(monthly ? 'plan.amount' : once ? 'entry.amount' : 'repeat.amount')}
      currency={desk.currency}
      error={desk.errors.amount}
      bind:value={desk.item.amount}
    />
    <RepeatFields {desk} />
    {#if saving}
      <Field
        id="entry-account"
        label={t('plan.account')}
        hint={t(accounts.length > 0 ? 'plan.account_hint' : 'plan.account_none')}
        error={desk.errors.account}
      >
        {#snippet control(props)}
          <select {...props} bind:value={desk.item.account}>
            <option value="" disabled>{t('plan.account_choose')}</option>
            {#each accounts as account (account.id)}
              <option value={account.id}>{account.name}</option>
            {/each}
          </select>
        {/snippet}
      </Field>
    {/if}
    {#if hasDay(desk.item)}
      <Field
        id="entry-due"
        label={t('plan.due_day')}
        hint={t(saving ? 'plan.due_saving_hint' : 'plan.due_hint')}
        error={desk.errors.due}
      >
        {#snippet control(props)}
          <input
            {...props}
            inputmode="numeric"
            maxlength="2"
            autocomplete="off"
            placeholder="1–31"
            bind:value={desk.item.due}
          />
        {/snippet}
      </Field>
    {/if}
    {#if !saving}
      <div class="field">
        <label class="field__label" for="entry-covers">{t('plan.covers')}</label>
        {#if covered.length > 0}
          <ul class="ca-covers">
            {#each covered as id (id)}
              {@const category = desk.categoryOf(id)}
              <li class="ca-cover">
                <Chip {category} />
                <button
                  class="icon-btn"
                  type="button"
                  aria-label={t('plan.uncover', { name: category?.name ?? '' })}
                  onclick={() => (desk.item.categories = covered.filter((one) => one !== id))}
                >
                  ✕
                </button>
              </li>
            {/each}
          </ul>
        {/if}
        <select
          id="entry-covers"
          class={refused ? 'input input--error' : 'input'}
          aria-invalid={refused ? 'true' : undefined}
          aria-describedby="entry-covers-hint"
          value={refused?.id ?? ''}
          onchange={(e) => {
            cover(e.currentTarget.value);
            // What was added is a chip now; the select offers the next.
            e.currentTarget.value = refused?.id ?? '';
          }}
        >
          <option value="">{t('plan.cover_add')}</option>
          <Options categories={desk.categories} kind="expense" without={has} />
        </select>
        <span
          class={refused ? 'field__error' : 'field__hint'}
          id="entry-covers-hint"
          role={refused ? 'alert' : undefined}
        >
          {refused?.why ?? t('plan.covers_hint')}
        </span>
      </div>
    {/if}
    <Months
      {desk}
      legend={t('plan.applies_from')}
      options={[
        {
          value: 'now',
          label: t('plan.now', { month: capital(desk.monthName) }),
          text: t('plan.now_text', { range }),
        },
        {
          value: 'next',
          label: t('plan.next', { month: capital(desk.nextName) }),
          text: t('plan.next_text', { month: capital(desk.monthName) }),
        },
      ]}
    />
    {#if history.length > 0}
      <Field
        id="entry-since"
        label={t('plan.since')}
        hint={extended
          ? t('plan.since_extended', { month: monthYear(monthOf(extended.applies_from)) })
          : t('plan.since_hint')}
      >
        {#snippet control(props)}
          <select {...props} bind:value={desk.item.since}>
            <option value="">{t(extended ? 'plan.since_keep' : 'plan.since_no')}</option>
            {#each history as { start, month } (start)}
              <option value={start}>{t('plan.since_month', { month: monthYear(month) })}</option>
            {/each}
          </select>
        {/snippet}
      </Field>
    {:else}
      <p class="field__hint">{t('plan.closed_keep')}</p>
    {/if}
    <Effects
      {api}
      change={desk.change}
      today={desk.today()}
      {note}
      {explain}
      plan
      envelopes={same ? [] : [desk.id]}
    />
    <Actions {desk}>
      <button class="btn" type="submit" disabled={refused !== null}>
        {t(
          desk.item.since
            ? 'plan.history_review'
            : desk.failed
              ? 'entry.try_again'
              : edit
                ? 'entry.save'
                : 'plan.add',
        )}
      </button>
      {#if edit}
        <div class="en-acts__row">
          {#if desk.canSkip}
            <button
              class="btn btn--secondary"
              type="button"
              onclick={() => desk.show('skip-item', desk.id)}
            >
              {desk.monthItem?.status === 'skipped'
                ? t('month.unskip')
                : skipWords(desk.monthItem, '', desk.monthName).label}
            </button>
          {/if}
          <button
            class="btn btn--danger"
            type="button"
            onclick={() => desk.show('delete-item', desk.id)}
          >
            {t(desk.canSkip ? 'entry.delete' : 'plan.delete')}
          </button>
        </div>
      {/if}
    </Actions>
  </form>
{/if}

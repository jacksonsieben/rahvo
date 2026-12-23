<!-- A new fixed item or envelope, or changing one from a month on. -->
<script lang="ts">
  import type { Api, MonthPreview } from '../../lib/api/client';
  import { capital, dayRange } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { versionOf } from '../../lib/entry/draft';
  import { t } from '../../lib/i18n/index.svelte';
  import { parseMoney } from '../../lib/money';
  import { amount } from '../../lib/month/text';
  import Actions from './Actions.svelte';
  import AmountField from './AmountField.svelte';
  import Choice from './Choice.svelte';
  import Effects from './Effects.svelte';
  import Field from './Field.svelte';
  import Head from './Head.svelte';
  import Chip from '../categories/Chip.svelte';
  import Options from '../categories/Options.svelte';
  import Months from './Months.svelte';

  let { api, desk }: { api: Api; desk: Desk } = $props();

  const edit = $derived(desk.mode === 'edit-item');
  const fixed = $derived(desk.item.kind === 'fixed');
  const minor = $derived(parseMoney(desk.item.amount, desk.currency));
  const title = $derived(
    edit && desk.planItem ? (versionOf(desk.planItem, desk.start)?.name ?? '') : t('plan.new'),
  );
  const over = $derived(t(edit ? (fixed ? 'plan.fixed_item' : 'plan.envelope') : 'plan.the_plan'));
  const range = $derived(
    desk.open ? dayRange(desk.open.period.start, desk.open.period.end) : desk.monthName,
  );

  const note = $derived(
    minor
      ? t('plan.fx_next', {
          month: desk.monthName,
          next: capital(desk.nextName),
          amount: amount(minor, desk.currency),
        })
      : t('plan.fx_type'),
  );

  function explain({ before, after }: MonthPreview): string {
    const now = edit ? desk.monthItem : undefined;
    if (now && now.payments.length > 0 && minor) {
      const paid = amount(now.actual_minor, desk.currency);
      if (fixed) return t('plan.fx_paid', { amount: paid });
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

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void desk.saveItem();
  }
</script>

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
      ]}
      onChange={(kind) => (desk.item.kind = kind)}
    />
    <p class="field__hint">{t(fixed ? 'plan.kind_fixed_text' : 'plan.kind_variable_text')}</p>
  {/if}
  <Field id="entry-name" label={t('plan.name')} error={desk.errors.name}>
    {#snippet control(props)}
      <input
        {...props}
        maxlength="80"
        autocomplete="off"
        placeholder={t(fixed ? 'plan.name_fixed_example' : 'plan.name_variable_example')}
        bind:value={desk.item.name}
      />
    {/snippet}
  </Field>
  <AmountField
    label={t('plan.amount')}
    currency={desk.currency}
    error={desk.errors.amount}
    bind:value={desk.item.amount}
  />
  {#if fixed}
    <Field
      id="entry-due"
      label={t('plan.due_day')}
      hint={t('plan.due_hint')}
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
  <p class="field__hint">{t('plan.closed_keep')}</p>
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
      {t(desk.failed ? 'entry.try_again' : edit ? 'entry.save' : 'plan.add')}
    </button>
    {#if edit}
      <div class="en-acts__row">
        {#if desk.canSkip}
          <button
            class="btn btn--secondary"
            type="button"
            onclick={() => desk.show('skip-item', desk.id)}
          >
            {t(desk.monthItem?.status === 'skipped' ? 'month.unskip' : 'plan.skip')}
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

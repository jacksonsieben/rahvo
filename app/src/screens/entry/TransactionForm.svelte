<!-- Writing a transaction, or editing one written by hand. -->
<script lang="ts">
  import type { Api, MonthPreview, PlanItem } from '../../lib/api/client';
  import { hasDays } from '../../lib/cards';
  import { monthName } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { totalOf } from '../../lib/categories';
  import { TINT, type Shape } from '../../lib/dm';
  import { countsIn, draftKind, versionOf } from '../../lib/entry/draft';
  import { t } from '../../lib/i18n/index.svelte';
  import { parseMoney } from '../../lib/money';
  import { mark } from '../../lib/month/cascade';
  import { amount } from '../../lib/month/text';
  import Svg from '../../lib/ui/Svg.svelte';
  import Options from '../categories/Options.svelte';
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
  const kind = $derived(draftKind(draft, desk.items, desk.categories, desk.onCard));
  /** A saving is worked out from its plan item: it takes no category. */
  const saving = $derived(desk.items.find(({ id }) => id === draft.what)?.type === 'saving');
  /** What money that only moves is called: on a card, it pays the statement. */
  const moves = $derived.by(() => {
    if (draft.direction === 'out') return 'category.not_spending';
    return desk.onCard ? 'cards.is_payment_option' : 'category.not_income';
  });
  /** A purchase on a card whose statements are known may be paid in instalments. */
  const splits = $derived.by(() => {
    const account = desk.accountOf(draft.account);
    return (
      draft.direction === 'out' &&
      draft.category !== 'transfer' &&
      account?.card?.settings.entry === 'purchases' &&
      hasDays(account)
    );
  });
  const counted = $derived(desk.items.find(({ id }) => id === desk.draftItem));
  const shape = $derived<Shape>(
    counted?.type === 'fixed' ? 'square' : counted?.type === 'variable' ? 'triangle' : 'quarter',
  );
  const follows = $derived.by(() => {
    if (counted) return t('category.follow_item');
    return t(draft.category === 'none' ? 'category.follow_none' : 'category.follow_uncovered');
  });

  /** A change to what the money is takes away a category of the other kind. */
  function rethink(change: () => void) {
    const before = kind;
    change();
    const now = draftKind(
      { ...desk.tx, category: 'none' },
      desk.items,
      desk.categories,
      desk.onCard,
    );
    if (now !== before && draft.category !== 'transfer') desk.tx.category = 'none';
  }
  const countIn = (what: string) => rethink(() => (desk.tx.what = what));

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
    if (draft.category === 'transfer') return t('entry.fx_transfer');
    const envelope = counted?.type === 'variable';
    const same = before.month?.cascade.free_now_minor === after.month?.cascade.free_now_minor;
    const category = desk.categoryOf(draft.category);
    const total = category && totalOf(after.month, desk.categories, category.id);
    return [
      envelope && same && t('entry.fx_set_aside'),
      category &&
        t('category.fx', { name: category.name, amount: amount(total ?? 0, desk.currency) }),
    ]
      .filter(Boolean)
      .join(' ');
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
      desk.tx.category = 'none';
      desk.tx.what = null;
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
  {#if !saving}
    <Field id="entry-category" label={t('category.title')} hint={t('category.hint')}>
      {#snippet control(props)}
        <select {...props} bind:value={desk.tx.category}>
          <option value="none">{t('category.none')}</option>
          <Options categories={desk.categories} {kind} current={draft.category} />
          <option value="transfer">
            {t(moves)}
          </option>
        </select>
      {/snippet}
    </Field>
  {/if}
  {#if draft.category === 'transfer'}
    <!-- Between the person's accounts: it counts against nothing. -->
  {:else if draft.what === null}
    <div class="ca-follow">
      <Svg svg={mark(shape, TINT[shape])} />
      <span>
        {t('category.counts_in')}
        <b>{counted ? named(counted) : t('category.outside')}</b>
        <span class="d-block field__hint">{follows}</span>
      </span>
      <button class="mo-act" type="button" onclick={() => countIn(desk.draftItem ?? 'none')}>
        {t('category.change')}
      </button>
    </div>
  {:else}
    <Field id="entry-what" label={t('category.counts_in')} hint={t('category.chosen')}>
      {#snippet control(props)}
        <select
          {...props}
          value={draft.what ?? 'none'}
          onchange={(e) => countIn(e.currentTarget.value)}
        >
          <option value="none">{t('entry.not_planned')}</option>
          {#each groups as group (group.label)}
            <optgroup label={group.label}>
              {#each group.items as item (item.id)}
                <option value={item.id}>{named(item)}</option>
              {/each}
            </optgroup>
          {/each}
        </select>
      {/snippet}
    </Field>
  {/if}
  <Effects
    {api}
    change={desk.change}
    today={desk.today()}
    {note}
    {explain}
    envelopes={[edit && desk.transaction ? countsIn(desk.transaction) : null, desk.draftItem]}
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
      <select
        {...props}
        value={draft.account}
        onchange={(e) => {
          const account = e.currentTarget.value;
          rethink(() => (desk.tx.account = account));
        }}
      >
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
      <button class="btn btn--ghost" type="button" onclick={() => desk.saveTransaction('another')}>
        {t('entry.add_another')}
      </button>
      {#if splits}
        <button class="btn btn--ghost" type="button" onclick={() => desk.saveTransaction('split')}>
          {t('cards.split_add')}
        </button>
      {/if}
    {/if}
  </Actions>
</form>

<!--
  One instalment of a split purchase, corrected: how much of the purchase it pays,
  and which of the bank's lines are the interest and the tax inside it.
-->
<script lang="ts">
  import type { Api, InstalmentCharge, InstalmentPlan, StatementLine } from '../../lib/api/client';
  import { monthName, shortDay } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { hasTheRest } from '../../lib/instalments';
  import { amount } from '../../lib/month/text';
  import Actions from '../entry/Actions.svelte';
  import Field from '../entry/Field.svelte';
  import Head from '../entry/Head.svelte';

  let { api, desk, plan }: { api: Api; desk: Desk; plan: InstalmentPlan } = $props();

  const currency = $derived(desk.accountOf(plan.account_id)?.currency ?? desk.currency);
  const figure = (minor: number) => amount(minor, currency);
  const one = $derived(plan.instalments.find(({ number }) => number === desk.correction.number));
  /** Only a statement that began has lines of the bank. */
  const month = $derived(
    plan.interest && (one?.state === 'billed' || one?.state === 'open') ? one.month : null,
  );

  /** The bank's lines that may be its interest or tax: what else was charged then. */
  let lines = $state.raw<StatementLine[]>([]);

  $effect(() => {
    lines = [];
    if (!month) return;
    let current = true;
    linesOf(plan.account_id, month).then(
      (found) => {
        if (current) lines = found;
      },
      // Without them, its capital can still be corrected.
      () => {},
    );
    return () => {
      current = false;
    };
  });

  /** Of that statement and the next one: a bank may charge a few days late. */
  async function linesOf(card: string, from: string): Promise<StatementLine[]> {
    const view = await api.card(desk.today(), card, from);
    // The newest come first.
    const next = view.statements.filter((statement) => statement.month > from).at(-1);
    const after = next ? await api.card(desk.today(), card, next.month) : null;
    const all = [view, after].flatMap((found) => found?.shown?.lines ?? []);
    const free = all.filter((line) => !line.instalment && line.amount_minor < 0);
    return [...new Map(free.map((line) => [line.id, line])).values()];
  }

  function choices({ by_hand, transaction_id, amount_minor }: InstalmentCharge) {
    const found = !by_hand && transaction_id !== null;
    const said = by_hand && transaction_id !== null;
    return [
      {
        value: '',
        label: found
          ? t('cards.charge_found', { amount: figure(amount_minor) })
          : t('cards.charge_worked_out'),
      },
      ...(said
        ? [
            {
              value: transaction_id,
              label: t('cards.charge_said', { amount: figure(amount_minor) }),
            },
          ]
        : []),
      // Once saved, the one that was chosen is still among them for a moment.
      ...lines
        .filter(({ id }) => id !== transaction_id)
        .map((line) => ({
          value: line.id,
          label: `${line.name || '—'} · ${shortDay(line.on)} · ${figure(0 - line.amount_minor)}`,
        })),
    ];
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void desk.saveCorrection();
  }
</script>

{#snippet charge(which: 'interest' | 'tax', label: string, charged: InstalmentCharge)}
  <Field id="entry-{which}" {label}>
    {#snippet control(props)}
      <select
        {...props}
        value={desk.correction[which]}
        onchange={(e) => (desk.correction[which] = e.currentTarget.value)}
      >
        {#each choices(charged) as choice (choice.value)}
          <option value={choice.value}>{choice.label}</option>
        {/each}
      </select>
    {/snippet}
  </Field>
{/snippet}

{#if one}
  <form class="en-form" novalidate onsubmit={submit}>
    <Head
      {desk}
      over={plan.name || '—'}
      title={t('cards.inst_line', { number: one.number, count: plan.instalments.length })}
    />
    <p class="small muted">
      {t('cards.plan_on', { month: monthName(one.month) })} · {figure(one.amount_minor)}
    </p>
    {#if hasTheRest(plan, one)}
      <p class="small muted">{t('cards.capital_rest')}</p>
    {:else}
      <Field
        id="entry-capital"
        label={t('cards.capital')}
        hint={t('cards.capital_hint')}
        error={desk.errors.capital}
      >
        {#snippet control(props)}
          <input
            {...props}
            inputmode="decimal"
            autocomplete="off"
            bind:value={desk.correction.capital}
          />
        {/snippet}
      </Field>
    {/if}
    {#if one.charges && month}
      {@render charge('interest', t('cards.charge_interest'), one.charges.interest)}
      {@render charge('tax', t('cards.charge_tax'), one.charges.tax)}
      <p class="small muted">{t('cards.charge_text')}</p>
    {/if}
    <Actions {desk}>
      <div class="en-acts__row">
        <button class="btn btn--secondary" type="button" onclick={() => desk.show('plan', plan.id)}>
          {t('entry.back')}
        </button>
        <button class="btn" type="submit" disabled={desk.busy}>{t('cards.correct_save')}</button>
      </div>
    </Actions>
  </form>
{/if}

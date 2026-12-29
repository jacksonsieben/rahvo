<!--
  Before saving a plan item that also goes to closed months, the ones from before
  the plan: how many change, and how their lines do.
-->
<script lang="ts">
  import type { Api, ClosedMonthPreview } from '../../lib/api/client';
  import { capital, monthYear } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { previewOf } from '../../lib/entry/preview.svelte';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { mark } from '../../lib/month/cascade';
  import { amount } from '../../lib/month/text';
  import Svg from '../../lib/ui/Svg.svelte';
  import Actions from './Actions.svelte';
  import Head from './Head.svelte';

  let { api, desk, onBack }: { api: Api; desk: Desk; onBack: () => void } = $props();

  const tried = previewOf(
    () => desk.change,
    (change) => api.previewMonth(desk.today(), change),
  );
  const closed = $derived(tried.answer?.closed ?? null);

  const LINES = [
    ['month.line_fixed', 'fixed_minor'],
    ['month.line_saving', 'saving_minor'],
    ['month.line_variable', 'variable_minor'],
    ['month.line_unplanned_closed', 'unplanned_minor'],
    ['month.line_overrun', 'overrun_minor'],
  ] as const;

  /** The lines that change, added up over the months, and each result that does. */
  const rows = $derived.by(() => {
    const months = closed ?? [];
    const lines = LINES.map(([label, line]) => {
      const sum = (side: 'before' | 'after') =>
        months.reduce((total, month) => total + month[side][line], 0);
      return { label: t(label), before: sum('before'), after: sum('after') };
    });
    const results = months.map(({ month, before, after }) => ({
      label: capital(t('month.result_of', { month: monthYear(month) })),
      before: before.result_minor,
      after: after.result_minor,
    }));
    return [...lines, ...results].filter((row) => row.before !== row.after);
  });
  const same = $derived(
    closed?.every(({ before, after }) => before.result_minor === after.result_minor) ?? false,
  );

  function howMany(months: ClosedMonthPreview[]): string {
    const [first, last] = [months[0], months.at(-1)];
    if (!first || !last) return t('plan.history_none');
    return tn('plan.history_months', months.length, {
      month: monthYear(first.month),
      last: monthYear(last.month),
    });
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void desk.saveItem();
  }
</script>

<form class="en-form" novalidate onsubmit={submit}>
  <Head {desk} over={desk.item.name.trim()} title={t('plan.history_ask')} />
  <div class="en-fx" aria-live="polite">
    <p class="overline">{t('plan.history_changes')}</p>
    {#if tried.failed}
      <p>{t('entry.fx_failed')}</p>
    {:else if !closed}
      <p>{t('entry.fx_working')}</p>
    {:else}
      <p class="ca-closed"><Svg svg={mark('diamond')} /><b>{howMany(closed)}</b></p>
      <dl class="mo-sum">
        {#each rows as row (row.label)}
          <div>
            <dt>{row.label}</dt>
            <dd class="amount">
              <s>{amount(row.before, desk.currency)} →</s>
              <b>{amount(row.after, desk.currency)}</b>
            </dd>
          </div>
        {/each}
      </dl>
      {#if same && closed.length > 0}<p>{t('plan.history_same')}</p>{/if}
    {/if}
  </div>
  <p class="small muted">{t('plan.history_text')}</p>
  <Actions {desk}>
    <button class="btn" type="submit" disabled={!closed && !tried.failed}>
      {closed && closed.length > 0
        ? tn('plan.history_save', closed.length)
        : t(desk.failed ? 'entry.try_again' : 'entry.save')}
    </button>
    <button class="btn btn--secondary" type="button" onclick={onBack}>
      {t('plan.history_back')}
    </button>
  </Actions>
</form>

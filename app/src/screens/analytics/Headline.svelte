<!-- What was spent, against its usual, and the four lines of the period. -->
<script lang="ts">
  import {
    dayFact,
    isOpen,
    isRange,
    periodName,
    periodSoFar,
    spentText,
    type LineName,
  } from '../../lib/analytics.svelte';
  import type { Spending } from '../../lib/api/client';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { amount } from '../../lib/month/text';
  import DotFigure from '../../lib/ui/DotFigure.svelte';

  let {
    spending,
    currency,
    onOpen,
  }: { spending: Spending; currency: string; onOpen: (line: LineName) => void } = $props();

  const open = $derived(isOpen(spending));
  const over = $derived.by(() => {
    if (isRange(spending)) return `${t('analytics.spent')} · ${periodSoFar(spending)}`;
    return open
      ? t('analytics.spent_so_far')
      : t('analytics.spent_in', { month: periodName(spending) });
  });

  interface Fact {
    before?: string;
    lead: string;
    rest: string;
  }

  const usual = $derived.by((): Fact => {
    const { usual_minor, usual_needs, partial, period } = spending;
    if (partial && !open) return { lead: '—', rest: t('analytics.partial_why') };
    if (usual_minor === null) return { lead: '—', rest: tn('analytics.no_usual', usual_needs) };
    return {
      before: t('analytics.usually_word'),
      lead: amount(usual_minor, currency),
      rest: open ? t('analytics.by_day', { day: period.day ?? 0 }) : t('analytics.a_period'),
    };
  });
  const facts = $derived.by((): Fact[] => {
    if (isRange(spending)) {
      const count = spending.added.length;
      return [
        { lead: String(count), rest: tn('analytics.periods_added', count) },
        { lead: '', rest: t('analytics.never_averages') },
      ];
    }
    return open ? [usual, dayFact(spending)] : [usual];
  });

  const lines = $derived<{ line: LineName; value: string; tone: string }[]>([
    {
      line: 'came_in',
      value: amount(spending.came_in_minor, currency, { sign: true }),
      tone: spending.came_in_minor > 0 ? 'amount--in' : '',
    },
    { line: 'spent', value: spentText(spending.spent_minor, currency), tone: '' },
    { line: 'kept', value: spentText(spending.kept_minor, currency), tone: '' },
    {
      line: 'left',
      value: amount(spending.left_minor, currency),
      tone: spending.left_minor < 0 ? 'amount--bad' : '',
    },
  ]);
</script>

<section class="card" aria-label={over}>
  <p class="overline">{over}</p>
  <div class="an-head__fig"><DotFigure minor={spending.spent_minor} {currency} height={40} /></div>
  <ul class="mo-hero__facts an-head__facts">
    {#each facts as fact (fact.rest)}
      <li>
        {fact.before ?? ''}
        {#if fact.lead}<b>{fact.lead}</b>{/if}
        {fact.rest}
      </li>
    {/each}
  </ul>
  <div class="an-lines">
    {#each lines as { line, value, tone } (line)}
      <button type="button" class="an-line" onclick={() => onOpen(line)}>
        <span>{t(`analytics.${line}`)}</span>
        <span class="amount {tone}">{value}</span>
      </button>
    {/each}
  </div>
</section>

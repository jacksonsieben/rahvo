<!-- How the projection of the open period is worked out, sum by sum. -->
<script lang="ts">
  import type { Projection } from '../../lib/api/client';
  import { capital, monthName } from '../../lib/dates';
  import { t } from '../../lib/i18n/index.svelte';
  import { money } from '../../lib/money';
  import { amount } from '../../lib/month/text';
  import Sum from '../month/Sum.svelte';

  let {
    projection,
    close,
    currency,
  }: {
    projection: Projection;
    close: NonNullable<Projection['close']>;
    currency: string;
  } = $props();

  const minus = (minor: number) => money(0 - minor, currency);

  const unplanned = $derived.by(() => {
    const { days } = projection.period;
    const day = projection.period.day ?? 0;
    switch (close.method) {
      case 'usual':
        return day < days
          ? t('analytics.unplanned_usual', { from: day + 1, to: days })
          : t('analytics.unplanned_none');
      case 'pace':
        return t('analytics.unplanned_pace', {
          amount: amount(close.unplanned_so_far_minor, currency),
          day,
          days: days - day,
        });
      case 'no_end_date':
        return t('analytics.unplanned_no_end');
    }
  });
  const toCome = $derived({ label: unplanned, value: minus(close.unplanned_to_come_minor) });
</script>

<p class="overline">
  {t('analytics.month_estimate', { month: capital(monthName(projection.period.month)) })}
</p>
<h2 class="an-d__h" id="analytics-panel">{t('analytics.method')}</h2>
<p class="mo-detail__why">{t('analytics.method_text')}</p>
<Sum
  rows={[
    { label: t('analytics.spent_so_far'), value: minus(close.spent_so_far_minor) },
    { label: t('analytics.fixed_to_come'), value: minus(close.fixed_to_come_minor) },
    { label: t('analytics.variable_to_come'), value: minus(close.variable_to_come_minor) },
    toCome,
    { label: t('analytics.spent_at_close_total'), value: minus(close.spent_minor), total: true },
  ]}
/>
<p class="overline an-ov">{t('analytics.and_so')}</p>
<Sum
  rows={[
    { label: t('analytics.free_now'), value: money(close.free_now_minor, currency) },
    toCome,
    {
      label: t('analytics.free_at_close_total'),
      value: money(close.free_minor, currency),
      total: true,
    },
  ]}
/>
<p class="an-note">
  {t('analytics.method_foot', { amount: amount(close.saving_to_come_minor, currency) })}
</p>

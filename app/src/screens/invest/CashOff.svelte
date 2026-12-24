<!-- Why Rahvo's cash isn't Trading 212's: the sum it checked, line by line. -->
<script lang="ts">
  import type { CashCheck } from '../../lib/api/client';
  import { isoDay, shortDay } from '../../lib/dates';
  import { t } from '../../lib/i18n/index.svelte';
  import { movementName } from '../../lib/investments';
  import { money } from '../../lib/money';
  import { moment } from '../../lib/trading212';
  import Sum from '../month/Sum.svelte';

  let { check, currency, now }: { check: CashCheck; currency: string; now: Date } = $props();

  const rows = $derived([
    ...(check.matched
      ? [
          {
            label: t('invest.check_matched', { time: moment(check.matched.at, now) }),
            value: money(check.matched.cash_minor, currency),
          },
        ]
      : []),
    ...check.since.map((change) => ({
      label: `${shortDay(isoDay(new Date(change.at)))} · ${movementName(change)}`,
      value: money(change.amount_minor, currency, { sign: true }),
    })),
    {
      label: t('invest.check_expects'),
      value: money(check.reported_minor - check.off_minor, currency),
    },
    { label: t('invest.check_says'), value: money(check.reported_minor, currency) },
    { label: t('invest.check_off'), value: money(check.off_minor, currency), total: true },
  ]);
</script>

<p class="small muted">{t('invest.check_text')}</p>
<Sum {rows} />
<p class="small muted">{t('invest.check_foot')}</p>

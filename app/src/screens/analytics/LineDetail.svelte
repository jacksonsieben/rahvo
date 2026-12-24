<!-- What one of the four lines is made of, or what is in no total. -->
<script lang="ts">
  import { categoryName, isOpen, type LineName } from '../../lib/analytics.svelte';
  import type { MonthTransaction, Spending } from '../../lib/api/client';
  import { capital, monthName } from '../../lib/dates';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { money } from '../../lib/money';
  import Amount from '../../lib/ui/Amount.svelte';
  import Sum from '../month/Sum.svelte';
  import TransactionList from '../month/TransactionList.svelte';

  let {
    line,
    spending,
    currency,
  }: { line: LineName | 'left_out'; spending: Spending; currency: string } = $props();

  const month = $derived(capital(monthName(spending.period.month)));
  const plus = (minor: number) => money(minor, currency, { sign: true });
  const minus = (minor: number) => money(0 - minor, currency);

  interface Behind {
    total: string;
    parts: { label: string; value: string }[];
    transactions: MonthTransaction[];
  }

  const behind = $derived.by((): Behind | null => {
    switch (line) {
      case 'came_in':
        return {
          total: plus(spending.came_in_minor),
          parts: [
            { label: t('month.main_income'), value: plus(spending.main_income_minor) },
            { label: t('analytics.other_income'), value: plus(spending.other_income_minor) },
          ],
          transactions: spending.income,
        };
      case 'spent':
        return {
          total: minus(spending.spent_minor),
          parts: spending.categories.map((category) => ({
            label: categoryName(category),
            value: minus(category.spent_minor),
          })),
          transactions: [],
        };
      case 'kept':
        return {
          total: minus(spending.kept_minor),
          parts: spending.kept.map(({ name, amount_minor }) => ({
            label: name || t('analytics.kept_elsewhere'),
            value: minus(amount_minor),
          })),
          transactions: spending.kept_transactions,
        };
      case 'left':
        return {
          total: money(spending.left_minor, currency),
          parts: [
            { label: t('analytics.came_in'), value: plus(spending.came_in_minor) },
            { label: t('analytics.spent'), value: minus(spending.spent_minor) },
            { label: t('analytics.kept'), value: minus(spending.kept_minor) },
          ],
          transactions: [],
        };
      case 'left_out':
        return null;
    }
  });
</script>

<p class="overline">{isOpen(spending) ? t('analytics.month_so_far', { month }) : month}</p>
<h2 class="an-d__h" id="analytics-panel">{t(`analytics.${line}`)}</h2>
{#if behind}
  <p class="mo-detail__fig amount"><Amount value={behind.total} /></p>
  <p class="mo-detail__why">{t(`analytics.${line}_text`)}</p>
  <Sum
    rows={[...behind.parts, { label: t(`analytics.${line}`), value: behind.total, total: true }]}
  />
  {#if behind.transactions.length > 0}
    <p class="overline an-ov">{tn('analytics.transactions', behind.transactions.length)}</p>
    <TransactionList transactions={[...behind.transactions].reverse()} {currency} />
  {/if}
{:else}
  <p class="mo-detail__why an-gap">{t('analytics.left_out_text')}</p>
  {#each spending.left_out as other (other.currency)}
    <p class="overline an-ov">
      {other.currency} · {tn('analytics.transactions', other.transactions.length)}
    </p>
    <TransactionList transactions={[...other.transactions].reverse()} currency={other.currency} />
  {/each}
{/if}

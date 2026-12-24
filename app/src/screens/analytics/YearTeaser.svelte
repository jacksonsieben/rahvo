<!-- What the year adds to the accounts, and the way to it. -->
<script lang="ts">
  import type { Projection } from '../../lib/api/client';
  import { t } from '../../lib/i18n/index.svelte';
  import { amount } from '../../lib/month/text';
  import Icon from '../../lib/ui/Icon.svelte';

  let {
    year,
    currency,
    onOpen,
  }: { year: Projection['year']; currency: string; onOpen: () => void } = $props();

  const { so_far, projected } = $derived(year);
</script>

<button type="button" class="card an-year" onclick={onOpen}>
  <span class="overline">{t('analytics.the_year', { year: year.year })}</span>
  <span class="an-year__row">
    <span>{t('analytics.kept_so_far')}</span>
    <b class="amount">{amount(so_far.kept_minor + so_far.left_minor, currency)}</b>
  </span>
  <span class="an-year__row">
    <span>{t('analytics.projected_estimate')}</span>
    <b class="amount">
      {projected ? amount(projected.kept_minor + projected.left_minor, currency) : '—'}
    </b>
  </span>
  <span class="an-year__go">{t('analytics.see_year')} <Icon name="forward" /></span>
</button>

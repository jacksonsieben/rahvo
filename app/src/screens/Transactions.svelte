<!-- Transactions before any bank: the empty list and a faded preview. -->
<script lang="ts">
  import { locale, t } from '../lib/i18n/index.svelte';
  import { navigate } from '../lib/router.svelte';
  import Amount from '../lib/ui/Amount.svelte';
  import EmptyState from '../lib/ui/EmptyState.svelte';
  import Icon from '../lib/ui/Icon.svelte';

  const money = $derived(new Intl.NumberFormat(locale(), { style: 'currency', currency: 'EUR' }));
</script>

<div class="field__control">
  <input
    class="input"
    style="padding-left: 48px"
    type="search"
    placeholder={t('transactions.search')}
    disabled
    aria-label={t('transactions.search_label')}
  />
  <span class="icon-btn" style="left: 0; right: auto; pointer-events: none">
    <Icon name="search" />
  </span>
</div>

<section class="card lattice">
  <EmptyState art="list" title={t('transactions.empty_title')} text={t('transactions.empty_text')}>
    {#snippet actions()}
      <a class="btn" href="/accounts" onclick={(e) => navigate(e, '/accounts')}>
        {t('month.connect')}
      </a>
    {/snippet}
  </EmptyState>
</section>

<section aria-label={t('transactions.preview_label')}>
  <div class="section-title"><h2>{t('transactions.preview')}</h2></div>
  <div class="card card--flush" style="opacity: .55" aria-hidden="true">
    <ul class="list">
      <li class="lrow">
        <span class="lrow__lead">PD</span>
        <span class="lrow__body">
          <span class="lrow__title d-block">{t('transactions.sample_shop')}</span>
          <span class="lrow__meta d-block">{t('transactions.sample_shop_meta')}</span>
        </span>
        <Amount
          decorative
          class="lrow__trail amount"
          value={money.format(-23.4).replace('-', '−')}
        />
      </li>
      <li class="lrow">
        <span class="lrow__lead">SA</span>
        <span class="lrow__body">
          <span class="lrow__title d-block">{t('transactions.sample_salary')}</span>
          <span class="lrow__meta d-block">{t('transactions.sample_salary_meta')}</span>
        </span>
        <Amount decorative class="lrow__trail amount amount--in" value="+{money.format(2150)}" />
      </li>
      <li class="lrow">
        <span class="lrow__lead"><Icon name="review" /></span>
        <span class="lrow__body">
          <span class="lrow__title d-block">{t('transactions.sample_savings')}</span>
          <span class="lrow__meta d-block">{t('transactions.sample_transfer')}</span>
        </span>
        <Amount decorative class="lrow__trail amount amount--transfer" value={money.format(300)} />
      </li>
    </ul>
  </div>
</section>

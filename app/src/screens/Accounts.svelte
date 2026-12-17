<!--
  Accounts before any bank. Connecting a bank and adding an account by hand
  come with their own issues: here the buttons show the way but do nothing yet.
  On a server without open banking credentials, it says that this is why.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { Api, Me } from '../lib/api/client';
  import { t } from '../lib/i18n/index.svelte';
  import EmptyFigure from '../lib/ui/EmptyFigure.svelte';
  import EmptyState from '../lib/ui/EmptyState.svelte';
  import Icon from '../lib/ui/Icon.svelte';

  let { api, me }: { api: Api; me: Me } = $props();

  /** Whether the server can connect banks; unknown until it answers. */
  let configured = $state<boolean>();

  onMount(async () => {
    try {
      configured = (await api.openBanking()).configured;
    } catch {
      // Unknown: the screen says nothing about it.
    }
  });
</script>

<section>
  <div class="section-title">
    <h2>{t('accounts.total')}</h2>
    <span class="caption">{t('accounts.count', { count: 0 })}</span>
  </div>
  <div class="card"><EmptyFigure size="md" /></div>
</section>

<section>
  <div class="section-title"><h2>{t('accounts.connections')}</h2></div>
  <div class="card lattice">
    <EmptyState art="bank" title={t('accounts.empty_title')} text={t('accounts.empty_text')}>
      {#snippet actions()}
        <button
          class="btn"
          type="button"
          aria-disabled="true"
          aria-describedby={configured === false ? 'no-credentials' : undefined}
          title={configured === false ? undefined : t('settings.later')}
        >
          <Icon name="plus" />{t('month.connect')}
        </button>
      {/snippet}
    </EmptyState>
    {#if configured === false}
      <div class="banner" role="status">
        <Icon name="info" />
        <div id="no-credentials">
          {t('accounts.no_credentials')}
          {t(me.is_admin ? 'accounts.no_credentials_admin' : 'accounts.no_credentials_ask')}
        </div>
      </div>
    {/if}
  </div>
</section>

<section>
  <div class="section-title"><h2>{t('accounts.by_hand_section')}</h2></div>
  <div class="card card--flush">
    <button class="lrow" type="button" aria-disabled="true" title={t('settings.later')}>
      <span class="lrow__lead"><Icon name="plus" /></span>
      <span class="lrow__body">
        <span class="lrow__title d-block">{t('accounts.by_hand')}</span>
        <span class="lrow__meta d-block">{t('accounts.by_hand_text')}</span>
      </span>
      <Icon name="chevron" class="lrow__chev" />
    </button>
  </div>
</section>

<section aria-label={t('accounts.preview_label')}>
  <div class="section-title"><h2>{t('accounts.preview')}</h2></div>
  <div class="card card--flush" style="opacity: .55" aria-hidden="true">
    <ul class="list">
      <li class="lrow">
        <span class="lrow__lead">BK</span>
        <span class="lrow__body">
          <span class="lrow__title d-block">{t('accounts.sample_bank')}</span>
          <span class="lrow__meta d-block">{t('accounts.sample_bank_meta')}</span>
        </span>
        <span class="lrow__trail"><span class="chip chip--ok">{t('accounts.active')}</span></span>
      </li>
      <li class="lrow">
        <span class="lrow__lead">MC</span>
        <span class="lrow__body">
          <span class="lrow__title d-block">{t('accounts.sample_multi')}</span>
          <span class="lrow__meta d-block">{t('accounts.sample_multi_meta')}</span>
        </span>
        <span class="lrow__trail">
          <span class="chip chip--warn">{t('accounts.expiring')}</span>
        </span>
      </li>
      <li class="lrow">
        <span class="lrow__lead">DB</span>
        <span class="lrow__body">
          <span class="lrow__title d-block">{t('accounts.sample_digital')}</span>
          <span class="lrow__meta d-block">{t('accounts.sample_digital_meta')}</span>
        </span>
        <span class="lrow__trail"><span class="chip chip--bad">{t('accounts.expired')}</span></span>
      </li>
    </ul>
  </div>
</section>

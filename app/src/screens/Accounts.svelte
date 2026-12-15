<!--
  Accounts before any bank. "Connect a bank" opens "Choose your bank"; the bank
  flow behind it (consent at the bank, the return) comes with spec 02, and
  adding an account by hand with its own issue.
-->
<script lang="ts">
  import { searchBanks, type Bank } from '../lib/banks';
  import { t } from '../lib/i18n/index.svelte';
  import EmptyFigure from '../lib/ui/EmptyFigure.svelte';
  import EmptyState from '../lib/ui/EmptyState.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import Sheet from '../lib/ui/Sheet.svelte';

  let choosing = $state(false);
  let query = $state('');
  let picked = $state<Bank | null>(null);

  const banks = $derived(searchBanks(query));

  function openSheet() {
    query = '';
    picked = null;
    choosing = true;
  }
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
        <button class="btn" type="button" aria-haspopup="dialog" onclick={openSheet}>
          <Icon name="plus" />{t('month.connect')}
        </button>
      {/snippet}
    </EmptyState>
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

<Sheet bind:open={choosing} id="connect" title={t('accounts.choose_bank')}>
  <div class="field__control">
    <input
      class="input"
      style="padding-left: 48px"
      type="search"
      placeholder={t('accounts.search_banks')}
      aria-label={t('accounts.search_banks_label')}
      bind:value={query}
      oninput={() => (picked = null)}
    />
    <span class="icon-btn" style="left: 0; right: auto; pointer-events: none">
      <Icon name="search" />
    </span>
  </div>
  {#if banks.length}
    <div class="card card--flush">
      <ul class="list">
        {#each banks as bank (bank.name)}
          <li>
            <button
              class="lrow"
              type="button"
              aria-pressed={picked === bank}
              onclick={() => (picked = bank)}
            >
              <span class="lrow__lead">{bank.initials}</span>
              <span class="lrow__body"><span class="lrow__title d-block">{bank.name}</span></span>
              <Icon name="chevron" class="lrow__chev" />
            </button>
          </li>
        {/each}
      </ul>
    </div>
  {:else}
    <p class="muted">{t('accounts.no_bank', { query: query.trim() })}</p>
  {/if}
  {#if picked}
    <div class="banner" role="status">
      <Icon name="info" />
      <div>{t('accounts.bank_later', { bank: picked.name })}</div>
    </div>
  {/if}
  <p class="small muted">{t('accounts.bank_site')}</p>
</Sheet>

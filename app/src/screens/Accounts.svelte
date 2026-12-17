<!--
  Where the money is: the accounts a bank fills in and the ones kept by hand.
  Connecting a bank comes with its own issue: its button shows the way but does
  nothing yet. On a server without open banking credentials, it says that this
  is why.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { Account, Api, Me } from '../lib/api/client';
  import { shortDay } from '../lib/dates';
  import { TINT } from '../lib/dm';
  import type { Desk, Mode } from '../lib/entry/desk.svelte';
  import { locale, t, tn } from '../lib/i18n/index.svelte';
  import { money } from '../lib/money';
  import { mark } from '../lib/month/cascade';
  import Amount from '../lib/ui/Amount.svelte';
  import EmptyFigure from '../lib/ui/EmptyFigure.svelte';
  import EmptyState from '../lib/ui/EmptyState.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import Svg from '../lib/ui/Svg.svelte';
  import Failed from './entry/Failed.svelte';
  import Panel from './entry/Panel.svelte';

  let {
    api,
    me,
    desk,
    onRetry,
    onWrite,
  }: {
    api: Api;
    me: Me;
    desk: Desk;
    onRetry: () => void;
    /** Writes a transaction in an account. */
    onWrite: (account: string) => void;
  } = $props();

  const MODES: Mode[] = ['new-account'];

  const synced = $derived(desk.accounts.filter((account) => !account.by_hand));

  const about = ({ transactions, last_booked_on }: Account) =>
    last_booked_on
      ? tn('accounts.transactions', transactions, { day: shortDay(last_booked_on) })
      : t('accounts.no_transactions');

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

{#snippet row(account: Account)}
  <li class="lrow">
    <span class="lrow__lead"><Svg svg={mark('square', TINT.square)} /></span>
    <span class="lrow__body">
      <span class="lrow__title d-block">{account.name}</span>
      <span class="lrow__meta d-block">{about(account)}</span>
    </span>
    <span class="lrow__trail">
      {#if account.balance_minor !== null}
        <span class="num d-block">
          <Amount value={money(account.balance_minor, account.currency)} />
        </span>
      {/if}
      {#if account.by_hand && account.transactions === 0}
        <button class="mo-act" type="button" onclick={() => onWrite(account.id)}>
          {t('accounts.write')}
        </button>
      {/if}
    </span>
  </li>
{/snippet}

{#if desk.error}<Failed error={desk.error} {onRetry} />{/if}

{#if desk.loaded}
  <div class="mo en-one stack-lg en-screen">
    <p class="topbar__sub mo-sub">{t('accounts.subtitle').toLocaleUpperCase(locale())}</p>
    <div class="stack-lg">
      {#if desk.accounts.length === 0}
        <section>
          <div class="section-title">
            <h2>{t('accounts.total')}</h2>
            <span class="caption">{t('accounts.count', { count: 0 })}</span>
          </div>
          <div class="card"><EmptyFigure size="md" /></div>
        </section>
      {/if}

      <section>
        <div class="section-title"><h2>{t('accounts.connections')}</h2></div>
        {#if synced.length > 0}
          <div class="card card--flush">
            <ul class="list">
              {#each synced as account (account.id)}{@render row(account)}{/each}
            </ul>
          </div>
        {:else}
          <div class="card lattice">
            <EmptyState
              art="bank"
              title={t('accounts.empty_title')}
              text={t('accounts.empty_text')}
            >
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
        {/if}
      </section>

      <section>
        <div class="section-title"><h2>{t('accounts.by_hand_section')}</h2></div>
        <div class="card card--flush">
          <ul class="list">
            {#each desk.handAccounts as account (account.id)}
              {@render row(account)}
            {:else}
              <li class="lrow">
                <span class="lrow__body en-foot">{t('accounts.none_by_hand')}</span>
              </li>
            {/each}
          </ul>
        </div>
      </section>

      {#if desk.accounts.length === 0}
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
                <span class="lrow__trail">
                  <span class="chip chip--ok">{t('accounts.active')}</span>
                </span>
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
                <span class="lrow__trail">
                  <span class="chip chip--bad">{t('accounts.expired')}</span>
                </span>
              </li>
            </ul>
          </div>
        </section>
      {/if}
    </div>
  </div>
  <Panel {api} {desk} modes={MODES} modal />
{:else if !desk.error}
  <p class="sr-only" role="status">{t('app.loading')}</p>
{/if}

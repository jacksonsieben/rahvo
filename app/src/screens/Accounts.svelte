<!--
  Where the money is: the banks connected, with their accounts, and the
  accounts kept by hand. Connecting a bank starts here and comes back here: the
  bank's return opens the new connection's accounts, or says why it failed. On
  a server without open banking credentials, the button says that this is why
  it does nothing.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { Account, Api, Connection, Me, OpenBankingStatus } from '../lib/api/client';
  import { bankReturn, chip, endsOn, initials, openBank, stoppedOn, syncState } from '../lib/banks';
  import type { Connections } from '../lib/connections.svelte';
  import { dayRange, shortDay } from '../lib/dates';
  import { TINT } from '../lib/dm';
  import type { Desk, Mode } from '../lib/entry/desk.svelte';
  import { errorText } from '../lib/errors';
  import { locale, t, tn, type MessageKey } from '../lib/i18n/index.svelte';
  import { money } from '../lib/money';
  import { mark } from '../lib/month/cascade';
  import Amount from '../lib/ui/Amount.svelte';
  import EmptyFigure from '../lib/ui/EmptyFigure.svelte';
  import EmptyState from '../lib/ui/EmptyState.svelte';
  import ErrorBanner from '../lib/ui/ErrorBanner.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import Svg from '../lib/ui/Svg.svelte';
  import ChooseBank from './accounts/ChooseBank.svelte';
  import ConnectionSheet from './accounts/ConnectionSheet.svelte';
  import Warnings from './accounts/Warnings.svelte';
  import Failed from './entry/Failed.svelte';
  import Panel from './entry/Panel.svelte';

  let {
    api,
    me,
    desk,
    banks,
    onRetry,
    onWrite,
  }: {
    api: Api;
    me: Me;
    desk: Desk;
    banks: Connections;
    onRetry: () => void;
    /** Writes a transaction in an account. */
    onWrite: (account: string) => void;
  } = $props();

  const MODES: Mode[] = ['new-account'];

  const synced = $derived(desk.accounts.filter((account) => !account.by_hand));

  const about = ({ transactions, last_booked_on, pending }: Account) =>
    [
      last_booked_on
        ? tn('accounts.transactions', transactions, { day: shortDay(last_booked_on) })
        : t('accounts.no_transactions'),
      pending > 0 && tn('sync.pending', pending),
    ]
      .filter(Boolean)
      .join(' · ');

  /** Whether the server can connect banks, and where; unknown until it answers. */
  let status = $state<OpenBankingStatus>();
  const configured = $derived(status?.configured);

  const connections = $derived(banks.list);
  let choosing = $state(false);
  let shownId = $state<string | null>(null);
  const shown = $derived(connections.find((c) => c.id === shownId) ?? null);
  let showing = $state(false);
  let fresh = $state<'connected' | 'renewed' | null>(null);
  let added = $state.raw<string[]>([]);
  /** Why the last try at a bank failed, from the bank's return. */
  let failure = $state<{ failed: string; reason: string | null; renewing: string | null } | null>(
    null,
  );
  /** The connection whose renewal failed: it stays as it was. */
  const renewing = $derived(connections.find((c) => c.id === failure?.renewing) ?? null);
  let retryError = $state('');

  const STATUS = {
    active: 'accounts.active',
    expiring: 'accounts.expiring',
    expired: 'accounts.expired',
    revoked: 'accounts.revoked',
    error: 'accounts.error',
  } as const;

  const accountsOf = (connection: Connection) =>
    synced.filter((account) => account.connection_id === connection.id);
  /** Synced accounts whose connection isn't listed. */
  const loose = $derived(
    synced.filter((account) => !connections.some((c) => c.id === account.connection_id)),
  );

  /** Why an account doesn't sync: its access ended, or left it out. */
  function stopped(account: Account): string {
    if (!account.shared) return t('consent.not_shared');
    const connection = connections.find((c) => c.id === account.connection_id);
    const day = connection && stoppedOn(connection);
    return day ? t('consent.not_syncing', { day: shortDay(day) }) : '';
  }

  function aboutConnection(connection: Connection): string {
    const count = tn('banks.accounts', accountsOf(connection).length);
    const stopped = stoppedOn(connection);
    if (stopped) return `${count} · ${t('banks.stopped', { day: shortDay(stopped) })}`;
    const day = shortDay(endsOn(connection));
    return `${count} · ${syncState(connection, new Date())} · ${t('banks.until', { day })}`;
  }

  const loadConnections = () => banks.load(api);

  function open(id: string, from: typeof fresh = null, accounts: string[] = []) {
    if (!connections.some((connection) => connection.id === id)) return;
    shownId = id;
    fresh = from;
    added = accounts;
    showing = true;
  }

  async function renewAgain(connection: Connection) {
    retryError = '';
    try {
      await openBank(() => api.renewConnection(connection.id));
      failure = null;
    } catch (e) {
      retryError = errorText(e);
    }
  }

  function choose() {
    failure = null;
    choosing = true;
  }

  onMount(async () => {
    const back = bankReturn(location.search);
    if (back) history.replaceState(history.state, '', location.pathname);
    if (back && 'failed' in back) failure = back;
    const [answer] = await Promise.allSettled([api.openBanking(), loadConnections()]);
    if (answer.status === 'fulfilled') status = answer.value;
    if (back && 'connected' in back) open(back.connected, 'connected');
    if (back && 'renewed' in back) open(back.renewed, 'renewed', back.added);
  });

  /** Back from the bank's tab: another connection may be there. */
  function visible() {
    if (document.hidden) return;
    void loadConnections();
    void desk.load();
  }
</script>

{#snippet row(account: Account)}
  <li class="lrow">
    <span class="lrow__lead"><Svg svg={mark('square', TINT.square)} /></span>
    <span class="lrow__body">
      <span class="lrow__title d-block">{account.name}</span>
      <span class="lrow__meta d-block">{about(account)}</span>
      {#if stopped(account)}<span class="lrow__meta d-block">{stopped(account)}</span>{/if}
      {#each account.gaps as gap (gap.from + gap.to)}
        <span class="lrow__meta d-block">
          {t('consent.gap', { days: dayRange(gap.from, gap.to) })}
        </span>
      {/each}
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

<svelte:document onvisibilitychange={visible} />

{#if desk.error}<Failed error={desk.error} {onRetry} />{/if}

{#if desk.loaded}
  <div class="mo en-one stack-lg en-screen">
    <p class="topbar__sub mo-sub">{t('accounts.subtitle').toLocaleUpperCase(locale())}</p>
    <div class="stack-lg">
      <Warnings {api} connections={banks} />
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
        {#if failure}
          <div class="banner banner--bad" role="alert">
            <Icon name="info" />
            <div class="stack-sm">
              <div>{t(`banks.failed_${failure.failed}` as MessageKey)}</div>
              {#if failure.reason}
                <div class="small">{t('banks.reason', { reason: failure.reason })}</div>
              {/if}
              {#if renewing}
                {@const connection = renewing}
                <div class="small">
                  {t('consent.renew_failed', { bank: connection.institution })}
                </div>
                <button class="mo-act" type="button" onclick={() => renewAgain(connection)}>
                  {t('banks.try_again')}
                </button>
                {#if retryError}<ErrorBanner message={retryError} />{/if}
              {:else if configured}
                <button class="mo-act" type="button" onclick={choose}>
                  {t('banks.try_again')}
                </button>
              {/if}
            </div>
          </div>
        {/if}
        {#if connections.length > 0 || synced.length > 0}
          <div class="card card--flush">
            <ul class="list">
              {#each connections as connection (connection.id)}
                <li>
                  <button class="lrow" type="button" onclick={() => open(connection.id)}>
                    <span class="lrow__lead" aria-hidden="true">
                      {initials(connection.institution)}
                    </span>
                    <span class="lrow__body">
                      <span class="lrow__title d-block">{connection.institution}</span>
                      <span class="lrow__meta d-block">{aboutConnection(connection)}</span>
                    </span>
                    <span class="lrow__trail">
                      <span class="chip chip--{chip(connection.status)}">
                        {t(connection.removed ? 'consent.removed' : STATUS[connection.status])}
                      </span>
                    </span>
                  </button>
                </li>
                {#each accountsOf(connection) as account (account.id)}{@render row(account)}{/each}
              {/each}
              {#each loose as account (account.id)}{@render row(account)}{/each}
              {#if configured}
                <li>
                  <button class="lrow" type="button" onclick={choose}>
                    <span class="lrow__lead"><Icon name="plus" /></span>
                    <span class="lrow__body">
                      <span class="lrow__title d-block">{t('banks.connect_another')}</span>
                    </span>
                    <Icon name="chevron" class="lrow__chev" />
                  </button>
                </li>
              {/if}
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
                  aria-disabled={configured ? undefined : 'true'}
                  aria-describedby={configured === false ? 'no-credentials' : undefined}
                  onclick={() => configured && choose()}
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
  {#if status?.configured}
    <ChooseBank bind:open={choosing} {api} country={status.country} />
  {/if}
  <ConnectionSheet
    bind:open={showing}
    {api}
    {desk}
    connection={shown}
    {fresh}
    {added}
    onChanged={loadConnections}
  />
{:else if !desk.error}
  <p class="sr-only" role="status">{t('app.loading')}</p>
{/if}

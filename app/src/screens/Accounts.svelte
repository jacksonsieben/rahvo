<!--
  Where the money is: the banks connected, with their accounts, and the
  accounts kept by hand. Connecting a bank starts here and comes back here: the
  bank's return opens the new connection's accounts, or says why it failed.
  Trading 212 accounts have a group of their own, with what they are worth, and
  credit cards another, with what is owed. Edenred meal cards have theirs too, with
  how they sync. On a server without open banking
  credentials, the button says that this is why it does nothing. An account
  kept by hand is given its type here, as a connected one is in its sheet.
-->
<script lang="ts">
  import { cardQuery, mealCardQuery } from '../lib/address';
  import { onMount } from 'svelte';
  import type {
    Account,
    AccountKind,
    Api,
    CardSummary,
    Connection,
    Me,
    OpenBankingStatus,
  } from '../lib/api/client';
  import {
    bankReturn,
    chip,
    endsOn,
    initials,
    openBank,
    stoppedOn,
    stoppedText,
    syncState,
  } from '../lib/banks';
  import { cardMeta, limitCells, limitOf, owedOn } from '../lib/cards';
  import type { Connections } from '../lib/connections.svelte';
  import { dayRange, isoDay, shortDay } from '../lib/dates';
  import { TINT } from '../lib/dm';
  import {
    catchingUp,
    chipOf,
    isMealCard,
    isReading,
    rowText,
    stateOf,
    type CatchingUp,
  } from '../lib/edenred';
  import type { Desk, Mode } from '../lib/entry/desk.svelte';
  import { errorText } from '../lib/errors';
  import { locale, t, tn, type MessageKey } from '../lib/i18n/index.svelte';
  import { KINDS } from '../lib/kinds';
  import { money } from '../lib/money';
  import { mark } from '../lib/month/cascade';
  import { amount } from '../lib/month/text';
  import { navigate } from '../lib/router.svelte';
  import { moment, warning } from '../lib/trading212';
  import Amount from '../lib/ui/Amount.svelte';
  import EmptyFigure from '../lib/ui/EmptyFigure.svelte';
  import EmptyState from '../lib/ui/EmptyState.svelte';
  import ErrorBanner from '../lib/ui/ErrorBanner.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import Svg from '../lib/ui/Svg.svelte';
  import AddAccount from './accounts/AddAccount.svelte';
  import ChooseBank from './accounts/ChooseBank.svelte';
  import ConnectionSheet from './accounts/ConnectionSheet.svelte';
  import EdenredForm from './accounts/EdenredForm.svelte';
  import Trading212Form from './accounts/Trading212Form.svelte';
  import Trading212Sheet from './accounts/Trading212Sheet.svelte';
  import Warnings from './accounts/Warnings.svelte';
  import Failed from './entry/Failed.svelte';
  import Panel from './entry/Panel.svelte';

  let {
    api,
    me,
    desk,
    banks,
    adding = $bindable(false),
    onRetry,
    onWrite,
  }: {
    api: Api;
    me: Me;
    desk: Desk;
    banks: Connections;
    /** Asks what kind of account to add. */
    adding?: boolean;
    onRetry: () => void;
    /** Writes a transaction in an account. */
    onWrite: (account: string) => void;
  } = $props();

  const MODES: Mode[] = ['new-account', 'new-card'];

  const about = ({ transactions, last_booked_on, pending }: Account) =>
    [
      last_booked_on
        ? tn('accounts.transactions', transactions, { day: shortDay(last_booked_on) })
        : t('accounts.no_transactions'),
      pending > 0 && tn('sync.pending', pending),
    ]
      .filter(Boolean)
      .join(' · ');

  /** The account kept by hand whose type is being changed, and why that failed. */
  let retyping = $state<string | null>(null);
  let retypeError = $state('');

  async function retype(account: Account, select: HTMLSelectElement) {
    retyping = account.id;
    retypeError = '';
    try {
      await api.updateAccount(account.id, { kind: select.value as AccountKind });
      await desk.load();
    } catch (e) {
      select.value = account.kind;
      retypeError = errorText(e);
    } finally {
      retyping = null;
    }
  }

  /** Whether the server can connect banks, and where; unknown until it answers. */
  let status = $state<OpenBankingStatus>();
  const configured = $derived(status?.configured);

  const connections = $derived(banks.list);
  const ofBanks = $derived(connections.filter(({ provider }) => provider === 'bank'));
  const investments = $derived(connections.filter(({ provider }) => provider === 'trading212'));
  const isInvestment = (account: Account) =>
    account.investment !== null || investments.some(({ id }) => id === account.connection_id);
  /** Meal cards, connected or not any more. */
  const meals = $derived(desk.accounts.filter(isMealCard));
  /** Synced from a bank. */
  const synced = $derived(
    desk.accounts.filter(
      (account) => !account.by_hand && !isInvestment(account) && !isMealCard(account),
    ),
  );
  /** Trading 212 accounts whose key was erased: what they held stays. */
  const disconnected = $derived(
    desk.accounts.filter(
      (account) =>
        isInvestment(account) && !investments.some((c) => c.id === account.connection_id),
    ),
  );

  const isCard = (account: Account) => account.kind === 'credit_card';
  const cards = $derived(desk.accounts.filter(isCard));
  /** Kept by hand, cards aside. */
  const kept = $derived(desk.handAccounts.filter((one) => !isCard(one)));
  /** Each card's statement to look at and what is owed, by its account. */
  let summaries = $state.raw<Record<string, CardSummary>>({});
  // Asked again after anything is written: the desk loads its accounts anew.
  $effect(() => {
    if (cards.length === 0) return;
    let current = true;
    api.cards(desk.today()).then(
      (found) => {
        if (current) summaries = Object.fromEntries(found.map((one) => [one.account_id, one]));
      },
      () => {
        // The cards still show, without where their statements stand.
      },
    );
    return () => (current = false);
  });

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
    reauth_required: 'accounts.reauth_required',
  } as const;

  const accountsOf = (connection: Connection) =>
    synced.filter((account) => account.connection_id === connection.id);
  /** Synced accounts whose connection isn't listed. */
  const loose = $derived(
    synced.filter((account) => !ofBanks.some((c) => c.id === account.connection_id)),
  );

  function aboutConnection(connection: Connection): string {
    const count = tn('banks.accounts', accountsOf(connection).length);
    const stopped = stoppedOn(connection);
    if (stopped) return `${count} · ${t('banks.stopped', { day: shortDay(stopped) })}`;
    const day = shortDay(endsOn(connection));
    return `${count} · ${syncState(connection, new Date())} · ${t('banks.until', { day })}`;
  }

  /* Trading 212: the form, for a new account or another key, and one connection. */
  let keying = $state(false);
  let replacing = $state<Connection | null>(null);
  let investing = $state(false);
  let investment = $state<Connection | null>(null);
  let connected = $state(false);
  let now = $state(new Date());

  const worthOf = (accounts: Account[]) => {
    const [first] = accounts;
    // Rahvo adds no currencies together.
    if (!first || accounts.some(({ currency }) => currency !== first.currency)) return null;
    const total = accounts.reduce((sum, { balance_minor }) => sum + (balance_minor ?? 0), 0);
    return money(total, first.currency);
  };
  /** What the investments are worth together. */
  const invested = $derived(worthOf(desk.accounts.filter(({ investment }) => investment !== null)));

  /* Edenred: the form for a new login, and what it is in the middle of. */
  let connectingMeal = $state(false);
  let after = $state.raw<CatchingUp | null>(null);

  function signedIn(connection: Connection) {
    after = catchingUp(connection, new Date());
    desk.toast = { text: t('ed.signed_in'), undo: null };
    void reload();
  }

  // The first sync of a meal card, and the one after signing in again, run at the server.
  const readingMeals = $derived(isReading(connections, after, now));
  $effect(() => {
    if (!readingMeals) return;
    const tick = setInterval(() => {
      now = new Date();
      void reload();
    }, 2000);
    return () => clearInterval(tick);
  });

  function giveKey(connection: Connection | null) {
    investing = false;
    replacing = connection;
    keying = true;
  }

  function openInvestment(connection: Connection, isNew = false) {
    investment = connection;
    connected = isNew;
    investing = true;
  }

  async function keyGiven(connection: Connection) {
    openInvestment(connection, replacing === null);
    await reload();
  }

  const investmentOf = (connection: Connection) =>
    desk.accounts.find((account) => account.connection_id === connection.id);

  function aboutInvestment(connection: Connection): string {
    if (connection.trading212?.first_sync) return t('t212.first_reading');
    const value = investmentOf(connection)?.investment;
    if (!value) return t('t212.not_read');
    return t('t212.about', {
      holdings: tn('t212.holdings', value.holdings),
      time: moment(value.read_at, now),
    });
  }

  const warnings = $derived(
    investments.flatMap((connection) => {
      const says = warning(connection, isoDay(now));
      return says ? [{ connection, says }] : [];
    }),
  );

  async function reload() {
    await Promise.all([desk.load(), loadConnections()]);
    now = new Date();
  }

  // A first sync takes minutes: how far it is, until it ends.
  const reading = $derived(investments.some((c) => c.trading212?.first_sync));
  $effect(() => {
    if (!reading) return;
    const tick = setInterval(() => void reload(), 2000);
    return () => clearInterval(tick);
  });

  /** What the investments are worth now, if they were read again. */
  async function refresh() {
    try {
      const { refreshed } = await api.refreshValues();
      if (refreshed > 0) await reload();
    } catch {
      // What they were worth before is still there.
    }
    now = new Date();
  }

  async function loadConnections() {
    await banks.load(api);
    if (investment) investment = connections.find((c) => c.id === investment?.id) ?? investment;
  }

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
    adding = false;
    void refresh();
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
    void refresh();
  }
</script>

{#snippet missing(account: Account)}
  {@const stopped = stoppedText(account, connections)}
  {#if stopped}<span class="lrow__meta d-block">{stopped}</span>{/if}
  {#each account.gaps as gap (gap.from + gap.to)}
    <span class="lrow__meta d-block">
      {t('consent.gap', { days: dayRange(gap.from, gap.to) })}
    </span>
  {/each}
{/snippet}

{#snippet row(account: Account)}
  <li class="lrow">
    <span class="lrow__lead"><Svg svg={mark('square', TINT.square)} /></span>
    <span class="lrow__body">
      <span class="lrow__title d-block">{account.name}</span>
      <span class="lrow__meta d-block">{about(account)}</span>
      {@render missing(account)}
      {#if account.by_hand}
        <label class="en-kind">
          <span aria-hidden="true">{t('accounts.type')}</span>
          <select
            class="input"
            value={account.kind}
            aria-label={t('accounts.type_of', { name: account.name })}
            aria-describedby="kind-hint"
            disabled={retyping !== null}
            onchange={(e) => retype(account, e.currentTarget)}
          >
            {#each KINDS as kind (kind.value)}
              <option value={kind.value}>{t(kind.label)}</option>
            {/each}
          </select>
        </label>
      {/if}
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

{#snippet cardRow(account: Account)}
  {@const summary = summaries[account.id]}
  {@const owed = summary?.owed?.total_minor ?? owedOn(account)}
  {@const limit = limitOf(account)}
  {@const query = cardQuery(account.id)}
  <li>
    <a class="lrow" href="/card{query}" onclick={(e) => navigate(e, '/card', query)}>
      <span class="lrow__lead"><Svg svg={mark('square', 'var(--ink)')} /></span>
      <span class="lrow__body">
        <span class="lrow__title d-block">
          {#if account.by_hand}
            <span class="en-hand" role="img" aria-label={t('cards.by_hand')}>
              <Icon name="pen" />
            </span>
          {/if}
          {account.name}
          {#if account.card?.number_end}
            <span class="cd-sub">•••• {account.card.number_end}</span>
          {/if}
        </span>
        <span class="lrow__meta d-block">{cardMeta(account, summary?.statement)}</span>
        {@render missing(account)}
        {#if limit && owed !== null}<Svg svg={limitCells(owed, limit)} />{/if}
      </span>
      {#if owed !== null}
        <span class="lrow__trail">
          <span class="amount d-block">{amount(0 - owed, account.currency)}</span>
          {#if owed > 0}<span class="d-block small muted">{t('cards.owed')}</span>{/if}
        </span>
      {/if}
      <Icon name="chevron" class="lrow__chev" />
    </a>
  </li>
{/snippet}

{#snippet mealRow(account: Account)}
  {@const connection = connections.find((c) => c.id === account.connection_id)}
  {@const at = connection && stateOf(connection, now)}
  {@const query = mealCardQuery(account.id)}
  <span class="lrow__lead iv-tk" aria-hidden="true">ER</span>
  <span class="lrow__body">
    <a
      class="lrow__title d-block"
      href="/meal-card{query}"
      onclick={(e) => navigate(e, '/meal-card', query)}
    >
      {account.name}
    </a>
    <span class="lrow__meta d-block">{rowText(account, connection, now)}</span>
    {#each account.gaps as gap (gap.from + gap.to + gap.reason)}
      <span class="lrow__meta d-block">
        {t('ed.gap', { days: dayRange(gap.from, gap.to) })}
      </span>
    {/each}
  </span>
  <span class="lrow__trail">
    {#if account.balance_minor !== null}
      <span class="num d-block">
        <Amount value={money(account.balance_minor, account.currency)} />
      </span>
    {/if}
    {#if connection && (at === 'first' || at === 'reauth' || at === 'failing')}
      <span class="chip chip--{chipOf(connection, now).tone}">
        {at === 'failing' ? t('ed.failing') : chipOf(connection, now).text}
      </span>
    {:else if !connection && status?.edenred}
      <button class="mo-act" type="button" onclick={() => (connectingMeal = true)}>
        {t('ed.connect_again')}
      </button>
    {/if}
  </span>
{/snippet}

{#snippet investmentRow(connection: Connection, account: Account | undefined)}
  <span class="lrow__lead" aria-hidden="true">T2</span>
  <span class="lrow__body">
    <span class="lrow__title d-block">{account?.name ?? connection.institution}</span>
    <span class="lrow__meta d-block">{aboutInvestment(connection)}</span>
  </span>
  <span class="lrow__trail">
    {#if account?.investment}
      <span class="num d-block">{amount(account.balance_minor ?? 0, account.currency)}</span>
    {/if}
    {#if connection.trading212?.first_sync}
      <span class="chip chip--warn">{t('t212.syncing')}</span>
    {:else if connection.status !== 'active'}
      <span class="chip chip--{chip(connection.status)}">
        {t(connection.status === 'revoked' ? 't212.key_refused' : STATUS[connection.status])}
      </span>
    {/if}
  </span>
{/snippet}

<svelte:document onvisibilitychange={visible} />

{#if desk.error}<Failed error={desk.error} {onRetry} />{/if}

{#if desk.loaded}
  <div class="mo en-one stack-lg en-screen">
    <p class="topbar__sub mo-sub">{t('accounts.subtitle').toLocaleUpperCase(locale())}</p>
    <div class="stack-lg">
      <Warnings {api} connections={banks} onSignedIn={signedIn} />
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
        {#if ofBanks.length > 0 || synced.length > 0}
          <div class="card card--flush">
            <ul class="list">
              {#each ofBanks as connection (connection.id)}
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
                {#each accountsOf(connection) as account (account.id)}
                  {#if !isCard(account)}{@render row(account)}{/if}
                {/each}
              {/each}
              {#each loose as account (account.id)}
                {#if !isCard(account)}{@render row(account)}{/if}
              {/each}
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

      {#if meals.length > 0}
        {@const held = worthOf(meals)}
        <section>
          <div class="section-title">
            <h2>{t('ed.meal_card')}</h2>
            {#if held}<span class="amount"><Amount value={held} /></span>{/if}
          </div>
          <div class="card card--flush">
            <ul class="list">
              {#each meals as account (account.id)}
                <li class="lrow ed-row">{@render mealRow(account)}</li>
              {/each}
            </ul>
          </div>
        </section>
      {/if}

      {#if investments.length > 0 || disconnected.length > 0 || status?.trading212}
        {@const more = investments.length > 0 || disconnected.length > 0}
        <section>
          <div class="section-title">
            <h2>{t('t212.investments')}</h2>
            {#if invested}<span class="amount"><Amount value={invested} /></span>{/if}
          </div>
          {#each warnings as { connection, says } (connection.id)}
            <div class="banner banner--{says.tone}" role="status">
              <Icon name="info" />
              <div class="stack-sm">
                {#if investments.length > 1}
                  <span class="overline">{investmentOf(connection)?.name}</span>
                {/if}
                <div><b>{says.title}</b> {says.text}</div>
                <button class="mo-act" type="button" onclick={() => giveKey(connection)}>
                  {t(says.action)}
                </button>
              </div>
            </div>
          {/each}
          <div class="card card--flush">
            <ul class="list">
              {#each investments as connection (connection.id)}
                {@const account = investmentOf(connection)}
                <li>
                  {#if account && !connection.trading212?.first_sync}
                    {@const to = `/accounts/${account.id}` as const}
                    <a class="lrow" href={to} onclick={(e) => navigate(e, to)}>
                      {@render investmentRow(connection, account)}
                    </a>
                  {:else}
                    <button class="lrow" type="button" onclick={() => openInvestment(connection)}>
                      {@render investmentRow(connection, account)}
                    </button>
                  {/if}
                </li>
              {/each}
              {#each disconnected as account (account.id)}
                {@const to = `/accounts/${account.id}` as const}
                <li class="lrow">
                  <span class="lrow__lead" aria-hidden="true">T2</span>
                  <span class="lrow__body">
                    <a class="lrow__title d-block" href={to} onclick={(e) => navigate(e, to)}>
                      {account.name}
                    </a>
                    <span class="lrow__meta d-block">
                      {account.investment
                        ? t('t212.disconnected', { time: moment(account.investment.read_at, now) })
                        : t('t212.not_read')}
                    </span>
                  </span>
                  <span class="lrow__trail">
                    <span class="num d-block">
                      <Amount value={money(account.balance_minor ?? 0, account.currency)} />
                    </span>
                    {#if status?.trading212}
                      <button class="mo-act" type="button" onclick={() => giveKey(null)}>
                        {t('t212.connect_again')}
                      </button>
                    {/if}
                  </span>
                </li>
              {/each}
              {#if status?.trading212}
                <li>
                  <button class="lrow iv-add" type="button" onclick={() => giveKey(null)}>
                    <span class="lrow__lead"><Icon name="plus" /></span>
                    <span class="lrow__body">
                      <span class="lrow__title d-block">
                        {t(more ? 't212.add_another' : 't212.connect')}
                      </span>
                      <span class="lrow__meta d-block">
                        {t(more ? 't212.add_another_text' : 'accounts.add_t212_text')}
                      </span>
                    </span>
                    <Icon name="chevron" class="lrow__chev" />
                  </button>
                </li>
              {/if}
            </ul>
          </div>
        </section>
      {/if}

      {#if desk.accounts.length > 0}
        <section>
          <div class="section-title">
            <h2>{t('cards.section')}</h2>
            <button class="mo-act" type="button" onclick={() => desk.show('new-card')}>
              {t('cards.add_card')}
            </button>
          </div>
          {#if cards.length > 0}
            <div class="card card--flush">
              <ul class="list">
                {#each cards as account (account.id)}{@render cardRow(account)}{/each}
              </ul>
            </div>
          {:else}
            <div class="banner mo-signal">
              <span class="mo-signal__mark" aria-hidden="true"><Svg svg={mark('circle')} /></span>
              <div class="grow">
                <b>{t('cards.not_shared')}</b>
                {t('cards.not_shared_text')}
              </div>
            </div>
          {/if}
        </section>
      {/if}

      <section>
        <div class="section-title"><h2>{t('accounts.by_hand_section')}</h2></div>
        {#if retypeError}<ErrorBanner message={retypeError} />{/if}
        <div class="card card--flush" aria-busy={retyping ? 'true' : undefined}>
          <ul class="list">
            {#each kept as account (account.id)}
              {@render row(account)}
            {:else}
              <li class="lrow">
                <span class="lrow__body en-foot">{t('accounts.none_by_hand')}</span>
              </li>
            {/each}
          </ul>
        </div>
        {#if kept.length > 0}
          <p class="field__hint" id="kind-hint">{t('accounts.type_hint')}</p>
        {/if}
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
  <AddAccount
    bind:open={adding}
    {status}
    onBank={choose}
    onTrading212={() => giveKey(null)}
    onEdenred={() => (connectingMeal = true)}
    onByHand={() => desk.show('new-account')}
    onCard={() => desk.show('new-card')}
  />
  <EdenredForm
    bind:open={connectingMeal}
    {api}
    {connections}
    accounts={desk.accounts}
    onDone={() => void reload()}
  />
  <Trading212Form bind:open={keying} {api} {replacing} onDone={keyGiven} />
  <Trading212Sheet
    bind:open={investing}
    {api}
    connection={investment}
    account={investment ? investmentOf(investment) : undefined}
    fresh={connected}
    onChanged={reload}
    onReplace={giveKey}
  />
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

<!--
  Boots the app: asks the API who is signed in; without a session, whether the
  server still needs its first account. Then shows the place the path names,
  or the screen that must come first (setup, sign in). The Android and desktop
  apps first ask which server to talk to.
-->
<script lang="ts">
  import { untrack } from 'svelte';
  import { AnalyticsData, type Opened } from './lib/analytics.svelte';
  import { Api, ApiError, apiBaseUrl, type Me, type SetupStatus } from './lib/api/client';
  import { Connections } from './lib/connections.svelte';
  import { capital, isoDay, monthName } from './lib/dates';
  import { Desk } from './lib/entry/desk.svelte';
  import { providerErrorText } from './lib/errors';
  import { t, type MessageKey } from './lib/i18n/index.svelte';
  import { MonthData } from './lib/month/data.svelte';
  import { notifyEnding } from './lib/notify';
  import {
    current,
    currentAccount,
    go,
    guard,
    pathOf,
    PRIVATE,
    PUBLIC,
    query,
    type Place,
  } from './lib/router.svelte';
  import { hostOf, isApp, savedServer, savedToken, saveServer } from './lib/server';
  import ErrorBanner from './lib/ui/ErrorBanner.svelte';
  import Icon from './lib/ui/Icon.svelte';
  import Logo from './lib/ui/Logo.svelte';
  import Shell from './lib/ui/Shell.svelte';
  import Account from './screens/Account.svelte';
  import Accounts from './screens/Accounts.svelte';
  import Card from './screens/Card.svelte';
  import Categories from './screens/Categories.svelte';
  import ConfirmEmail from './screens/ConfirmEmail.svelte';
  import CategoryRules from './screens/CategoryRules.svelte';
  import Analytics from './screens/Analytics.svelte';
  import AddButton from './screens/entry/AddButton.svelte';
  import Toast from './screens/entry/Toast.svelte';
  import Dividends from './screens/Dividends.svelte';
  import Legal from './screens/Legal.svelte';
  import Investment from './screens/Investment.svelte';
  import MealCard from './screens/MealCard.svelte';
  import Month from './screens/Month.svelte';
  import Plan from './screens/Plan.svelte';
  import Review from './screens/Review.svelte';
  import Server from './screens/Server.svelte';
  import Settings from './screens/Settings.svelte';
  import Setup from './screens/Setup.svelte';
  import SignIn from './screens/SignIn.svelte';
  import Transactions from './screens/Transactions.svelte';
  import Unplanned from './screens/Unplanned.svelte';

  let {
    api: given,
    native = isApp(),
    fetchFn = (...args) => fetch(...args),
    today,
  }: {
    /** The API to use; by default the page's own server, or in the apps the one chosen. */
    api?: Api;
    /** Runs as the Android or desktop app, which asks for its server. */
    native?: boolean;
    fetchFn?: typeof fetch;
    /** By default the day it is, as days go by. */
    today?: Date;
  } = $props();

  // svelte-ignore state_referenced_locally
  let server = $state(native ? savedServer() : null);

  const api = $derived(
    given ?? (native ? new Api(server ?? '', fetchFn, savedToken) : new Api(apiBaseUrl, fetchFn)),
  );

  let phase = $state<'server' | 'loading' | 'unreachable' | 'ready'>('loading');
  let me = $state<Me | null>(null);
  let status = $state<SetupStatus>({ needed: false, sign_up_open: false, providers: [] });
  /** Whether `status` came from the server: it isn't asked while someone is signed in. */
  let statusKnown = false;

  /** Why a provider led back to `/sign-in?error=…`. Taken out of the address: a reload forgets it. */
  let sentBack = $state(takeSentBack());

  function takeSentBack(): { code: string; provider: string | null } | null {
    const query = new URLSearchParams(location.search);
    const code = query.get('error');
    if (code === null) return null;
    history.replaceState(null, '', location.pathname);
    return { code, provider: query.get('provider') };
  }

  const notice = $derived(
    sentBack
      ? providerErrorText(
          sentBack.code,
          status.providers.find(({ id }) => id === sentBack?.provider),
        )
      : '',
  );

  async function boot() {
    if (native && !server) {
      phase = 'server';
      return;
    }
    phase = 'loading';
    statusKnown = false;
    try {
      me = await api.me();
      phase = 'ready';
      return;
    } catch (error) {
      if (!(error instanceof ApiError) || error.status !== 401) {
        phase = 'unreachable';
        return;
      }
    }
    me = null;
    try {
      status = await api.setupStatus();
      statusKnown = true;
      phase = 'ready';
    } catch {
      phase = 'unreachable';
    }
  }

  boot();

  /** Where someone in this state may be; any other path is sent here. */
  function allowed(place: Place): Place {
    if (place === 'server' && native) return 'server';
    if (PUBLIC.includes(place)) return place;
    if (me) return PRIVATE.includes(place) ? place : 'month';
    if (status.needed) return 'setup';
    if (place === 'sign-up' && status.sign_up_open) return 'sign-up';
    return 'sign-in';
  }

  const place = $derived(phase === 'ready' ? allowed(current()) : null);

  /** Signed in with the email confirmed, or nothing to confirm: the rest of Rahvo opens. */
  const inside = $derived(me !== null && me.email_confirmation === null);

  $effect(() => {
    if (place && place !== current()) {
      go(pathOf(place), { replace: true });
    }
  });

  function chosen(chosenServer: string) {
    if (chosenServer !== server) {
      me = null;
      forget();
    }
    saveServer(chosenServer);
    server = chosenServer;
    go('/', { replace: true });
    boot();
  }

  function signedIn(who: Me) {
    me = who;
    sentBack = null;
    status = { ...status, needed: false };
    go('/', { replace: true });
  }

  async function signOut() {
    try {
      await api.signOut();
    } catch (error) {
      // Already signed out (401) is fine; anything else keeps the session.
      if (!(error instanceof ApiError) || error.status !== 401) throw error;
    }
    sentBack = null;
    if (!statusKnown) {
      try {
        status = await api.setupStatus();
        statusKnown = true;
      } catch {
        // The email and password form needs nothing from it.
      }
    }
    me = null;
    forget();
    go('/sign-in', { replace: true });
  }

  const month = new MonthData();
  const analytics = new AnalyticsData();
  const banks = new Connections();

  /** What belongs to the person signed in: someone else may be next. */
  function forget() {
    month.clear();
    analytics.clear();
    desk.clear();
    banks.clear();
  }

  const dayItIs = () => isoDay(today ?? new Date());
  let day = $state(dayItIs());

  /** Shows the period holding a day, or the open one. */
  function openMonth(period: string | null): Promise<void> {
    day = dayItIs();
    return month.load(api, day, period);
  }

  /** The accounts screen asks what kind of account to add. */
  let adding = $state(false);

  const desk = new Desk(
    () => api,
    month,
    () => day,
  );
  guard(() => desk.mayLeave());

  /** The places that show or change what is written by hand. */
  const BY_HAND: readonly (Place | null)[] = [
    'analytics',
    'transactions',
    'plan',
    'review',
    'accounts',
    'card',
    'meal-card',
    'investment',
    'dividends',
    'categories',
    'category-rules',
    'unplanned',
  ];

  /** Loads what the place on screen shows, in the open month. */
  function load(): Promise<unknown> {
    const byHand = BY_HAND.includes(place);
    const opened = place === 'month' || byHand ? openMonth(null) : null;
    // The accounts screen loads them itself: it waits for them.
    if (place === 'month' || place === 'card' || place === 'meal-card') void banks.load(api);
    const filled = byHand ? desk.load() : null;
    if (place === 'analytics') void analytics.load(api, day);
    // Its count is in the navigation, wherever one is.
    void desk.loadReview();
    return Promise.all([opened, filled]);
  }

  /** The account to write a transaction in once the transactions are on screen. */
  let writeIn: string | null = null;

  function write(account: string) {
    writeIn = account;
    go('/transactions');
  }

  /** The plan item to open once the plan is on screen. */
  let editFirst: string | null = null;

  function editItem(id: string) {
    editFirst = id;
    go('/plan');
  }

  /** The category whose transactions to show once they are on screen. */
  let seeOnly: string | null = null;

  function see(category: string) {
    seeOnly = category;
    go('/transactions');
    // It didn't go: a form still has something typed.
    if (current() !== 'transactions') seeOnly = null;
  }

  /** What the analytics open with, once they are on screen. */
  let openFirst = $state.raw<Opened | null>(null);

  /** The analytics of the month on screen. */
  function analyse(opened: Opened | null) {
    const now = month.view?.month;
    analytics.clear();
    analytics.from = now?.next ? now.period.start : null;
    openFirst = opened;
    go('/analytics');
  }

  // Coming to a place shows it as it is now, without what was open in the last one.
  $effect(() => {
    if (!inside || !place) return;
    untrack(() => {
      desk.close();
      // The analytics give a category to what has none.
      desk.filter = seeOnly ?? (place === 'analytics' ? 'none' : 'all');
      if (place !== 'analytics') openFirst = null;
      seeOnly = null;
      const edit = place === 'plan' ? editFirst : null;
      editFirst = null;
      const loaded = load();
      if (edit) {
        void loaded.then(() => {
          // Unless something else was opened meanwhile.
          if (current() === 'plan' && !desk.mode) desk.show('edit-item', edit);
        });
      }
      if (writeIn) {
        desk.show('new-tx');
        desk.startIn(writeIn);
      }
      writeIn = null;
    });
  });

  // The session ended: ask again who is signed in, which leads to the sign-in.
  $effect(() => {
    if (!(month.error instanceof ApiError) || month.error.status !== 401) return;
    untrack(() => {
      forget();
      void boot();
    });
  });

  const HOUR = 3_600_000;

  // The apps notify an access about to end, also while left open.
  $effect(() => {
    if (!native || !inside) return;
    const from = api;
    const check = async () => {
      await banks.load(from);
      await notifyEnding(banks.list, new Date());
    };
    untrack(() => void check());
    const timer = setInterval(() => void check(), HOUR);
    return () => clearInterval(timer);
  });

  /** Rahvo was opened: the investments are read again, at most once a minute. */
  function refreshValues() {
    // The screens that show what they are worth ask by themselves.
    if (place === 'accounts' || place === 'investment') return;
    api.refreshValues().catch(() => {
      // What they were worth before is still there.
    });
  }

  $effect(() => {
    if (inside) untrack(refreshValues);
  });

  /** An app left open overnight comes back to a new day. */
  function visible() {
    if (document.hidden || !inside) return;
    refreshValues();
    if (day !== dayItIs()) load();
    // Maybe back from the bank's tab, where an access was renewed.
    else if (place === 'month' || place === 'card') void banks.load(api);
  }

  const shown = $derived(month.view?.month ?? null);
  const monthTitle = $derived(capital(monthName(shown?.period.month ?? day)));

  /** The investment account on screen. */
  const account = $derived(currentAccount());
  const title = $derived.by(() => {
    if (place === 'month') return monthTitle;
    // A card and an investment account are called by their name.
    const named = place === 'card' || place === 'meal-card';
    const shown = named ? query('id') : place === 'investment' ? account : null;
    const name = shown ? desk.accountOf(shown)?.name : null;
    return name || (place ? t(TITLES[place]) : '');
  });

  const TITLES: Record<Place, MessageKey> = {
    month: 'nav.month',
    analytics: 'nav.analytics',
    transactions: 'nav.transactions',
    plan: 'nav.plan',
    review: 'nav.review',
    accounts: 'nav.accounts',
    card: 'cards.card',
    'meal-card': 'ed.meal_card',
    investment: 't212.investments',
    dividends: 'invest.dividends',
    settings: 'nav.settings',
    categories: 'categories.title',
    'category-rules': 'crules.title',
    unplanned: 'unplanned.title',
    account: 'account.yours',
    'sign-in': 'sign_in.title',
    setup: 'setup.title',
    'sign-up': 'sign_up.title',
    server: 'server.title_short',
    privacy: 'legal.privacy',
    terms: 'legal.terms',
  };
</script>

<svelte:document onvisibilitychange={visible} />

{#snippet monthActions()}
  {#if shown}
    {@const before = shown.previous}
    {@const after = shown.next}
    <span class="mo-period">
      <button
        class="icon-btn"
        type="button"
        disabled={!before}
        aria-label={before
          ? t('month.previous', { month: monthName(before.month) })
          : t('month.no_previous')}
        onclick={() => before && openMonth(before.start)}
      >
        <Icon name="back" />
      </button>
      <button
        class="icon-btn"
        type="button"
        disabled={!after}
        aria-label={after ? t('month.next', { month: monthName(after.month) }) : t('month.no_next')}
        onclick={() => after && openMonth(after.start)}
      >
        <Icon name="forward" />
      </button>
    </span>
  {/if}
{/snippet}

{#snippet writeActions()}
  {#if place === 'accounts'}
    <AddButton label={t('accounts.add_title')} onclick={() => (adding = true)} />
  {:else if place === 'transactions'}
    {#if desk.transactions.length > 0 && !desk.picked}
      <button class="btn btn--ghost ca-select" type="button" onclick={() => desk.select(true)}>
        {t('transactions.select')}
      </button>
    {/if}
    {#if desk.handAccounts.length > 0}
      <AddButton label={t('transactions.new')} onclick={() => desk.show('new-tx')} />
    {/if}
  {:else if place === 'categories'}
    <AddButton label={t('categories.add')} onclick={() => desk.show('new-category')} />
  {/if}
{/snippet}

{#if phase === 'server' || place === 'server'}
  <Server initial={server ?? apiBaseUrl} {fetchFn} onChosen={chosen} />
{:else if current() === 'privacy' || current() === 'terms'}
  <Legal page={current() === 'privacy' ? 'privacy' : 'terms'} />
{:else if phase === 'loading'}
  <div class="boot" aria-busy="true">
    <Logo big />
    <p class="sr-only" role="status">{t('app.loading')}</p>
  </div>
{:else if phase === 'unreachable'}
  <main class="auth">
    <div class="auth__box stack">
      <div class="auth__head"><Logo big /></div>
      <ErrorBanner message={t('app.unreachable')} />
      <button class="btn btn--block" type="button" onclick={boot}>{t('app.retry')}</button>
      {#if native}
        <button
          class="btn btn--secondary btn--block"
          type="button"
          onclick={() => {
            phase = 'server';
            go('/server');
          }}
        >
          {t('server.change')}
        </button>
      {/if}
    </div>
  </main>
{:else if me?.email_confirmation && place && PRIVATE.includes(place)}
  <ConfirmEmail {api} {me} onChanged={(next) => (me = next)} onSignOut={signOut} />
{:else if me && place && PRIVATE.includes(place)}
  <Shell
    {me}
    {place}
    questions={desk.questions?.length ?? 0}
    {title}
    actions={place === 'month' ? monthActions : writeActions}
    onSignOut={signOut}
  >
    {#if place === 'month'}
      <Month
        {api}
        data={month}
        {banks}
        today={day}
        questions={desk.questions?.length ?? 0}
        onOpen={openMonth}
        onAnalytics={analyse}
        onEditItem={editItem}
      />
    {:else if place === 'analytics'}
      <Analytics {api} data={analytics} {desk} today={day} start={openFirst} onRetry={load} />
    {:else if place === 'transactions'}
      <Transactions {api} {desk} onRetry={load} />
    {:else if place === 'plan'}
      <Plan {api} {desk} error={desk.error ?? month.error} onRetry={load} />
    {:else if place === 'review'}
      <Review {api} {desk} onRetry={load} />
    {:else if place === 'accounts'}
      <Accounts {api} {me} {desk} {banks} bind:adding onRetry={load} onWrite={write} />
    {:else if place === 'card'}
      <Card {api} {desk} {banks} onRetry={load} />
    {:else if place === 'meal-card'}
      <MealCard {api} {desk} {banks} onRetry={load} />
    {:else if place === 'investment' && account}
      {#key account}<Investment {api} {desk} {account} />{/key}
    {:else if place === 'dividends' && account}
      {#key account}<Dividends {api} {account} today={day} />{/key}
    {:else if place === 'categories'}
      <Categories {api} {desk} onRetry={load} onSee={see} />
    {:else if place === 'category-rules'}
      <CategoryRules {api} {desk} onRetry={load} />
    {:else if place === 'unplanned'}
      <Unplanned {desk} error={desk.error ?? month.error} onRetry={load} onSee={see} />
    {:else if place === 'account'}
      <Account {api} {me} onChanged={(next) => (me = next)} onSignOut={signOut} />
    {:else}
      <Settings
        {api}
        {me}
        onChanged={(next) => (me = next)}
        onSignOut={signOut}
        server={native ? hostOf(server ?? '') : location.host}
      />
    {/if}
  </Shell>
  <Toast {desk} />
{:else if place === 'setup'}
  <Setup {api} onSignedIn={signedIn} />
{:else if place === 'sign-up'}
  <Setup {api} mode="sign-up" onSignedIn={signedIn} />
{:else if place === 'sign-in'}
  <SignIn
    {api}
    signUpOpen={status.sign_up_open}
    providers={status.providers}
    {notice}
    {server}
    onSignedIn={signedIn}
  />
{/if}

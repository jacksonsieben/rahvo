<!--
  Boots the app: asks the API who is signed in; without a session, whether the
  server still needs its first account. Then shows the place the path names,
  or the screen that must come first (setup, sign in). The Android and desktop
  apps first ask which server to talk to.
-->
<script lang="ts">
  import { Api, ApiError, apiBaseUrl, type Me, type SetupStatus } from './lib/api/client';
  import { providerErrorText } from './lib/errors';
  import { locale, t, type MessageKey } from './lib/i18n/index.svelte';
  import { current, go, pathOf, PRIVATE, type Place } from './lib/router.svelte';
  import { hostOf, isApp, savedServer, savedToken, saveServer } from './lib/server';
  import ErrorBanner from './lib/ui/ErrorBanner.svelte';
  import Logo from './lib/ui/Logo.svelte';
  import Shell from './lib/ui/Shell.svelte';
  import Account from './screens/Account.svelte';
  import Accounts from './screens/Accounts.svelte';
  import Month from './screens/Month.svelte';
  import Review from './screens/Review.svelte';
  import Server from './screens/Server.svelte';
  import Settings from './screens/Settings.svelte';
  import Setup from './screens/Setup.svelte';
  import SignIn from './screens/SignIn.svelte';
  import Transactions from './screens/Transactions.svelte';

  let {
    api: given,
    native = isApp(),
    fetchFn = (...args) => fetch(...args),
    today = new Date(),
  }: {
    /** The API to use; by default the page's own server, or in the apps the one chosen. */
    api?: Api;
    /** Runs as the Android or desktop app, which asks for its server. */
    native?: boolean;
    fetchFn?: typeof fetch;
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
    if (me) return PRIVATE.includes(place) ? place : 'month';
    if (status.needed) return 'setup';
    if (place === 'sign-up' && status.sign_up_open) return 'sign-up';
    return 'sign-in';
  }

  const place = $derived(phase === 'ready' ? allowed(current()) : null);

  $effect(() => {
    if (place && place !== current()) {
      go(pathOf(place), { replace: true });
    }
  });

  function chosen(chosenServer: string) {
    if (chosenServer !== server) me = null;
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
    go('/sign-in', { replace: true });
  }

  const monthName = $derived.by(() => {
    const name = new Intl.DateTimeFormat(locale(), { month: 'long' }).format(today);
    return name.charAt(0).toLocaleUpperCase(locale()) + name.slice(1);
  });

  const TITLES: Record<Place, MessageKey> = {
    month: 'nav.month',
    transactions: 'nav.transactions',
    review: 'nav.review',
    accounts: 'nav.accounts',
    settings: 'nav.settings',
    account: 'account.yours',
    'sign-in': 'sign_in.title',
    setup: 'setup.title',
    'sign-up': 'sign_up.title',
    server: 'server.title_short',
  };
</script>

{#if phase === 'server' || place === 'server'}
  <Server initial={server ?? apiBaseUrl} {fetchFn} onChosen={chosen} />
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
{:else if me && place && PRIVATE.includes(place)}
  <Shell {me} {place} title={place === 'month' ? monthName : t(TITLES[place])} onSignOut={signOut}>
    {#if place === 'month'}
      <Month {today} />
    {:else if place === 'transactions'}
      <Transactions />
    {:else if place === 'review'}
      <Review />
    {:else if place === 'accounts'}
      <Accounts />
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

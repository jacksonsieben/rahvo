<!--
  Boots the app: asks the API who is signed in; without a session, whether the
  server still needs its first account. Then shows the place the path names,
  or the screen that must come first (setup, sign in).
-->
<script lang="ts">
  import { Api, ApiError, type Me, type SetupStatus } from './lib/api/client';
  import { locale, t, type MessageKey } from './lib/i18n/index.svelte';
  import { current, go, pathOf, PRIVATE, type Place } from './lib/router.svelte';
  import ErrorBanner from './lib/ui/ErrorBanner.svelte';
  import Logo from './lib/ui/Logo.svelte';
  import Shell from './lib/ui/Shell.svelte';
  import Accounts from './screens/Accounts.svelte';
  import Month from './screens/Month.svelte';
  import Review from './screens/Review.svelte';
  import Settings from './screens/Settings.svelte';
  import Setup from './screens/Setup.svelte';
  import SignIn from './screens/SignIn.svelte';
  import Transactions from './screens/Transactions.svelte';

  let { api = new Api(), today = new Date() }: { api?: Api; today?: Date } = $props();

  let phase = $state<'loading' | 'unreachable' | 'ready'>('loading');
  let me = $state<Me | null>(null);
  let status = $state<SetupStatus>({ needed: false, sign_up_open: false });

  async function boot() {
    phase = 'loading';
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
      phase = 'ready';
    } catch {
      phase = 'unreachable';
    }
  }

  boot();

  /** Where someone in this state may be; any other path is sent here. */
  function allowed(place: Place): Place {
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

  function signedIn(who: Me) {
    me = who;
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
    'sign-in': 'sign_in.title',
    setup: 'setup.title',
    'sign-up': 'sign_up.title',
  };
</script>

{#if phase === 'loading'}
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
    </div>
  </main>
{:else if me && place && PRIVATE.includes(place)}
  <Shell {me} {place} title={place === 'month' ? monthName : t(TITLES[place])}>
    {#if place === 'month'}
      <Month {today} />
    {:else if place === 'transactions'}
      <Transactions />
    {:else if place === 'review'}
      <Review />
    {:else if place === 'accounts'}
      <Accounts />
    {:else}
      <Settings {me} onSignOut={signOut} />
    {/if}
  </Shell>
{:else if place === 'setup'}
  <Setup {api} onSignedIn={signedIn} />
{:else if place === 'sign-up'}
  <Setup {api} mode="sign-up" onSignedIn={signedIn} />
{:else if place === 'sign-in'}
  <SignIn {api} signUpOpen={status.sign_up_open} onSignedIn={signedIn} />
{/if}

<script lang="ts">
  import type { Api, Me, SignInProvider } from '../lib/api/client';
  import { errorText } from '../lib/errors';
  import { t } from '../lib/i18n/index.svelte';
  import { navigate } from '../lib/router.svelte';
  import { hostOf } from '../lib/server';
  import DmText from '../lib/ui/DmText.svelte';
  import ErrorBanner from '../lib/ui/ErrorBanner.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import Logo from '../lib/ui/Logo.svelte';
  import PasswordField from '../lib/ui/PasswordField.svelte';

  let {
    api,
    signUpOpen,
    providers = [],
    notice = '',
    server = null,
    onSignedIn,
  }: {
    api: Api;
    signUpOpen: boolean;
    /** Who else people may sign in with. */
    providers?: SignInProvider[];
    /** Why a provider sent them back here. */
    notice?: string;
    /** In the apps, the server they talk to: shown as a pill that leads to Server address. */
    server?: string | null;
    onSignedIn: (me: Me) => void;
  } = $props();

  let email = $state('');
  let password = $state('');
  // svelte-ignore state_referenced_locally
  let error = $state(notice);
  let busy = $state(false);

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      onSignedIn(await api.signIn({ email, password }));
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<main class="auth">
  <div class="auth__box">
    <div class="auth__head">
      <Logo big />
      <h1><DmText text={t('sign_in.title')} /></h1>
    </div>

    <form class="stack" onsubmit={submit}>
      <label class="field">
        <span class="field__label">{t('auth.email')}</span>
        <input
          class="input"
          type="email"
          autocomplete="username"
          inputmode="email"
          required
          bind:value={email}
        />
      </label>

      <PasswordField id="password" autocomplete="current-password" bind:value={password} />

      {#if error}<ErrorBanner message={error} />{/if}

      <button class="btn btn--block" type="submit" disabled={busy}>
        {busy ? t('auth.working') : t('sign_in.submit')}
      </button>
    </form>

    <!-- Not in the apps yet: the provider would open in their window, which
         Google refuses, and lead back to the website instead of the app. -->
    {#if providers.length && !server}
      <div class="stack auth__providers">
        <p class="auth__or">{t('sign_in.or')}</p>
        {#each providers as provider (provider.id)}
          <a class="btn btn--secondary btn--block" href={api.providerUrl(provider)}>
            {t('sign_in.with', { provider: provider.name })}
          </a>
        {/each}
      </div>
    {/if}

    <div class="auth__foot stack-sm">
      <p>{t('sign_in.forgot')}</p>
      {#if signUpOpen}
        <p>
          {t('sign_in.no_account')}
          <a href="/sign-up" onclick={(e) => navigate(e, '/sign-up')}>{t('sign_in.sign_up')}</a>
        </p>
      {/if}
      <p class="auth__legal">
        <a href="/privacy" onclick={(e) => navigate(e, '/privacy')}>{t('legal.privacy')}</a>
        ·
        <a href="/terms" onclick={(e) => navigate(e, '/terms')}>{t('legal.terms')}</a>
      </p>
      {#if server}
        <a class="server-pill" href="/server" onclick={(e) => navigate(e, '/server')}>
          <Icon name="server" /><span>{t('server.pill')}</span><b>{hostOf(server)}</b>
        </a>
      {/if}
    </div>
  </div>
</main>

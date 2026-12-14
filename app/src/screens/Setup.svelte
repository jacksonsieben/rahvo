<!--
  The first account, while the server has none. The setup code, printed in the
  server's log, proves that whoever fills this in runs the server. Without the
  code (sign-up) it is the screen for creating an account on an open server.
-->
<script lang="ts">
  import type { Api, Me } from '../lib/api/client';
  import { errorText } from '../lib/errors';
  import { t } from '../lib/i18n/index.svelte';
  import { navigate } from '../lib/router.svelte';
  import DmText from '../lib/ui/DmText.svelte';
  import ErrorBanner from '../lib/ui/ErrorBanner.svelte';
  import Logo from '../lib/ui/Logo.svelte';
  import PasswordField from '../lib/ui/PasswordField.svelte';

  let {
    api,
    mode = 'setup',
    onSignedIn,
  }: { api: Api; mode?: 'setup' | 'sign-up'; onSignedIn: (me: Me) => void } = $props();

  let code = $state('');
  let name = $state('');
  let email = $state('');
  let password = $state('');
  let error = $state('');
  let busy = $state(false);

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      const me =
        mode === 'setup'
          ? await api.createFirstAccount({ code, name, email, password })
          : await api.signUp({ name, email, password });
      onSignedIn(me);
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
      {#if mode === 'setup'}
        <h1><DmText text={t('setup.title_short')} label={t('setup.title')} /></h1>
        <p>{t('setup.lead')}</p>
      {:else}
        <h1><DmText text={t('sign_up.title')} /></h1>
      {/if}
    </div>

    <form class="stack" onsubmit={submit}>
      {#if mode === 'setup'}
        <label class="field">
          <span class="field__label">{t('setup.code')}</span>
          <input
            class="input input--code"
            autocomplete="one-time-code"
            placeholder="XXXX-XXXX"
            spellcheck="false"
            autocapitalize="characters"
            required
            bind:value={code}
          />
          <span class="field__hint">{t('setup.code_hint')}</span>
        </label>
      {/if}

      <label class="field">
        <span class="field__label">{t('auth.name')}</span>
        <input class="input" autocomplete="name" required bind:value={name} />
      </label>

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
        <span class="field__hint">{t('setup.email_hint')}</span>
      </label>

      <PasswordField
        id="new-password"
        autocomplete="new-password"
        hint={t('setup.password_hint')}
        bind:value={password}
      />

      {#if error}<ErrorBanner message={error} />{/if}

      <button class="btn btn--block" type="submit" disabled={busy}>
        {busy ? t('auth.working') : mode === 'setup' ? t('setup.submit') : t('sign_up.submit')}
      </button>
    </form>

    {#if mode === 'sign-up'}
      <div class="auth__foot">
        <p>
          {t('sign_up.have_account')}
          <a href="/sign-in" onclick={(e) => navigate(e, '/sign-in')}>{t('sign_up.sign_in')}</a>
        </p>
      </div>
    {/if}
  </div>
</main>

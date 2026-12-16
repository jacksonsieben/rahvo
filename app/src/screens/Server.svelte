<!--
  Server address: the first screen of the Android and desktop apps, and where
  the server pill on Sign in leads. On the web the server is the page's own
  address, so this screen never shows there.
-->
<script lang="ts">
  import { Api, ApiError, getHealth, type SetupStatus } from '../lib/api/client';
  import { t } from '../lib/i18n/index.svelte';
  import { certificateInvalid, isOlder, MIN_SERVER_VERSION, normalizeServer } from '../lib/server';
  import DmText from '../lib/ui/DmText.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import Logo from '../lib/ui/Logo.svelte';

  let {
    initial = '',
    fetchFn = (...args) => fetch(...args),
    onChosen,
  }: {
    initial?: string;
    fetchFn?: typeof fetch;
    onChosen: (server: string) => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let address = $state(initial);
  let error = $state('');
  let busy = $state(false);
  let found = $state<{ server: string; version: string; status: SetupStatus } | null>(null);

  /** Nobody is signed in to the address being checked: no token goes there. */
  const noToken = { get: () => null, set: () => {} };

  async function check() {
    error = '';
    found = null;
    const server = normalizeServer(address);
    if (!server) {
      error = t('server.not_an_address');
      return;
    }
    busy = true;
    try {
      let noAnswer = false;
      const health = await getHealth(server, fetchFn).catch((cause: unknown) => {
        noAnswer = cause instanceof ApiError && cause.status === undefined;
        return null;
      });
      if (health?.status !== 'ok') {
        const badCertificate = noAnswer && (await certificateInvalid(server));
        error = t(badCertificate ? 'server.bad_certificate' : 'server.unreachable');
        return;
      }
      if (!health.version || isOlder(health.version, MIN_SERVER_VERSION)) {
        error = t('server.too_old', { version: MIN_SERVER_VERSION });
        return;
      }
      const status = await new Api(server, fetchFn, noToken).setupStatus().catch(() => null);
      if (!status) {
        error = t('server.unreachable');
        return;
      }
      address = server;
      found = { server, version: health.version, status };
    } finally {
      busy = false;
    }
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (found) onChosen(found.server);
    else void check();
  }

  function edited() {
    found = null;
    error = '';
  }
</script>

<main class="auth">
  <div class="auth__box">
    <div class="auth__head">
      <Logo big />
      <h1><DmText text={t('server.title_short')} label={t('server.title')} /></h1>
      <p>{t('server.lead')}</p>
    </div>

    <form class="stack" onsubmit={submit} novalidate>
      <label class="field">
        <span class="field__label">{t('server.address')}</span>
        <input
          class="input"
          type="url"
          inputmode="url"
          autocomplete="url"
          autocapitalize="none"
          spellcheck="false"
          placeholder="https://rahvo.example.com"
          aria-invalid={error ? 'true' : undefined}
          aria-describedby="server-hint"
          bind:value={address}
          oninput={edited}
        />
        {#if error}
          <span class="field__error" id="server-hint" role="alert">{error}</span>
        {:else}
          <span class="field__hint" id="server-hint">{t('server.hint')}</span>
        {/if}
      </label>

      {#if found}
        <div class="banner" role="status">
          <Icon name="check" />
          <div>
            <b>{t('server.found', { version: found.version })}</b>
            {found.status.needed ? t('server.found_new') : t('server.found_users')}
          </div>
        </div>
        <button class="btn btn--block" type="submit">{t('server.continue')}</button>
      {:else}
        <button class="btn btn--secondary btn--block" type="submit" disabled={busy}>
          {busy ? t('auth.working') : t('server.check')}
        </button>
      {/if}
    </form>
  </div>
</main>

<!--
  Comes before everything else while the account must confirm its email: the
  server answers `email_unconfirmed` to the rest until the code sent to it is
  typed here. Also: send another code, correct a mistyped email, sign out.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ApiError, type Api, type Me } from '../lib/api/client';
  import { errorText } from '../lib/errors';
  import { t } from '../lib/i18n/index.svelte';
  import DmText from '../lib/ui/DmText.svelte';
  import ErrorBanner from '../lib/ui/ErrorBanner.svelte';
  import Logo from '../lib/ui/Logo.svelte';

  let {
    api,
    me,
    onChanged,
    onSignOut,
  }: {
    api: Api;
    /** Has `email_confirmation`: what to show comes from it. */
    me: Me;
    /** The account as the server now has it; confirmed once `email_confirmation` is null. */
    onChanged: (me: Me) => void;
    onSignOut: () => void;
  } = $props();

  const pending = $derived(me.email_confirmation);
  const email = $derived(me.email ?? '');

  let code = $state('');
  let newEmail = $state('');
  let changing = $state(false);
  let busy = $state(false);
  let sending = $state(false);
  let resent = $state(false);
  let error = $state('');

  /** Seconds before another code may be sent, counted down here. */
  let wait = $derived(pending?.resend_in_seconds ?? 0);

  $effect(() => {
    if (wait <= 0) return;
    const timer = setInterval(() => {
      wait = Math.max(0, wait - 1);
    }, 1000);
    return () => clearInterval(timer);
  });

  /** Runs one request that answers the account, showing why it failed. */
  async function run(request: () => Promise<Me>): Promise<boolean> {
    error = '';
    try {
      onChanged(await request());
      return true;
    } catch (e) {
      error = errorText(e);
      // The server says how long to wait before another code.
      if (e instanceof ApiError && e.code === 'code_recently_sent' && e.retryAfter) {
        wait = e.retryAfter;
      }
      return false;
    }
  }

  async function send() {
    sending = true;
    resent = false;
    if (await run(() => api.sendEmailCode())) resent = true;
    sending = false;
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    resent = false;
    if (!(await run(() => api.confirmEmail(code)))) code = '';
    busy = false;
  }

  async function change(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    resent = false;
    if (await run(() => api.changeEmail(newEmail))) {
      changing = false;
      code = '';
    }
    busy = false;
  }

  // The account just came, with no code on its way: send one.
  onMount(() => {
    if (pending?.can_send && !pending.code_sent && pending.resend_in_seconds === 0) void send();
  });
</script>

<main class="auth">
  <div class="auth__box">
    <div class="auth__head">
      <Logo big />
      <h1><DmText text={t('confirm.title')} /></h1>
    </div>

    {#if !pending?.can_send}
      <div class="stack">
        <p>{t('confirm.cannot_send', { email })}</p>
      </div>
    {:else if changing}
      <form class="stack" onsubmit={change}>
        <label class="field">
          <span class="field__label">{t('confirm.new_email')}</span>
          <input
            class="input"
            type="email"
            autocomplete="email"
            inputmode="email"
            required
            bind:value={newEmail}
          />
        </label>
        {#if error}<ErrorBanner message={error} />{/if}
        <button class="btn btn--block" type="submit" disabled={busy}>
          {busy ? t('auth.working') : t('confirm.change')}
        </button>
        <button
          class="btn btn--secondary btn--block"
          type="button"
          onclick={() => {
            changing = false;
            error = '';
          }}
        >
          {t('confirm.cancel')}
        </button>
      </form>
    {:else}
      <form class="stack" onsubmit={submit}>
        <p role="status">
          {#if sending}
            {t('confirm.sending', { email })}
          {:else if pending.code_sent}
            {t('confirm.sent', { email })}
          {:else}
            {t('confirm.not_sent', { email })}
          {/if}
        </p>
        {#if pending.code_sent}
          <label class="field">
            <span class="field__label">{t('confirm.code')}</span>
            <input
              class="input confirm__code"
              type="text"
              autocomplete="one-time-code"
              inputmode="numeric"
              pattern="[0-9 ]*"
              maxlength="9"
              required
              bind:value={code}
            />
          </label>
        {/if}
        {#if resent}<p class="confirm__note">{t('confirm.resent')}</p>{/if}
        {#if error}<ErrorBanner message={error} />{/if}
        {#if pending.code_sent}
          <button class="btn btn--block" type="submit" disabled={busy}>
            {busy ? t('auth.working') : t('confirm.submit')}
          </button>
        {/if}
        <button
          class="btn btn--secondary btn--block"
          type="button"
          disabled={sending || wait > 0}
          onclick={send}
        >
          {#if wait > 0}
            {t('confirm.resend_in', { seconds: wait })}
          {:else}
            {pending.code_sent ? t('confirm.resend') : t('confirm.send')}
          {/if}
        </button>
        {#if pending.code_sent}<p class="confirm__note">{t('confirm.spam')}</p>{/if}
      </form>
    {/if}

    <div class="auth__foot stack-sm">
      {#if pending?.contact}
        <p class="confirm__note">
          {t('confirm.help')}
          <a href={`mailto:${pending.contact}`}>{pending.contact}</a>
        </p>
      {/if}
      {#if pending?.can_send && !changing}
        <p>
          <button
            class="btn btn--ghost"
            type="button"
            onclick={() => {
              changing = true;
              newEmail = email;
              error = '';
            }}
          >
            {t('confirm.wrong_email')}
          </button>
        </p>
      {/if}
      <p>
        <button class="btn btn--ghost" type="button" onclick={onSignOut}>
          {t('confirm.sign_out')}
        </button>
      </p>
    </div>
  </div>
</main>

<style>
  .confirm__code {
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.3em;
    text-align: center;
    font-size: var(--t-lg);
  }

  .confirm__note {
    color: var(--ink-2);
    font-size: var(--t-sm);
  }
</style>

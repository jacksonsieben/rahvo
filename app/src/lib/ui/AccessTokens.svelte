<!--
  The sheet of personal access tokens, from Settings (issue #124): tokens that
  only read, for whoever helps the person through the API or an MCP server. It
  lists them with their last use, makes a new one (shown this once) and revokes
  one. The server keeps only a hash: a lost token is revoked and made again.
-->
<script lang="ts">
  import type { AccessToken, AccessTokenCreated, Api } from '../api/client';
  import { errorText } from '../errors';
  import { locale, t } from '../i18n/index.svelte';
  import ErrorBanner from './ErrorBanner.svelte';
  import Icon from './Icon.svelte';
  import Sheet from './Sheet.svelte';

  let { open = $bindable(false), api }: { open?: boolean; api: Api } = $props();

  let tokens = $state<AccessToken[]>();
  let error = $state('');
  let busy = $state(false);
  let creating = $state(false);
  let name = $state('');
  let days = $state(30);
  let created = $state<AccessTokenCreated>();
  let copied = $state(false);
  /** The token whose Revoke was tapped once, waiting for the second tap. */
  let revoking = $state<string>();

  // Opens on the list, fresh; closing forgets a token shown, so it is shown once.
  $effect(() => {
    if (!open) {
      created = undefined;
      creating = false;
      revoking = undefined;
      error = '';
      return;
    }
    void load();
  });

  async function load() {
    try {
      tokens = await api.accessTokens();
    } catch (e) {
      error = errorText(e);
    }
  }

  function startCreating() {
    name = '';
    days = 30;
    error = '';
    creating = true;
  }

  async function create(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      created = await api.createAccessToken({ name, days });
      copied = false;
      creating = false;
      await load();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function copy() {
    if (!created) return;
    try {
      await navigator.clipboard.writeText(created.secret);
      copied = true;
    } catch {
      // No clipboard here: the token stays selectable.
    }
  }

  async function revoke(token: AccessToken) {
    if (revoking !== token.id) {
      revoking = token.id;
      return;
    }
    busy = true;
    error = '';
    try {
      await api.revokeAccessToken(token.id);
      revoking = undefined;
      await load();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  function when(at: string): string {
    return new Intl.DateTimeFormat(locale(), {
      day: 'numeric',
      month: 'short',
      hour: '2-digit',
      minute: '2-digit',
    }).format(new Date(at));
  }

  function day(at: string): string {
    return new Intl.DateTimeFormat(locale(), { day: 'numeric', month: 'short', year: 'numeric' })
      .format(new Date(at))
      .replace('.', '');
  }

  function standing(token: AccessToken): string {
    switch (token.status) {
      case 'active':
        return t('tokens.expires', { day: day(token.expires_at) });
      case 'expired':
        return t('tokens.expired', { day: day(token.expires_at) });
      case 'revoked':
        return t('tokens.revoked', { day: day(token.revoked_at ?? token.expires_at) });
    }
  }

  const example = $derived(
    created
      ? `curl -H "Authorization: Bearer ${created.secret}" ${api.baseUrl || location.origin}/api/month`
      : '',
  );
</script>

<Sheet bind:open id="tokens" title={t('tokens.title')}>
  {#if created}
    <div class="stack">
      <div class="banner banner--warn" role="status">
        <Icon name="info" />
        <div>{t('tokens.shown_once')}</div>
      </div>
      <label class="field">
        <span class="field__label">{created.token.name}</span>
        <input
          class="input mono"
          readonly
          value={created.secret}
          onfocus={(e) => e.currentTarget.select()}
        />
      </label>
      <button class="btn btn--secondary btn--block" type="button" onclick={copy}>
        {copied ? t('tokens.copied') : t('tokens.copy')}
      </button>
      <p class="small muted">{t('tokens.how')}</p>
      <code class="small tokens__example">{example}</code>
      <button class="btn btn--block" type="button" onclick={() => (created = undefined)}>
        {t('sheet.done')}
      </button>
    </div>
  {:else if creating}
    <form class="stack" onsubmit={create}>
      <label class="field">
        <span class="field__label">{t('tokens.name')}</span>
        <input class="input" required maxlength="60" bind:value={name} />
        <span class="field__hint">{t('tokens.name_hint')}</span>
      </label>
      <label class="field">
        <span class="field__label">{t('tokens.days')}</span>
        <input class="input" type="number" min="1" max="90" required bind:value={days} />
        <span class="field__hint">{t('tokens.days_hint')}</span>
      </label>
      <p class="small muted">{t('tokens.read_only')}</p>
      {#if error}<ErrorBanner message={error} />{/if}
      <button class="btn btn--block" type="submit" disabled={busy}>
        {busy ? t('auth.working') : t('tokens.create')}
      </button>
      <button class="btn btn--ghost btn--block" type="button" onclick={() => (creating = false)}>
        {t('tokens.cancel')}
      </button>
    </form>
  {:else}
    <div class="stack">
      <p class="small muted">{t('tokens.text')}</p>
      {#if error}<ErrorBanner message={error} />{/if}
      {#if tokens && tokens.length === 0}
        <p class="muted">{t('tokens.none')}</p>
      {:else if tokens}
        <div class="card card--flush">
          <ul class="list">
            {#each tokens as token (token.id)}
              <li class="lrow">
                <span class="lrow__body">
                  <span class="lrow__title d-block">{token.name}</span>
                  <span class="lrow__meta d-block">{standing(token)}</span>
                  <span class="lrow__meta d-block tokens__use">
                    {#if token.last_use}
                      {t('tokens.last_use', {
                        when: when(token.last_use.used_at),
                        route: `${token.last_use.method} ${token.last_use.path}`,
                      })}
                      {#if token.last_use.refused}· {t('tokens.refused')}{/if}
                    {:else}
                      {t('tokens.never_used')}
                    {/if}
                  </span>
                </span>
                {#if token.status === 'active'}
                  <button
                    class="btn btn--danger"
                    type="button"
                    disabled={busy}
                    onclick={() => revoke(token)}
                  >
                    {revoking === token.id ? t('tokens.revoke_sure') : t('tokens.revoke')}
                  </button>
                {:else}
                  <span class="chip chip--off">
                    {t(token.status === 'revoked' ? 'tokens.chip_revoked' : 'tokens.chip_expired')}
                  </span>
                {/if}
              </li>
            {/each}
          </ul>
        </div>
      {/if}
      <button class="btn btn--block" type="button" onclick={startCreating}>
        {t('tokens.new')}
      </button>
    </div>
  {/if}
</Sheet>

<style>
  .mono,
  .tokens__example {
    font-family: ui-monospace, monospace;
  }
  .tokens__example {
    display: block;
    overflow-wrap: anywhere;
  }
  .tokens__use {
    overflow-wrap: anywhere;
  }
</style>

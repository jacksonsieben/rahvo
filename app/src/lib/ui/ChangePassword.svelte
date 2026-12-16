<!--
  The sheet that changes the password, from Your account and from Settings. It
  asks for the current one; the person's other devices are signed out.
-->
<script lang="ts">
  import type { Api, Me } from '../api/client';
  import { errorText } from '../errors';
  import { t } from '../i18n/index.svelte';
  import ErrorBanner from './ErrorBanner.svelte';
  import Icon from './Icon.svelte';
  import PasswordField from './PasswordField.svelte';
  import Sheet from './Sheet.svelte';

  let { open = $bindable(false), api, me }: { open?: boolean; api: Api; me: Me } = $props();

  let current = $state('');
  let next = $state('');
  let error = $state('');
  let busy = $state(false);
  let done = $state(false);

  // Keeps no password once closed, so it always opens empty.
  $effect(() => {
    if (open) return;
    current = '';
    next = '';
    error = '';
    done = false;
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      await api.changePassword({ current, new: next });
      done = true;
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<Sheet bind:open id="password" title={t('settings.change_password')}>
  {#if done}
    <div class="banner" role="status">
      <Icon name="info" />
      <div>{t('password.done')}</div>
    </div>
    <button class="btn btn--block" type="button" onclick={() => (open = false)}>
      {t('sheet.done')}
    </button>
  {:else}
    <form class="stack" onsubmit={submit}>
      <PasswordField
        id="current-password"
        autocomplete="current-password"
        label={t('password.current')}
        bind:value={current}
      />
      <PasswordField
        id="new-password"
        autocomplete="new-password"
        label={t('password.new')}
        hint={t('setup.password_hint')}
        bind:value={next}
      />
      <!-- For password managers: whose password this is. -->
      <input type="text" autocomplete="username" value={me.email ?? ''} readonly hidden />
      <p class="small muted">{t('password.others')}</p>
      {#if error}<ErrorBanner message={error} />{/if}
      <button class="btn btn--block" type="submit" disabled={busy}>
        {busy ? t('auth.working') : t('settings.change_password')}
      </button>
    </form>
  {/if}
</Sheet>

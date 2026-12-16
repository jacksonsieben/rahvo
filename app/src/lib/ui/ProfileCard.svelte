<!--
  Who is signed in: avatar (initials), name and email, with the pencil that
  edits the profile. Settings and Your account both start with it.
-->
<script lang="ts">
  import type { Api, Me } from '../api/client';
  import { errorText } from '../errors';
  import { t } from '../i18n/index.svelte';
  import ErrorBanner from './ErrorBanner.svelte';
  import Icon from './Icon.svelte';
  import Sheet from './Sheet.svelte';

  let { api, me, onChanged }: { api: Api; me: Me; onChanged: (me: Me) => void } = $props();

  let editing = $state(false);
  let name = $state('');
  let error = $state('');
  let busy = $state(false);

  function edit() {
    name = me.name;
    error = '';
    editing = true;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      onChanged(await api.updateProfile({ name }));
      editing = false;
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<section class="card row">
  <span class="avatar" style="width: 48px; height: 48px; font-size: 18px" aria-hidden="true">
    {me.initials}
  </span>
  <div class="grow profile__who">
    <b>{me.name}</b>
    <p class="small muted">
      {me.email ?? ''}{#if me.is_admin}{me.email ? ' · ' : ''}{t('nav.admin')}{/if}
    </p>
  </div>
  <button
    class="icon-btn"
    type="button"
    aria-haspopup="dialog"
    aria-label={t('account.edit')}
    onclick={edit}
  >
    <Icon name="pen" />
  </button>
</section>

<Sheet bind:open={editing} id="profile" title={t('account.edit')}>
  <form class="stack" onsubmit={save}>
    <label class="field">
      <span class="field__label">{t('auth.name')}</span>
      <input class="input" autocomplete="name" required bind:value={name} />
    </label>
    {#if me.email}
      <div class="profile__who">
        <span class="field__label">{t('auth.email')}</span>
        <span>{me.email}</span>
        <span class="field__hint">{t('account.email_fixed')}</span>
      </div>
    {/if}
    {#if error}<ErrorBanner message={error} />{/if}
    <button class="btn btn--block" type="submit" disabled={busy}>
      {busy ? t('auth.working') : t('account.save')}
    </button>
  </form>
</Sheet>

<style>
  .profile__who {
    overflow-wrap: anywhere;
  }
</style>

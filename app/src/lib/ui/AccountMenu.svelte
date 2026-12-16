<!--
  The account menu (month design, #16): the avatar in the top bar, or the user
  block of the sidebar, opens it. It leads to the Rahvo account, the settings
  and signing out. The account screen itself is not designed yet, so its row
  says that it comes later.
-->
<script lang="ts">
  import type { Me } from '../api/client';
  import { t } from '../i18n/index.svelte';
  import { navigate } from '../router.svelte';
  import Icon from './Icon.svelte';
  import Sheet from './Sheet.svelte';

  let {
    open = $bindable(false),
    me,
    onSignOut,
  }: { open?: boolean; me: Me; onSignOut: () => Promise<void> } = $props();

  let accountLater = $state(false);
  let signingOut = $state(false);

  $effect(() => {
    if (open) accountLater = false;
  });

  function settings(event: MouseEvent) {
    open = false;
    navigate(event, '/settings');
  }

  async function signOut() {
    signingOut = true;
    try {
      await onSignOut();
      open = false;
    } finally {
      signingOut = false;
    }
  }
</script>

<Sheet bind:open id="account">
  {#snippet header()}
    <div class="row account__who">
      <span class="avatar account__avatar" aria-hidden="true">{me.initials}</span>
      <span>
        <b class="d-block" id="account-title">{me.name}</b>
        <span class="small muted d-block">
          {me.signed_in_with
            ? t('account.signed_in_with', { provider: me.signed_in_with })
            : t('account.signed_in_with_password')}
        </span>
      </span>
    </div>
  {/snippet}
  <div class="card card--flush">
    <ul class="list">
      <li>
        <button class="lrow" type="button" onclick={() => (accountLater = true)}>
          <span class="lrow__lead"><Icon name="key" /></span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('account.yours')}</span>
            <span class="lrow__meta d-block">{t('account.yours_text')}</span>
          </span>
          <Icon name="chevron" class="lrow__chev" />
        </button>
      </li>
      <li>
        <a class="lrow" href="/settings" onclick={settings}>
          <span class="lrow__lead"><Icon name="settings" /></span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('nav.settings')}</span>
            <span class="lrow__meta d-block">{t('account.settings_text')}</span>
          </span>
          <Icon name="chevron" class="lrow__chev" />
        </a>
      </li>
      <li>
        <button class="lrow" type="button" disabled={signingOut} onclick={signOut}>
          <span class="lrow__lead"><Icon name="logout" /></span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('settings.sign_out')}</span>
          </span>
        </button>
      </li>
    </ul>
  </div>
  {#if accountLater}
    <div class="banner" role="status">
      <Icon name="info" />
      <div>{t('account.later')}</div>
    </div>
  {/if}
</Sheet>

<!--
  Your account, from the avatar's menu: who you are, how you sign in, and
  signing out. Providers (Google, GitHub…, issue #19) will be more rows of
  "Ways to sign in".
-->
<script lang="ts">
  import type { Api, Me } from '../lib/api/client';
  import { t } from '../lib/i18n/index.svelte';
  import ChangePassword from '../lib/ui/ChangePassword.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import ProfileCard from '../lib/ui/ProfileCard.svelte';

  let {
    api,
    me,
    onChanged,
    onSignOut,
  }: {
    api: Api;
    me: Me;
    onChanged: (me: Me) => void;
    onSignOut: () => Promise<void>;
  } = $props();

  let changingPassword = $state(false);
  let signingOut = $state(false);

  async function signOut() {
    signingOut = true;
    try {
      await onSignOut();
    } finally {
      signingOut = false;
    }
  }
</script>

<ProfileCard {api} {me} {onChanged} />

<section>
  <div class="section-title"><h2>{t('account.ways')}</h2></div>
  <div class="card card--flush">
    <ul class="list">
      <li>
        <button
          class="lrow"
          type="button"
          aria-haspopup="dialog"
          onclick={() => (changingPassword = true)}
        >
          <span class="lrow__lead"><Icon name="key" /></span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('account.password_way')}</span>
            <span class="lrow__meta d-block">{t('settings.change_password')}</span>
          </span>
          <Icon name="chevron" class="lrow__chev" />
        </button>
      </li>
    </ul>
  </div>
</section>

<button class="btn btn--danger btn--block" type="button" disabled={signingOut} onclick={signOut}>
  <Icon name="logout" />{t('settings.sign_out')}
</button>

<ChangePassword bind:open={changingPassword} {api} {me} />

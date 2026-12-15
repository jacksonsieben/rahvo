<!--
  Settings. Theme, hiding amounts, language and signing out work; the rows for
  what later issues build (password, devices, users, open banking, currency,
  formats) are shown as in the design but cannot be opened yet.
-->
<script lang="ts">
  import type { Me } from '../lib/api/client';
  import { LOCALES, locale, setLocale, t, type Locale } from '../lib/i18n/index.svelte';
  import { prefs, setHideAmounts, setTheme, type Theme } from '../lib/prefs.svelte';
  import Icon from '../lib/ui/Icon.svelte';

  let {
    me,
    onSignOut,
    version = __RAHVO_VERSION__,
  }: { me: Me; onSignOut: () => Promise<void>; version?: string } = $props();

  const THEMES: {
    value: Theme;
    label: 'settings.theme_system' | 'settings.theme_light' | 'settings.theme_dark';
  }[] = [
    { value: 'system', label: 'settings.theme_system' },
    { value: 'light', label: 'settings.theme_light' },
    { value: 'dark', label: 'settings.theme_dark' },
  ];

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

<section class="card row">
  <span class="avatar" style="width: 48px; height: 48px; font-size: 18px" aria-hidden="true">
    {me.initials}
  </span>
  <div class="grow">
    <b>{me.name}</b>
    <p class="small muted">
      {me.email ?? ''}{#if me.is_admin}{me.email ? ' · ' : ''}{t('nav.admin')}{/if}
    </p>
  </div>
</section>

<section>
  <div class="section-title"><h2>{t('settings.appearance')}</h2></div>
  <div class="card stack">
    <div>
      <p class="field__label" id="theme-label">{t('settings.theme')}</p>
      <div class="seg" role="radiogroup" aria-labelledby="theme-label">
        {#each THEMES as theme (theme.value)}
          <label>
            <input
              type="radio"
              name="theme"
              value={theme.value}
              checked={prefs.theme === theme.value}
              onchange={() => setTheme(theme.value)}
            /><span>{t(theme.label)}</span>
          </label>
        {/each}
      </div>
    </div>
    <label class="row row--between">
      <span>
        <b>{t('settings.hide_amounts')}</b>
        <span class="small muted d-block">{t('settings.hide_amounts_text')}</span>
      </span>
      <span class="switch">
        <input
          type="checkbox"
          checked={prefs.hideAmounts}
          onchange={(e) => setHideAmounts(e.currentTarget.checked)}
        /><span></span>
      </span>
    </label>
  </div>
</section>

<section>
  <div class="section-title"><h2>{t('settings.language_format')}</h2></div>
  <div class="card card--flush">
    <ul class="list">
      <li>
        <label class="lrow lrow--select">
          <span class="lrow__lead"><Icon name="globe" /></span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('settings.language')}</span>
          </span>
          <span class="lrow__trail">
            <select
              class="input"
              value={locale()}
              onchange={(e) => setLocale(e.currentTarget.value as Locale)}
            >
              {#each LOCALES as option (option.code)}
                <option value={option.code} lang={option.code}>{option.name}</option>
              {/each}
            </select>
          </span>
        </label>
      </li>
      <li>
        <div class="lrow" title={t('settings.later')}>
          <span class="lrow__lead">€</span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('settings.currency')}</span>
            <span class="lrow__meta d-block">{t('settings.currency_text')}</span>
          </span>
        </div>
      </li>
      <li>
        <div class="lrow" title={t('settings.later')}>
          <span class="lrow__lead">1,0</span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('settings.format')}</span>
            <span class="lrow__meta d-block">{t('settings.later')}</span>
          </span>
        </div>
      </li>
    </ul>
  </div>
</section>

<section>
  <div class="section-title"><h2>{t('settings.security')}</h2></div>
  <div class="card card--flush">
    <ul class="list">
      <li>
        <div class="lrow" title={t('settings.later')}>
          <span class="lrow__lead"><Icon name="key" /></span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('settings.change_password')}</span>
            <span class="lrow__meta d-block">{t('settings.later')}</span>
          </span>
        </div>
      </li>
      <li>
        <div class="lrow" title={t('settings.later')}>
          <span class="lrow__lead"><Icon name="lock" /></span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('settings.devices')}</span>
            <span class="lrow__meta d-block">{t('settings.later')}</span>
          </span>
        </div>
      </li>
    </ul>
  </div>
</section>

{#if me.is_admin}
  <section>
    <div class="section-title">
      <h2>{t('settings.server')}</h2>
      <span class="chip chip--brand chip--plain">{t('nav.admin')}</span>
    </div>
    <div class="card card--flush">
      <ul class="list">
        <li>
          <div class="lrow" title={t('settings.later')}>
            <span class="lrow__lead"><Icon name="users" /></span>
            <span class="lrow__body">
              <span class="lrow__title d-block">{t('settings.users')}</span>
              <span class="lrow__meta d-block">{t('settings.users_text')}</span>
            </span>
          </div>
        </li>
        <li>
          <div class="lrow" title={t('settings.later')}>
            <span class="lrow__lead"><Icon name="server" /></span>
            <span class="lrow__body">
              <span class="lrow__title d-block">{t('settings.open_banking')}</span>
              <span class="lrow__meta d-block">{t('settings.open_banking_text')}</span>
            </span>
            <span class="chip chip--warn">{t('settings.to_do')}</span>
          </div>
        </li>
        <li>
          <div class="lrow">
            <span class="lrow__lead"><Icon name="info" /></span>
            <span class="lrow__body">
              <span class="lrow__title d-block">{t('settings.version', { version })}</span>
            </span>
          </div>
        </li>
      </ul>
    </div>
  </section>
{/if}

<button class="btn btn--danger btn--block" type="button" disabled={signingOut} onclick={signOut}>
  <Icon name="logout" />{t('settings.sign_out')}
</button>

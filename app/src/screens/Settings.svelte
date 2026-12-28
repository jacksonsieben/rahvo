<!--
  Settings. The profile, theme, hiding amounts, language, password and signing
  out work, and the admin sees whether the server can connect banks, and how to set it up.
  The rows for what later issues build (devices, users, currency, formats) are shown as in
  the design and open a sheet that says so.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { Api, Me } from '../lib/api/client';
  import { TINT } from '../lib/dm';
  import { LOCALES, locale, setLocale, t, type Locale } from '../lib/i18n/index.svelte';
  import { navigate } from '../lib/router.svelte';
  import { prefs, setHideAmounts, setTheme, type Theme } from '../lib/prefs.svelte';
  import { mark } from '../lib/month/cascade';
  import AccessTokens from '../lib/ui/AccessTokens.svelte';
  import ChangePassword from '../lib/ui/ChangePassword.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import ProfileCard from '../lib/ui/ProfileCard.svelte';
  import Sheet from '../lib/ui/Sheet.svelte';
  import Svg from '../lib/ui/Svg.svelte';

  let {
    api,
    me,
    onChanged,
    onSignOut,
    version = __RAHVO_VERSION__,
    server = location.host,
  }: {
    api: Api;
    me: Me;
    onChanged: (me: Me) => void;
    onSignOut: () => Promise<void>;
    version?: string;
    /** The address of the server this app talks to. */
    server?: string;
  } = $props();

  type Later = 'settings.currency' | 'settings.format' | 'settings.devices' | 'settings.users';

  let choosingLanguage = $state(false);
  let changingPassword = $state(false);
  let showingTokens = $state(false);
  let showingLater = $state(false);
  let showingOpenBanking = $state(false);
  let later = $state<Later>('settings.currency');

  /** Whether the server has its open banking credentials; unknown until it answers. */
  let configured = $state<boolean>();

  onMount(async () => {
    if (!me.is_admin) return;
    try {
      configured = (await api.openBanking()).configured;
    } catch {
      // Unknown: the row shows neither.
    }
  });

  function openLater(row: Later) {
    later = row;
    showingLater = true;
  }

  function choose(next: Locale) {
    setLocale(next);
    choosingLanguage = false;
  }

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

<ProfileCard {api} {me} {onChanged} />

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
  <div class="section-title"><h2>{t('settings.money')}</h2></div>
  <div class="card card--flush">
    <ul class="list">
      <li>
        <a class="lrow" href="/categories" onclick={(e) => navigate(e, '/categories')}>
          <span class="lrow__lead"><Svg svg={mark('triangle', TINT.triangle)} /></span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('categories.title')}</span>
            <span class="lrow__meta d-block">{t('settings.categories_text')}</span>
          </span>
          <Icon name="chevron" class="lrow__chev" />
        </a>
      </li>
      <li>
        <a class="lrow" href="/category-rules" onclick={(e) => navigate(e, '/category-rules')}>
          <span class="lrow__lead"><Svg svg={mark('bar', TINT.bar)} /></span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('crules.title')}</span>
            <span class="lrow__meta d-block">{t('settings.crules_text')}</span>
          </span>
          <Icon name="chevron" class="lrow__chev" />
        </a>
      </li>
    </ul>
  </div>
</section>

<section>
  <div class="section-title"><h2>{t('settings.language_format')}</h2></div>
  <div class="card card--flush">
    <ul class="list">
      <li>
        <button
          class="lrow"
          type="button"
          aria-haspopup="dialog"
          onclick={() => (choosingLanguage = true)}
        >
          <span class="lrow__lead"><Icon name="globe" /></span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('settings.language')}</span>
            <span class="lrow__meta d-block">
              {LOCALES.find((option) => option.code === locale())?.name}
            </span>
          </span>
          <Icon name="chevron" class="lrow__chev" />
        </button>
      </li>
      <li>
        <button
          class="lrow"
          type="button"
          aria-haspopup="dialog"
          onclick={() => openLater('settings.currency')}
        >
          <span class="lrow__lead">€</span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('settings.currency')}</span>
            <span class="lrow__meta d-block">{t('settings.currency_text')}</span>
          </span>
          <Icon name="chevron" class="lrow__chev" />
        </button>
      </li>
      <li>
        <button
          class="lrow"
          type="button"
          aria-haspopup="dialog"
          onclick={() => openLater('settings.format')}
        >
          <span class="lrow__lead">1,0</span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('settings.format')}</span>
            <span class="lrow__meta d-block">{t('settings.later')}</span>
          </span>
          <Icon name="chevron" class="lrow__chev" />
        </button>
      </li>
    </ul>
  </div>
</section>

<section>
  <div class="section-title"><h2>{t('settings.security')}</h2></div>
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
            <span class="lrow__title d-block">{t('settings.change_password')}</span>
          </span>
          <Icon name="chevron" class="lrow__chev" />
        </button>
      </li>
      <li>
        <button
          class="lrow"
          type="button"
          aria-haspopup="dialog"
          onclick={() => (showingTokens = true)}
        >
          <span class="lrow__lead"><Icon name="server" /></span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('tokens.title')}</span>
            <span class="lrow__meta d-block">{t('settings.tokens_text')}</span>
          </span>
          <Icon name="chevron" class="lrow__chev" />
        </button>
      </li>
      <li>
        <button
          class="lrow"
          type="button"
          aria-haspopup="dialog"
          onclick={() => openLater('settings.devices')}
        >
          <span class="lrow__lead"><Icon name="lock" /></span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('settings.devices')}</span>
            <span class="lrow__meta d-block">{t('settings.later')}</span>
          </span>
          <Icon name="chevron" class="lrow__chev" />
        </button>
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
          <button
            class="lrow"
            type="button"
            aria-haspopup="dialog"
            onclick={() => openLater('settings.users')}
          >
            <span class="lrow__lead"><Icon name="users" /></span>
            <span class="lrow__body">
              <span class="lrow__title d-block">{t('settings.users')}</span>
              <span class="lrow__meta d-block">{t('settings.users_text')}</span>
            </span>
            <Icon name="chevron" class="lrow__chev" />
          </button>
        </li>
        <li>
          <button
            class="lrow"
            type="button"
            aria-haspopup="dialog"
            onclick={() => (showingOpenBanking = true)}
          >
            <span class="lrow__lead"><Icon name="server" /></span>
            <span class="lrow__body">
              <span class="lrow__title d-block">{t('settings.open_banking')}</span>
              {#if configured !== undefined}
                <span class="lrow__meta d-block">
                  {t(configured ? 'settings.open_banking_set' : 'settings.open_banking_text')}
                </span>
              {/if}
            </span>
            {#if configured === false}
              <span class="chip chip--warn">{t('settings.to_do')}</span>
            {/if}
            <Icon name="chevron" class="lrow__chev" />
          </button>
        </li>
        <li>
          <div class="lrow">
            <span class="lrow__lead"><Icon name="info" /></span>
            <span class="lrow__body">
              <span class="lrow__title d-block">{t('settings.version', { version })}</span>
              <span class="lrow__meta d-block">{server}</span>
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

<ChangePassword bind:open={changingPassword} {api} {me} />
<AccessTokens bind:open={showingTokens} {api} />

<Sheet bind:open={choosingLanguage} id="language" title={t('settings.language')}>
  <div class="card card--flush">
    <ul class="list" role="radiogroup" aria-label={t('settings.language')}>
      {#each LOCALES as option (option.code)}
        <li>
          <label class="lrow">
            <span class="lrow__body">
              <span class="lrow__title d-block" lang={option.code}>{option.name}</span>
            </span>
            <input
              type="radio"
              name="language"
              value={option.code}
              checked={locale() === option.code}
              onchange={() => choose(option.code)}
            />
          </label>
        </li>
      {/each}
    </ul>
  </div>
</Sheet>

<Sheet bind:open={showingOpenBanking} id="open-banking" title={t('settings.open_banking')}>
  <div class="stack">
    <p>{t(configured ? 'open_banking.set' : 'open_banking.why')}</p>
    {#if !configured}
      <ol class="stack">
        <li>
          {t('open_banking.register')}
          <code style="overflow-wrap: anywhere">https://{server}/api/connections/callback</code>
        </li>
        <li>{t('open_banking.files')}</li>
        <li>{t('open_banking.restart')}</li>
      </ol>
    {/if}
    <p class="small muted">{t('open_banking.restricted')}</p>
    <p class="small muted">
      <a
        href="https://github.com/jacksonsieben/rahvo#connect-banks"
        target="_blank"
        rel="noreferrer"
      >
        {t('open_banking.guide')}
      </a>
    </p>
  </div>
</Sheet>

<Sheet bind:open={showingLater} id="later" title={t(later)}>
  <div class="banner" role="status">
    <Icon name="info" />
    <div>{t('settings.later_text')}</div>
  </div>
</Sheet>

<!--
  The signed-in frame: the navigation (a bottom bar on a phone, a rail on a
  tablet, a sidebar on a desktop) and the top bar with the place's title.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { Me } from '../api/client';
  import type { MessageKey } from '../i18n/index.svelte';
  import { t } from '../i18n/index.svelte';
  import { navigate, pathOf, type Place } from '../router.svelte';
  import type { DmIcon } from '../dm';
  import DmText from './DmText.svelte';
  import Icon from './Icon.svelte';
  import Logo from './Logo.svelte';

  let { me, place, title, children }: { me: Me; place: Place; title: string; children: Snippet } =
    $props();

  const PLACES: { id: Place; label: MessageKey; icon: DmIcon }[] = [
    { id: 'month', label: 'nav.month', icon: 'month' },
    { id: 'transactions', label: 'nav.transactions', icon: 'txs' },
    { id: 'review', label: 'nav.review', icon: 'review' },
    { id: 'accounts', label: 'nav.accounts', icon: 'accounts' },
    { id: 'settings', label: 'nav.settings', icon: 'settings' },
  ];
</script>

<div class="app">
  <nav class="nav" aria-label={t('nav.main')}>
    <a class="nav__logo" href="/" aria-label={t('nav.home')} onclick={(e) => navigate(e, '/')}>
      <Logo />
    </a>
    {#each PLACES as p (p.id)}
      {#if p.id === 'settings'}<span class="nav__spacer"></span>{/if}
      <a
        class="nav__item nav__item--{p.id}"
        href={pathOf(p.id)}
        aria-current={place === p.id ? 'page' : undefined}
        onclick={(e) => navigate(e, pathOf(p.id))}
      >
        <span class="nav__icon"><Icon name={p.icon} /></span>
        <span>{t(p.label)}</span>
      </a>
    {/each}
    <div class="nav__user">
      <span class="avatar" aria-hidden="true">{me.initials}</span>
      <span class="grow">
        <b>{me.name}</b>
        {#if me.is_admin}<br /><span class="muted">{t('nav.admin')}</span>{/if}
      </span>
    </div>
  </nav>

  <div class="app__main">
    <header class="topbar">
      {#if place === 'settings'}
        <a
          class="icon-btn only-phone"
          href="/"
          aria-label={t('nav.back')}
          onclick={(e) => navigate(e, '/')}
        >
          <Icon name="back" />
        </a>
      {/if}
      <h1 class="topbar__title"><DmText text={title} /></h1>
      {#if place !== 'settings'}
        <a
          class="icon-btn topbar__settings"
          href="/settings"
          aria-label={t('nav.settings')}
          onclick={(e) => navigate(e, '/settings')}
        >
          <Icon name="settings" />
        </a>
      {/if}
    </header>

    <main class="content stack-lg">
      {@render children()}
    </main>
  </div>
</div>

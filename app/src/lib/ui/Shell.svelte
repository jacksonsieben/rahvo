<!--
  The signed-in frame: the navigation (a bottom bar on a phone, a rail on a
  tablet, a sidebar on a desktop) and the top bar with the place's title. The
  user's avatar (in the top bar below 1100 px, at the foot of the sidebar from
  there) opens the account menu.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { Me } from '../api/client';
  import type { MessageKey } from '../i18n/index.svelte';
  import { t, tn } from '../i18n/index.svelte';
  import { currentAccount, navigate, pathOf, type Path, type Place } from '../router.svelte';
  import type { DmIcon } from '../dm';
  import AccountMenu from './AccountMenu.svelte';
  import DmText from './DmText.svelte';
  import Icon from './Icon.svelte';
  import Logo from './Logo.svelte';
  import type { StrokeIcon } from './strokes';

  let {
    me,
    place,
    questions = 0,
    title,
    actions,
    onSignOut,
    children,
  }: {
    me: Me;
    place: Place;
    /** How many wait in Review. */
    questions?: number;
    title: string;
    /** Buttons beside the title. */
    actions?: Snippet | undefined;
    onSignOut: () => Promise<void>;
    children: Snippet;
  } = $props();

  let menu = $state(false);

  /** The places reached from another one, which stays marked. */
  const PART_OF: Partial<Record<Place, Place>> = {
    categories: 'settings',
    'category-rules': 'settings',
    unplanned: 'month',
    card: 'accounts',
    'meal-card': 'accounts',
    investment: 'accounts',
    dividends: 'accounts',
  };
  /** The one of the navigation this place is under. */
  const under = $derived(PART_OF[place] ?? place);

  /** Where the back button of a place under another leads. */
  const back = $derived.by((): { to: Path; label: MessageKey } | null => {
    if (place === 'plan' || place === 'unplanned') return { to: '/', label: 'plan.back' };
    if (place === 'categories' || place === 'category-rules')
      return { to: '/settings', label: 'categories.back' };
    if (place === 'card') return { to: '/accounts', label: 'cards.back' };
    if (place === 'investment' || place === 'meal-card')
      return { to: '/accounts', label: 'invest.back_accounts' };
    if (place === 'dividends')
      return { to: `/accounts/${currentAccount()}`, label: 'invest.back_account' };
    return null;
  });

  const PLACES: { id: Place; label: MessageKey; icon: DmIcon | StrokeIcon }[] = [
    { id: 'month', label: 'nav.month', icon: 'month' },
    { id: 'analytics', label: 'nav.analytics', icon: 'analytics' },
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
        aria-current={under === p.id ? 'page' : undefined}
        onclick={(e) => navigate(e, pathOf(p.id))}
      >
        {#if p.id === 'review' && questions > 0}
          <span class="nav__icon">
            <Icon name={p.icon} /><span class="badge" aria-hidden="true">{questions}</span>
          </span>
          <span>{t(p.label)}<span class="sr-only">, {tn('review.count', questions)}</span></span>
          <span class="badge nav__count" aria-hidden="true">{questions}</span>
        {:else}
          <span class="nav__icon"><Icon name={p.icon} /></span>
          <span>{t(p.label)}</span>
        {/if}
      </a>
    {/each}
    <button
      class="nav__user"
      type="button"
      aria-haspopup="dialog"
      aria-label={t('account.menu', { name: me.name })}
      onclick={() => (menu = true)}
    >
      <span class="avatar" aria-hidden="true">{me.initials}</span>
      <span class="grow">
        <b>{me.name}</b>
        {#if me.is_admin}<br /><span class="muted">{t('nav.admin')}</span>{/if}
      </span>
    </button>
  </nav>

  <div class="app__main">
    <header class="topbar">
      {#if place === 'settings' || place === 'account'}
        <a
          class="icon-btn only-phone"
          href="/"
          aria-label={t('nav.back')}
          onclick={(e) => navigate(e, '/')}
        >
          <Icon name="back" />
        </a>
      {/if}
      {#if back}
        {@const { to, label } = back}
        <a
          class="icon-btn en-back"
          href={to}
          aria-label={t(label)}
          onclick={(e) => navigate(e, to)}
        >
          <Icon name="back" />
        </a>
      {/if}
      <h1 class="topbar__title" class:topbar__title--long={title.length > 18}>
        <DmText text={title} />
        {#if title.length > 18}<span class="topbar__words" aria-hidden="true">{title}</span>{/if}
      </h1>
      {@render actions?.()}
      <a
        class="icon-btn only-phone topbar__review"
        href="/review"
        aria-current={place === 'review' ? 'page' : undefined}
        onclick={(e) => navigate(e, '/review')}
      >
        <Icon name="review" />
        <span class="sr-only">
          {t('nav.review')}{questions > 0 ? `, ${tn('review.count', questions)}` : ''}
        </span>
        {#if questions > 0}<span class="badge" aria-hidden="true">{questions}</span>{/if}
      </a>
      <button
        class="topbar__account"
        type="button"
        aria-haspopup="dialog"
        aria-label={t('account.menu', { name: me.name })}
        onclick={() => (menu = true)}
      >
        <span class="avatar" aria-hidden="true">{me.initials}</span>
      </button>
    </header>

    <main class="content stack-lg">
      {@render children()}
    </main>
  </div>
</div>

<AccountMenu bind:open={menu} {me} {onSignOut} />

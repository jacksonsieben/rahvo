<!-- The categories of a kind to choose from, with a search. -->
<script lang="ts">
  import type { Category, CategoryKind } from '../../lib/api/client';
  import { markOf, treeOf } from '../../lib/categories';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { navigate } from '../../lib/router.svelte';
  import Icon from '../../lib/ui/Icon.svelte';
  import Svg from '../../lib/ui/Svg.svelte';

  let {
    desk,
    kind,
    current,
    onPick,
  }: {
    desk: Desk;
    kind: CategoryKind;
    /** The one there is, null for none; left out when several are categorised. */
    current?: string | null;
    onPick: (category: string | null) => void;
  } = $props();

  let query = $state('');

  const branches = $derived.by(() => {
    const wanted = query.trim().toLowerCase();
    const hit = ({ name }: Category) => name.toLowerCase().includes(wanted);
    return treeOf(desk.categories, kind)
      .map(({ parent, children }) => ({
        parent,
        inside: children.length > 0,
        // The parent's name finds all it has.
        children: hit(parent) ? children : children.filter(hit),
      }))
      .filter(({ parent, children }) => hit(parent) || children.length > 0);
  });
</script>

{#snippet row(category: Category, child: boolean, inside = false)}
  <li>
    <button
      type="button"
      class="lrow en-row ca-pick"
      class:ca-pick--child={child}
      aria-current={current === category.id ? 'true' : undefined}
      disabled={desk.busy}
      onclick={() => onPick(category.id)}
    >
      <span class="lrow__lead"><Svg svg={markOf(category, 14)} /></span>
      <span class="lrow__body">
        <span class="lrow__title d-block">{category.name}</span>
        {#if inside}<span class="lrow__meta d-block">{t('category.or_child')}</span>{/if}
      </span>
      {#if current === category.id}
        <span class="lrow__trail" aria-hidden="true">✓</span>
      {/if}
    </button>
  </li>
{/snippet}

<div class="field__control">
  <input
    class="input en-search"
    type="search"
    placeholder={t('category.find')}
    aria-label={t('category.find')}
    bind:value={query}
  />
  <span class="icon-btn" style="left: 0; right: auto; pointer-events: none">
    <Icon name="search" />
  </span>
</div>
<p class="field__hint">
  {t(kind === 'income' ? 'category.only_income' : 'category.only_expense')}
</p>
<div class="card card--flush ca-picklist">
  <ul class="list" aria-label={t('categories.title')}>
    {#each branches as { parent, children, inside } (parent.id)}
      {@render row(parent, false, inside)}
      {#each children as child (child.id)}{@render row(child, true)}{/each}
    {/each}
    {#if !query.trim()}
      <li>
        <button
          type="button"
          class="lrow en-row ca-pick ca-pick--none"
          aria-current={current === null ? 'true' : undefined}
          disabled={desk.busy}
          onclick={() => onPick(null)}
        >
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('category.none')}</span>
            <span class="lrow__meta d-block">{t('category.none_text')}</span>
          </span>
        </button>
      </li>
    {/if}
  </ul>
  {#if branches.length === 0}
    <p class="en-foot ca-nothing" role="status">{t('category.no_match')}</p>
  {/if}
</div>
<p class="field__hint">{t('category.one_each')}</p>
<p class="en-foot">
  <a href="/categories" onclick={(e) => navigate(e, '/categories')}>{t('category.manage')}</a>
</p>

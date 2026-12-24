<!--
  The categories, by kind: Rahvo's and the person's own together, with how much
  each has and what it amounts to this month. Reached from Settings.
-->
<script lang="ts">
  import type { Api, Category, CategoryKind } from '../lib/api/client';
  import { countOf, isOffered, markOf, totalOf, treeOf } from '../lib/categories';
  import type { Desk, Mode } from '../lib/entry/desk.svelte';
  import { versionOf } from '../lib/entry/draft';
  import { locale, t, tn } from '../lib/i18n/index.svelte';
  import { amount } from '../lib/month/text';
  import Icon from '../lib/ui/Icon.svelte';
  import Svg from '../lib/ui/Svg.svelte';
  import Tabs from './categories/Tabs.svelte';
  import Choice from './entry/Choice.svelte';
  import Failed from './entry/Failed.svelte';
  import Panel from './entry/Panel.svelte';

  let {
    api,
    desk,
    onRetry,
    onSee,
  }: {
    api: Api;
    desk: Desk;
    onRetry: () => void;
    /** Shows the transactions of a category. */
    onSee: (category: string) => void;
  } = $props();

  const MODES: Mode[] = [
    'new-category',
    'edit-category',
    'merge-category',
    'archive-category',
    'delete-category',
  ];

  let kind = $state<CategoryKind>('expense');
  let showing = $state(false);

  const branches = $derived(treeOf(desk.categories, kind));
  const away = $derived(desk.categories.filter((one) => one.kind === kind && !isOffered(one)));

  function about(category: Category): string {
    const item = desk.items.find(({ id }) => id === category.plan_item_id);
    const count = countOf(desk.categories, category.id);
    return [
      count > 0 || category.rules > 0 ? tn('categories.count', count) : t('categories.not_used'),
      category.rules > 0 &&
        tn(isOffered(category) ? 'categories.rules' : 'categories.still_sets', category.rules),
      item && versionOf(item, desk.start)?.name,
    ]
      .filter(Boolean)
      .join(' · ');
  }

  function month(category: Category): string {
    const total = totalOf(desk.open, desk.categories, category.id);
    if (total === 0) return '';
    return amount(kind === 'expense' ? 0 - total : total, desk.currency, { sign: true });
  }

  function tag(category: Category) {
    if (category.merged_into) return 'categories.merged_tag';
    return category.archived_at ? 'categories.archived_tag' : 'categories.hidden_tag';
  }
</script>

{#snippet idle()}
  <p class="small muted">{t('categories.choose')}</p>
{/snippet}

{#snippet row(category: Category, child: boolean)}
  {@const total = month(category)}
  <li>
    <button
      type="button"
      class="lrow en-row"
      class:ca-child={child}
      data-row={category.id}
      aria-current={desk.id === category.id ? 'true' : undefined}
      onclick={() => desk.show('edit-category', category.id)}
    >
      <span class="lrow__lead"><Svg svg={markOf(category, child ? 12 : 16)} /></span>
      <span class="lrow__body">
        <span class="lrow__title d-block">
          {category.name}
          {#if !category.built_in}<span class="ca-tag">{t('categories.own_tag')}</span>{/if}
        </span>
        <span class="lrow__meta d-block">{about(category)}</span>
      </span>
      {#if total}<span class="lrow__trail"><span class="amount">{total}</span></span>{/if}
    </button>
  </li>
{/snippet}

{#if desk.error}<Failed error={desk.error} {onRetry} />{/if}

{#if desk.loaded}
  <div class="mo stack-lg en-screen">
    <p class="topbar__sub mo-sub">{t('categories.sub').toLocaleUpperCase(locale())}</p>

    <div class="stack-lg">
      <Tabs at="/categories" />
      <Choice
        name="categories-kind"
        label={t('categories.kind')}
        value={kind}
        options={[
          { value: 'expense', label: t('categories.kind_expense') },
          { value: 'income', label: t('categories.kind_income') },
        ]}
        onChange={(next) => (kind = next)}
      />
      <section>
        <div class="section-title">
          <h2>{t(kind === 'expense' ? 'categories.goes' : 'categories.comes')}</h2>
          <span class="small muted">{t('categories.this_month')}</span>
        </div>
        <div class="card card--flush">
          <ul class="list">
            {#each branches as { parent, children } (parent.id)}
              {@render row(parent, false)}
              {#each children as child (child.id)}{@render row(child, true)}{/each}
            {/each}
            <li>
              <button type="button" class="lrow en-row" onclick={() => desk.addCategory(kind)}>
                <span class="lrow__lead"><Icon name="plus" /></span>
                <span class="lrow__body">
                  <span class="lrow__title d-block">{t('categories.add')}</span>
                  <span class="lrow__meta d-block">
                    {t(kind === 'expense' ? 'categories.like_expense' : 'categories.like_income')}
                  </span>
                </span>
              </button>
            </li>
          </ul>
        </div>
      </section>

      {#if away.length > 0}
        <section>
          <button
            class="mo-act"
            type="button"
            aria-expanded={showing}
            onclick={() => (showing = !showing)}
          >
            {showing
              ? t('categories.hide_away')
              : t('categories.show_away', { count: away.length })}
          </button>
          {#if showing}
            <div class="card card--flush ca-away">
              <ul class="list" aria-label={t('categories.away')}>
                {#each away as category (category.id)}
                  <li>
                    <button
                      type="button"
                      class="lrow en-row en-off"
                      data-row={category.id}
                      aria-current={desk.id === category.id ? 'true' : undefined}
                      onclick={() => desk.show('edit-category', category.id)}
                    >
                      <span class="lrow__lead">
                        <Svg svg={markOf(category, 16, 'var(--ink-3)')} />
                      </span>
                      <span class="lrow__body">
                        <span class="lrow__title d-block">
                          {category.name}
                          <span class="chip chip--plain">{t(tag(category))}</span>
                        </span>
                        <span class="lrow__meta d-block">{about(category)}</span>
                      </span>
                    </button>
                  </li>
                {/each}
              </ul>
            </div>
          {/if}
        </section>
      {/if}
    </div>

    <Panel {api} {desk} modes={MODES} {idle} {onSee} />
  </div>
{:else if !desk.error}
  <p class="sr-only" role="status">{t('app.loading')}</p>
{/if}

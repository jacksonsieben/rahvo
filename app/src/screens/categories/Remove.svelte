<!--
  Before a category goes: archived when something uses it, deleted when nothing
  ever did.
-->
<script lang="ts">
  import type { Category } from '../../lib/api/client';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import Icon from '../../lib/ui/Icon.svelte';
  import Actions from '../entry/Actions.svelte';
  import Head from '../entry/Head.svelte';

  let { desk, category }: { desk: Desk; category: Category } = $props();

  const { name, transactions } = $derived(category);
  const archive = $derived(desk.mode === 'archive-category');
  const children = $derived(
    desk.categories.filter((one) => one.parent === category.id && one.archived_at === null),
  );
</script>

{#snippet keep()}
  <button
    class="btn btn--secondary"
    type="button"
    onclick={() => desk.show('edit-category', category.id)}
  >
    {t('entry.keep')}
  </button>
{/snippet}

<div class="en-form">
  <Head
    {desk}
    over={t(archive ? 'categories.archive' : 'entry.delete')}
    title={t(archive ? 'categories.archive_ask' : 'categories.delete_ask', { name })}
  />
  {#if archive}
    <ul class="ca-list">
      <li>{t('categories.archive_leaves')}</li>
      {#if children.length > 0}
        <li>
          {t('categories.archive_children', { names: children.map((one) => one.name).join(', ') })}
        </li>
      {/if}
      {#if transactions > 0}<li>{tn('categories.archive_keep', transactions)}</li>{/if}
      <li>{t('categories.archive_back')}</li>
    </ul>
    <div class="banner banner--warn">
      <Icon name="info" />
      <span>
        {transactions > 0
          ? tn('categories.archive_why', transactions)
          : t('categories.archive_why_used')}
      </span>
    </div>
    <Actions {desk}>
      <button class="btn" type="button" onclick={() => desk.putAway(true)}>
        {t('categories.archive')}
      </button>
      <div class="en-acts__row">
        {@render keep()}
        <button
          class="btn btn--secondary"
          type="button"
          onclick={() => desk.show('merge-category', category.id)}
        >
          {t('categories.merge_instead')}
        </button>
      </div>
    </Actions>
  {:else}
    <p class="small muted">{t('categories.delete_text')}</p>
    <Actions {desk}>
      <div class="en-acts__row">
        {@render keep()}
        <button class="btn btn--danger" type="button" onclick={() => desk.deleteCategory()}>
          {t('entry.delete')}
        </button>
      </div>
    </Actions>
  {/if}
</div>

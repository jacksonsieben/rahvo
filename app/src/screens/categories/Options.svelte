<!--
  The categories of a kind as the options of a select: the ones with children
  are groups, whose first option is the parent itself.
-->
<script lang="ts">
  import type { Category, CategoryKind } from '../../lib/api/client';
  import { treeOf } from '../../lib/categories';
  import { t } from '../../lib/i18n/index.svelte';

  let {
    categories,
    kind,
    current = null,
    without = () => false,
  }: {
    categories: readonly Category[];
    kind: CategoryKind;
    /** The one chosen, which stays a choice after it left the pickers. */
    current?: string | null;
    /** The ones to leave out. */
    without?: (id: string) => boolean;
  } = $props();

  const branches = $derived(
    treeOf(categories, kind)
      .map(({ parent, children }) => ({
        parent,
        children: children.filter(({ id }) => !without(id)),
      }))
      .filter(({ parent, children }) => !without(parent.id) || children.length > 0),
  );
  const gone = $derived(
    categories.find(
      ({ id }) =>
        id === current &&
        !branches.some(({ parent, children }) =>
          [parent, ...children].some((one) => one.id === id),
        ),
    ),
  );
</script>

{#if gone}<option value={gone.id}>{gone.name}</option>{/if}
{#each branches as { parent, children } (parent.id)}
  {#if children.length > 0}
    <optgroup label={parent.name}>
      {#if !without(parent.id)}
        <option value={parent.id}>{t('category.other', { name: parent.name })}</option>
      {/if}
      {#each children as child (child.id)}
        <option value={child.id}>{child.name}</option>
      {/each}
    </optgroup>
  {:else}
    <option value={parent.id}>{parent.name}</option>
  {/if}
{/each}

<!-- A category as a chip: its mark and name. Without one, "Uncategorised". -->
<script lang="ts">
  import type { Category } from '../../lib/api/client';
  import { markOf, noneMark } from '../../lib/categories';
  import { t } from '../../lib/i18n/index.svelte';
  import Svg from '../../lib/ui/Svg.svelte';

  let {
    category,
    off = false,
    ask = false,
    tag = '',
  }: {
    category: Category | undefined;
    /** Kept, but it doesn't count or can't be chosen any more. */
    off?: boolean;
    /** Only suggested: "Groceries?" */
    ask?: boolean;
    /** What set it, when it wasn't the person. */
    tag?: string;
  } = $props();
</script>

{#if category}
  <span class="ca-chip" class:ca-chip--off={off} class:ca-chip--ask={ask}>
    <Svg svg={markOf(category, 10)} />
    <span>{ask ? t('category.maybe', { name: category.name }) : category.name}</span>
    {#if tag}<i>{tag}</i>{/if}
    {#if category.archived_at && !off}<i>{t('categories.archived_tag')}</i>{/if}
  </span>
{:else}
  <span class="ca-chip ca-chip--none" role="img" aria-label={t('category.none')}>
    <Svg svg={noneMark(12)} />
    <span>{t('category.none')}</span>
  </span>
{/if}

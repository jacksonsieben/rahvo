<!-- The two halves of categories in Settings: what there is, and what sets it. -->
<script lang="ts">
  import { t } from '../../lib/i18n/index.svelte';
  import { navigate } from '../../lib/router.svelte';

  let { at }: { at: '/categories' | '/category-rules' } = $props();

  const TABS = [
    { path: '/categories', label: 'categories.title' },
    { path: '/category-rules', label: 'crules.title' },
  ] as const;
</script>

<nav class="ca-tabs" aria-label={t('crules.tabs')}>
  {#each TABS as { path, label } (path)}
    <a
      href={path}
      aria-current={path === at ? 'page' : undefined}
      onclick={(e) => navigate(e, path)}
    >
      {t(label)}
    </a>
  {/each}
</nav>

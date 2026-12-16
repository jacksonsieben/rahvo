<script lang="ts">
  import { t } from '../lib/i18n/index.svelte';
  import EmptyState from '../lib/ui/EmptyState.svelte';
</script>

<section class="card lattice">
  <EmptyState art="pair" title={t('review.empty_title')} text={t('review.empty_text')} />
</section>

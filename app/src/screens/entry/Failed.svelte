<!-- The screen could not be loaded: why, and a way to try again. -->
<script lang="ts">
  import { errorText } from '../../lib/errors';
  import { t } from '../../lib/i18n/index.svelte';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';

  let { error, onRetry }: { error: unknown; onRetry: () => void } = $props();
</script>

<div class="stack-sm">
  <ErrorBanner message={errorText(error)} />
  <button class="btn btn--secondary" type="button" onclick={onRetry}>{t('app.retry')}</button>
</div>

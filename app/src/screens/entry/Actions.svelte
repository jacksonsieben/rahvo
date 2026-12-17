<!-- The buttons of a panel, always in reach; or the question before leaving. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t } from '../../lib/i18n/index.svelte';

  let { desk, children }: { desk: Desk; children: Snippet } = $props();
</script>

<div class="en-acts" aria-busy={desk.busy}>
  {#if desk.leaving}
    <p class="small" role="alert">{t('entry.leave_ask')}</p>
    <div class="en-acts__row">
      <button class="btn btn--secondary" type="button" onclick={() => (desk.leaving = false)}>
        {t('entry.stay')}
      </button>
      <button class="btn btn--danger" type="button" onclick={() => desk.shut()}>
        {t('entry.discard')}
      </button>
    </div>
  {:else}
    {@render children()}
  {/if}
</div>

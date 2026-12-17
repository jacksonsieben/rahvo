<!-- What was just done, with the way back. -->
<script lang="ts">
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t } from '../../lib/i18n/index.svelte';

  let { desk }: { desk: Desk } = $props();
</script>

<!-- Always there, so that it is read out when it fills. -->
<div class="en-toast" role="status">
  {#if desk.toast}
    {@const { text, undo } = desk.toast}
    <span>{text}</span>
    {#if undo}
      <button class="mo-act" type="button" onclick={undo}>{t('entry.undo')}</button>
    {/if}
  {/if}
</div>

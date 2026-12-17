<!-- The top of a panel: what it is, ✕, and why the last try failed. -->
<script lang="ts">
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { mark } from '../../lib/month/cascade';
  import Svg from '../../lib/ui/Svg.svelte';

  let { desk, over, title }: { desk: Desk; over: string; title: string } = $props();
</script>

<div class="en-head">
  <div>
    <p class="overline">{over}</p>
    <h2 id="entry-title">{title}</h2>
  </div>
  <button
    class="icon-btn"
    type="button"
    data-close
    aria-label={t('sheet.close')}
    onclick={() => desk.leave()}
  >
    ✕
  </button>
</div>
{#if desk.failed}
  <div class="banner banner--bad" role="alert">
    <Svg svg={mark('diamond')} />
    <span><b>{t('entry.not_saved')}</b> {desk.failed}</span>
  </div>
{/if}

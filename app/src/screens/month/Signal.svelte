<!-- One thing the month points out, with what to do about it. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { Shape } from '../../lib/dm';
  import { t } from '../../lib/i18n/index.svelte';
  import { mark } from '../../lib/month/cascade';
  import Svg from '../../lib/ui/Svg.svelte';

  let {
    title,
    text,
    warn = true,
    shape,
    actions,
    onClose,
  }: {
    title: string;
    text: string;
    warn?: boolean;
    shape?: Shape;
    actions: Snippet;
    /** For one that is said once: closes it. */
    onClose?: () => void;
  } = $props();
</script>

<div class="banner mo-signal" class:banner--warn={warn} role="status">
  <span class="mo-signal__mark" aria-hidden="true">
    <Svg svg={mark(shape ?? (warn ? 'half' : 'circle'))} />
  </span>
  <div class="grow">
    <b>{title}</b>
    {text}
    <div class="mo-signal__acts">{@render actions()}</div>
  </div>
  {#if onClose}
    <button class="icon-btn" type="button" aria-label={t('sheet.close')} onclick={onClose}>
      ✕
    </button>
  {/if}
</div>

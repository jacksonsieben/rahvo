<!-- One thing the month points out, with what to do about it. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { mark } from '../../lib/month/cascade';
  import Svg from '../../lib/ui/Svg.svelte';

  let {
    title,
    text,
    warn = true,
    actions,
  }: { title: string; text: string; warn?: boolean; actions: Snippet } = $props();
</script>

<div class="banner mo-signal" class:banner--warn={warn} role="status">
  <span class="mo-signal__mark" aria-hidden="true">
    <Svg svg={mark(warn ? 'half' : 'circle')} />
  </span>
  <div class="grow">
    <b>{title}</b>
    {text}
    <div class="mo-signal__acts">{@render actions()}</div>
  </div>
</div>

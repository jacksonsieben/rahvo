<!-- The logo: the waves on a dark tile, then RAHVO in the matrix. -->
<script lang="ts">
  import { logoMark, text } from '../dm';
  import Svg from './Svg.svelte';

  let { big = false }: { big?: boolean } = $props();

  const size = $derived(big ? 48 : 32);
</script>

<span class="logo" class:logo--lg={big} role="img" aria-label="Rahvo">
  <span
    class="lg-chosen"
    style:width="{size}px"
    style:height="{size}px"
    style:padding="{Math.round(size * 0.16)}px"
    style:border-radius="{Math.round(size * 0.24)}px"
  >
    <span class="lg-chosen__in"><Svg svg={logoMark()} /></span>
  </span>
  <span class="logo__word logo__word--dm">
    <Svg svg={text('RAHVO', { shape: 'perglyph', height: big ? '36px' : '20px' })} />
  </span>
</span>

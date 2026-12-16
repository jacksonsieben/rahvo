<!--
  Words drawn in the matrix, one shape per letter, as the titles are. Readers
  get the real words (or `label`, a longer form); the drawing is hidden from them.
-->
<script lang="ts">
  import { text as draw, TITLE_SHAPES } from '../dm';
  import Svg from './Svg.svelte';

  let {
    text,
    label = text,
    height = '1em',
  }: { text: string; label?: string; height?: string } = $props();
</script>

<span class="sr-only">{label}</span><Svg
  svg={draw(text, { shape: 'perglyph', glyphShapes: TITLE_SHAPES, height })}
/>

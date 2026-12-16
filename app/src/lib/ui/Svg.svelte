<!--
  An SVG drawn by lib/dm.ts or lib/ui/strokes.ts. Only ever markup that Rahvo
  builds from its own glyph and icon tables: never text from a user or the API.
-->
<script lang="ts">
  let { svg }: { svg: string } = $props();
</script>

<!-- eslint-disable-next-line svelte/no-at-html-tags -- markup built by Rahvo, see above -->
{@html svg}

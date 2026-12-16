<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { ArtName } from '../dm';
  import Art from './Art.svelte';

  let {
    art,
    title,
    text,
    actions,
  }: { art: ArtName; title: string; text: string; actions?: Snippet } = $props();
</script>

<div class="empty">
  <Art name={art} />
  <h2>{title}</h2>
  <p>{text}</p>
  {#if actions}<div class="empty__actions">{@render actions()}</div>{/if}
</div>

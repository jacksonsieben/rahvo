<script lang="ts">
  import { art, type ArtName } from '../dm';
  import Svg from './Svg.svelte';

  let { name }: { name: ArtName } = $props();
</script>

<div class="empty__art"><Svg svg={art(name)} /></div>

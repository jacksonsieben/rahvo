<!-- An icon: the dot-matrix one when there is one, otherwise a line icon. -->
<script lang="ts">
  import { icon, isDmIcon, type DmIcon } from '../dm';
  import { strokeIcon, type StrokeIcon } from './strokes';
  import Svg from './Svg.svelte';

  let { name, class: cls = '' }: { name: DmIcon | StrokeIcon; class?: string } = $props();

  const svg = $derived(
    isDmIcon(name)
      ? icon(name, { height: '18px', tint: true, className: cls ? `dm-icon ${cls}` : 'dm-icon' })
      : strokeIcon(name, cls),
  );
</script>

<Svg {svg} />

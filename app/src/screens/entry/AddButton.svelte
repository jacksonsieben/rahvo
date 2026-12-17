<!-- "+" beside the title: a button with words from 720 px. -->
<script lang="ts">
  import Icon from '../../lib/ui/Icon.svelte';

  let { label, onclick }: { label: string; onclick: () => void } = $props();
</script>

<span class="en-add">
  <button class="icon-btn" type="button" aria-label={label} {onclick}><Icon name="plus" /></button>
  <button class="btn" type="button" {onclick}>{label}</button>
</span>

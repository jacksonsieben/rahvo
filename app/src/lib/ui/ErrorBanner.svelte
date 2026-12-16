<script lang="ts">
  import Icon from './Icon.svelte';

  let { message }: { message: string } = $props();
</script>

<div class="banner banner--bad" role="alert">
  <Icon name="info" />
  <div>{message}</div>
</div>

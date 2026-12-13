<script lang="ts">
  import { onMount } from 'svelte';
  import { getHealth, type Health } from './lib/api/client';

  type State =
    { kind: 'loading' } | { kind: 'ok'; health: Health } | { kind: 'error'; message: string };

  let { check = getHealth }: { check?: () => Promise<Health> } = $props();

  let health: State = $state({ kind: 'loading' });

  async function refresh() {
    health = { kind: 'loading' };
    try {
      health = { kind: 'ok', health: await check() };
    } catch (error) {
      health = { kind: 'error', message: error instanceof Error ? error.message : String(error) };
    }
  }

  onMount(() => {
    refresh();
  });
</script>

<main>
  <h1>Rahvo</h1>
  <p data-testid="api-status" data-state={health.kind}>
    {#if health.kind === 'loading'}
      API: a verificar…
    {:else if health.kind === 'ok'}
      API: {health.health.status}
    {:else}
      API indisponível ({health.message})
    {/if}
  </p>
  <button type="button" onclick={refresh} disabled={health.kind === 'loading'}>
    Verificar de novo
  </button>
</main>

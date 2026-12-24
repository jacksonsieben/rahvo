<!--
  Removing a connection (spec 02): the access ends and the data stays. Deleting
  the data is another step, offered only once the connection is removed.
-->
<script lang="ts">
  import type { Connection } from '../../lib/api/client';
  import { t } from '../../lib/i18n/index.svelte';

  let {
    connection,
    busy,
    onRemove,
    onDelete,
  }: {
    connection: Connection;
    busy: boolean;
    onRemove: () => void;
    onDelete: () => void;
  } = $props();

  let asking = $state(false);
  const step = $derived(connection.removed ? 'delete' : 'remove');

  function confirm() {
    asking = false;
    if (connection.removed) onDelete();
    else onRemove();
  }
</script>

<section class="stack-sm">
  {#if asking}
    <p role="alert">{t(`consent.${step}_ask`, { bank: connection.institution })}</p>
    <div class="en-acts__row">
      <button
        class="btn btn--secondary"
        type="button"
        disabled={busy}
        onclick={() => (asking = false)}
      >
        {t('entry.back')}
      </button>
      <button class="btn btn--danger" type="button" disabled={busy} onclick={confirm}>
        {t(`consent.${step}_do`)}
      </button>
    </div>
  {:else}
    <button
      class="btn btn--danger btn--block"
      type="button"
      disabled={busy}
      onclick={() => (asking = true)}
    >
      {t(`consent.${step}`)}
    </button>
  {/if}
</section>

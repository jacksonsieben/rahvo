<!--
  The accesses about to end, or that ended (spec 02, "Warning"), on the month
  and on the accounts: each with a way to renew it, and to put it off for a day.
  It can't be dismissed for good.
-->
<script lang="ts">
  import type { Api } from '../../lib/api/client';
  import { isOver, openBank, warningText } from '../../lib/banks';
  import type { Connections } from '../../lib/connections.svelte';
  import { errorText } from '../../lib/errors';
  import { t } from '../../lib/i18n/index.svelte';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';
  import Icon from '../../lib/ui/Icon.svelte';

  let { api, connections }: { api: Api; connections: Connections } = $props();

  let busy = $state(false);
  let error = $state('');

  async function act(work: () => Promise<unknown>) {
    busy = true;
    error = '';
    try {
      await work();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  const renew = (id: string) => act(() => openBank(() => api.renewConnection(id)));
  const snooze = (id: string) =>
    act(() => api.snoozeConnection(id).then(() => connections.load(api)));
</script>

{#if connections.warnings.length > 0}
  <div class="mo-signals">
    {#each connections.warnings as connection (connection.id)}
      <div class="banner banner--{isOver(connection) ? 'bad' : 'warn'}" role="status">
        <Icon name="info" />
        <div class="grow">
          <b>{warningText(connection, new Date())}</b>
          {t(isOver(connection) ? 'consent.stopped_text' : 'consent.ends_text')}
          <div class="mo-signal__acts">
            <button
              class="mo-act"
              type="button"
              disabled={busy}
              onclick={() => renew(connection.id)}
            >
              {t('consent.renew')}
            </button>
            <button
              class="mo-act"
              type="button"
              disabled={busy}
              onclick={() => snooze(connection.id)}
            >
              {t('consent.snooze')}
            </button>
          </div>
        </div>
      </div>
    {/each}
    {#if error}<ErrorBanner message={error} />{/if}
  </div>
{/if}

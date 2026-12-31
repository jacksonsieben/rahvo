<!--
  The accesses about to end, or that ended (spec 02, "Warning"), on the month
  and on the accounts: each with a way to renew it, and to put it off for a day.
  It can't be dismissed for good. An Edenred login that fails for a day, or that
  must sign in again, is here too, and signs in again in place.
-->
<script lang="ts">
  import type { Api, Connection } from '../../lib/api/client';
  import { isOver, openBank, warningText } from '../../lib/banks';
  import type { Connections } from '../../lib/connections.svelte';
  import { errorText } from '../../lib/errors';
  import { t } from '../../lib/i18n/index.svelte';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';
  import Icon from '../../lib/ui/Icon.svelte';
  import EdenredForm from './EdenredForm.svelte';
  import EdenredNotice from './EdenredNotice.svelte';

  let {
    api,
    connections,
    onSignedIn,
  }: {
    api: Api;
    connections: Connections;
    /** An Edenred login works again; its sync runs at the server. */
    onSignedIn?: (connection: Connection) => void;
  } = $props();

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

  /** When the connections were last loaded. */
  const now = $derived.by(() => {
    void connections.list;
    return new Date();
  });
  /** The Edenred logins that need the person; the others have nothing to say here. */
  const meals = $derived(
    connections.list.filter(
      ({ provider, status }) => provider === 'edenred' && status !== 'active',
    ),
  );
  let signing = $state(false);
  let renews = $state.raw<Connection | null>(null);

  function signIn(connection: Connection) {
    renews = connection;
    signing = true;
  }

  async function signedIn() {
    await connections.load(api);
    if (renews) onSignedIn?.(renews);
  }

  const renew = (id: string) => act(() => openBank(() => api.renewConnection(id)));
  const snooze = (id: string) =>
    act(() => api.snoozeConnection(id).then(() => connections.load(api)));
</script>

{#if connections.warnings.length > 0 || meals.length > 0}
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
    {#each meals as connection (connection.id)}
      <EdenredNotice
        {api}
        {connection}
        {now}
        urgent
        onSignIn={signIn}
        onChanged={() => connections.load(api)}
      />
    {/each}
    {#if error}<ErrorBanner message={error} />{/if}
  </div>
{/if}
<EdenredForm bind:open={signing} {api} {renews} onDone={() => void signedIn()} />

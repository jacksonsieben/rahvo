<!--
  What an Edenred connection needs, or why it isn't read now: in maintenance
  (no colour, nothing to do), failing for a day, or waiting for a new sign-in.
  Says nothing while it is fine.
-->
<script lang="ts">
  import type { Api, Connection, SyncRun } from '../../lib/api/client';
  import { canSync } from '../../lib/banks';
  import { noticeOf } from '../../lib/edenred';
  import { errorText } from '../../lib/errors';
  import { t } from '../../lib/i18n/index.svelte';
  import { mark } from '../../lib/month/cascade';
  import { moment } from '../../lib/trading212';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';
  import Svg from '../../lib/ui/Svg.svelte';

  let {
    api,
    connection,
    now,
    runs = [],
    urgent = false,
    onSignIn,
    onChanged,
    onWhy,
  }: {
    api: Api;
    connection: Connection;
    now: Date;
    /** Its last syncs, where they are known. */
    runs?: readonly SyncRun[];
    /** Only what the person should act on: maintenance passes by itself. */
    urgent?: boolean;
    onSignIn: (connection: Connection) => void;
    /** After it was tried again. */
    onChanged: () => Promise<unknown>;
    /** Shows the last syncs. */
    onWhy?: () => void;
  } = $props();

  let busy = $state(false);
  let error = $state('');

  const notice = $derived.by(() => {
    const found = noticeOf(connection, now, runs);
    return found && (found.action || !urgent) ? found : null;
  });
  const ready = $derived(canSync(connection, now));

  async function retry() {
    busy = true;
    error = '';
    try {
      await api.sync(connection.id);
      await onChanged();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if notice}
  <div class="banner mo-signal {notice.tone && `banner--${notice.tone}`}" role="status">
    <span class="mo-signal__mark"><Svg svg={mark(notice.shape)} /></span>
    <div class="grow">
      <b>{notice.title}</b>
      {notice.text}
      {#if notice.action}
        <div class="mo-signal__acts">
          {#if notice.action === 'reauth'}
            <button class="mo-act" type="button" onclick={() => onSignIn(connection)}>
              {t('ed.do_renew')}
            </button>
          {:else}
            <button class="mo-act" type="button" disabled={busy || !ready} onclick={retry}>
              {t(busy ? 'ed.trying' : 'ed.try_now')}
            </button>
          {/if}
          {#if onWhy}
            <button class="mo-act" type="button" onclick={onWhy}>{t('ed.what_happened')}</button>
          {/if}
        </div>
        {#if notice.action === 'retry' && !ready && connection.sync_again_at}
          <div class="small">
            {t('t212.again_at', { time: moment(connection.sync_again_at, now) })}
          </div>
        {/if}
      {/if}
    </div>
  </div>
{/if}
{#if error}<ErrorBanner message={error} />{/if}

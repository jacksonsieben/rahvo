<!--
  One Trading 212 connection, just made or in its first sync: how far that is,
  whether the key still works, and what Rahvo reads. Once there is something to
  show, the account has a screen of its own.
-->
<script lang="ts">
  import type { Account, Api, Connection } from '../../lib/api/client';
  import { isoDay } from '../../lib/dates';
  import { TINT } from '../../lib/dm';
  import { t } from '../../lib/i18n/index.svelte';
  import { mark } from '../../lib/month/cascade';
  import { navigate } from '../../lib/router.svelte';
  import { failureText, warning } from '../../lib/trading212';
  import Icon from '../../lib/ui/Icon.svelte';
  import Sheet from '../../lib/ui/Sheet.svelte';
  import Svg from '../../lib/ui/Svg.svelte';
  import FirstSteps from './FirstSteps.svelte';
  import Trading212Connection from './Trading212Connection.svelte';

  let {
    open = $bindable(false),
    api,
    connection,
    account,
    fresh = false,
    onChanged,
    onReplace,
  }: {
    open?: boolean;
    api: Api;
    connection: Connection | null;
    account: Account | undefined;
    /** Just connected: the sheet says so. */
    fresh?: boolean;
    /** After a sync, or once the key is erased. */
    onChanged: () => Promise<unknown>;
    onReplace: (connection: Connection) => void;
  } = $props();

  const first = $derived(connection?.trading212?.first_sync ?? null);
  const warned = $derived(connection ? warning(connection, isoDay(new Date())) : null);
  const title = $derived(fresh ? t('t212.connected') : (account?.name ?? ''));
</script>

<Sheet bind:open id="trading212" reading {title}>
  {#if connection}
    {#if fresh}
      <div class="banner" role="status">
        <Svg svg={mark('circle', TINT.circle)} />
        <div><b>{t('t212.checked')}</b> {t('t212.checked_text')}</div>
      </div>
      <p class="small muted">{t('t212.orders_text')}</p>
    {/if}
    {#if warned}
      <div class="banner banner--{warned.tone}" role="note">
        <Icon name="info" />
        <div class="stack-sm">
          <div><b>{warned.title}</b> {warned.text}</div>
          <button class="mo-act" type="button" onclick={() => connection && onReplace(connection)}>
            {t(warned.action)}
          </button>
        </div>
      </div>
    {:else if connection.last_error}
      <div class="banner banner--warn" role="note">
        <Icon name="info" />
        <div>{failureText(connection.last_error)}</div>
      </div>
    {/if}
    {#if first}<FirstSteps {first} {account} />{/if}
    <Trading212Connection
      {api}
      {connection}
      {account}
      {onChanged}
      {onReplace}
      onRemoved={() => (open = false)}
    />
    {#if account}
      <a
        class="btn btn--secondary btn--block"
        href="/accounts/{account.id}"
        onclick={(e) => navigate(e, `/accounts/${account.id}`)}
      >
        {t('month.open_account', { account: account.name })}
      </a>
    {/if}
    <button class="btn btn--block" type="button" onclick={() => (open = false)}>
      {t('sheet.done')}
    </button>
  {/if}
</Sheet>

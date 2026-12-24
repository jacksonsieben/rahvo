<!--
  The accounts of one bank connection (spec 02, step 5): with their name, IBAN
  and currency. Each can be left out of the month (it is still synced), given
  its kind, or merged with the account that was kept by hand for it until now.
  It opens by itself when the bank sends the person back. It says when the bank
  was last read and why that failed, if it did, syncs it now on request (at
  most every 15 minutes), and lists the last syncs.
-->
<script lang="ts">
  import type { Account, AccountKind, Api, Connection, SyncRun } from '../../lib/api/client';
  import { ago, canSync, runText, syncState } from '../../lib/banks';
  import { shortDay } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { errorText } from '../../lib/errors';
  import { locale, t, tn, type MessageKey } from '../../lib/i18n/index.svelte';
  import { amount } from '../../lib/month/text';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';
  import Icon from '../../lib/ui/Icon.svelte';
  import Sheet from '../../lib/ui/Sheet.svelte';

  let {
    open = $bindable(false),
    api,
    desk,
    connection,
    fresh = false,
    onSynced,
  }: {
    open?: boolean;
    api: Api;
    desk: Desk;
    connection: Connection | null;
    /** Just connected: the sheet says so. */
    fresh?: boolean;
    /** After a sync: the connection's state changed. */
    onSynced?: () => Promise<void>;
  } = $props();

  const KINDS: { value: AccountKind; label: MessageKey }[] = [
    { value: 'checking', label: 'accounts.type_checking' },
    { value: 'savings', label: 'accounts.type_savings' },
    { value: 'investment', label: 'accounts.type_investment' },
    { value: 'credit_card', label: 'cards.card' },
  ];

  const accounts = $derived(
    connection ? desk.accounts.filter((account) => account.connection_id === connection.id) : [],
  );

  let error = $state('');
  let busy = $state<string | null>(null);
  /** For each connected account, the account kept by hand chosen to merge into it. */
  let merging = $state<Record<string, string | undefined>>({});

  let runs = $state.raw<SyncRun[]>([]);
  let syncing = $state(false);
  /** The clock "synced 5 minutes ago" and "Sync now" go by. */
  let now = $state(new Date());

  $effect(() => {
    if (open) return;
    error = '';
    merging = {};
    runs = [];
  });

  $effect(() => {
    if (!open || !connection) return;
    const id = connection.id;
    api.runs(id).then(
      (answer) => {
        if (connection?.id === id) runs = answer;
      },
      () => {
        // The sheet works without them; they come with the next sync.
      },
    );
    now = new Date();
    const tick = setInterval(() => (now = new Date()), 30_000);
    return () => clearInterval(tick);
  });

  const ended = $derived(connection?.status === 'expired' || connection?.status === 'revoked');
  const ready = $derived(connection ? canSync(connection, now) : false);
  const nameOf = (id: string | null) =>
    accounts.find((account) => account.id === id)?.name ?? connection?.institution ?? '';
  const time = (at: string) =>
    new Intl.DateTimeFormat(locale(), { hour: '2-digit', minute: '2-digit' }).format(new Date(at));

  async function sync() {
    if (!connection) return;
    syncing = true;
    error = '';
    try {
      runs = await api.sync(connection.id);
      await Promise.all([desk.load(), onSynced?.()]);
    } catch (e) {
      error = errorText(e);
    } finally {
      syncing = false;
      now = new Date();
    }
  }

  /** What the bank says of the account beyond its name. */
  const facts = (account: Account) =>
    [
      account.iban,
      account.currency,
      account.history_start && t('sync.history_from', { day: shortDay(account.history_start) }),
      account.pending > 0 && tn('sync.pending', account.pending),
    ]
      .filter(Boolean)
      .join(' · ');

  /** Accounts kept by hand that may become `account`: same currency. */
  const mergeable = (account: Account) =>
    desk.handAccounts.filter((hand) => hand.currency === account.currency);

  async function act(account: Account, work: () => Promise<unknown>) {
    busy = account.id;
    error = '';
    try {
      await work();
      await desk.load();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = null;
    }
  }

  const update = (account: Account, change: { kind?: AccountKind; tracked?: boolean }) =>
    act(account, () => api.updateAccount(account.id, change));

  function merge(account: Account) {
    const hand = merging[account.id];
    if (hand) void act(account, () => api.mergeAccount(account.id, hand));
  }
</script>

<Sheet
  bind:open
  id="connection"
  title={connection
    ? t(fresh ? 'banks.connected' : 'banks.accounts_at', { bank: connection.institution })
    : ''}
>
  {#if fresh}<p class="small muted">{t('banks.connected_text')}</p>{/if}
  {#if connection}
    <div class="row row--between">
      <span class="small muted" role="status">{syncState(connection, now)}</span>
      {#if !ended}
        <button
          class="btn btn--secondary"
          type="button"
          disabled={!ready || syncing}
          aria-describedby={!ready && connection.sync_again_at ? 'sync-again' : undefined}
          onclick={sync}
        >
          <Icon name="sync" />{t(syncing ? 'sync.syncing' : 'sync.now')}
        </button>
      {/if}
    </div>
    {#if ended}
      <div class="banner banner--bad" role="note">
        <Icon name="info" />
        <div>{t('sync.ended')}</div>
      </div>
    {:else if !ready && connection.sync_again_at}
      <p class="small muted" id="sync-again">
        {t('sync.again_at', { time: time(connection.sync_again_at) })}
      </p>
    {/if}
  {/if}
  {#if error}<ErrorBanner message={error} />{/if}
  {#each accounts as account (account.id)}
    <div class="card stack" aria-busy={busy === account.id ? 'true' : undefined}>
      <div>
        <b class="d-block">{account.name}</b>
        <span class="small muted d-block num">{facts(account)}</span>
      </div>
      {#if account.balance_off_minor}
        <div class="banner banner--bad" role="note">
          <Icon name="info" />
          <div>
            {t('sync.balance_off', {
              amount: amount(Math.abs(account.balance_off_minor), account.currency),
            })}
          </div>
        </div>
      {/if}
      <label class="row row--between">
        <span>
          <span class="d-block">{t('banks.tracked')}</span>
          <span class="small muted d-block">{t('banks.tracked_text')}</span>
        </span>
        <span class="switch">
          <input
            type="checkbox"
            checked={account.tracked}
            disabled={busy !== null}
            onchange={(e) => update(account, { tracked: e.currentTarget.checked })}
          /><span></span>
        </span>
      </label>
      <label class="field">
        <span class="field__label">{t('accounts.type')}</span>
        <select
          class="input"
          value={account.kind}
          disabled={busy !== null}
          onchange={(e) => update(account, { kind: e.currentTarget.value as AccountKind })}
        >
          {#each KINDS as kind (kind.value)}
            <option value={kind.value}>{t(kind.label)}</option>
          {/each}
        </select>
      </label>
      {#if mergeable(account).length > 0}
        <div class="field">
          <label class="field__label" for="merge-{account.id}">{t('banks.merge')}</label>
          <div class="row">
            <select
              class="input"
              id="merge-{account.id}"
              aria-describedby="merge-{account.id}-hint"
              disabled={busy !== null}
              bind:value={merging[account.id]}
            >
              <option value={undefined}>{t('banks.merge_none')}</option>
              {#each mergeable(account) as hand (hand.id)}
                <option value={hand.id}>{hand.name}</option>
              {/each}
            </select>
            <button
              class="btn btn--secondary"
              type="button"
              disabled={!merging[account.id] || busy !== null}
              onclick={() => merge(account)}
            >
              {t('banks.merge_do')}
            </button>
          </div>
          <span class="field__hint" id="merge-{account.id}-hint">{t('banks.merge_hint')}</span>
        </div>
      {/if}
    </div>
  {:else}
    <p class="small muted">{t('banks.no_accounts_here')}</p>
  {/each}
  {#if connection}
    <section class="stack-sm" aria-labelledby="sync-runs">
      <h3 class="overline" id="sync-runs">{t('sync.runs')}</h3>
      <ul class="list">
        {#each runs.slice(0, 12) as run (run.id)}
          <li class="lrow">
            <span class="lrow__body">
              <span class="lrow__title d-block">{nameOf(run.account_id)}</span>
              <span
                class="lrow__meta d-block"
                class:amount--bad={run.error && run.error !== 'paused'}
              >
                {runText(run)}
              </span>
            </span>
            <span class="lrow__trail small muted">
              <span class="d-block">{t(`sync.trigger_${run.trigger}`)}</span>
              <span class="d-block">{ago(run.finished_at, now)}</span>
            </span>
          </li>
        {:else}
          <li class="lrow"><span class="lrow__body small muted">{t('sync.runs_none')}</span></li>
        {/each}
      </ul>
      <p class="small muted">{t('sync.auto')}</p>
    </section>
  {/if}
  <button class="btn btn--block" type="button" onclick={() => (open = false)}>
    {t('sheet.done')}
  </button>
</Sheet>

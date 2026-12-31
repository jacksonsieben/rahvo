<!--
  The connection of a Trading 212 account: whether the key works and until when,
  and when Rahvo last read it. Syncs it now, gives it another key, erases the key,
  or leaves the account out of the month.
-->
<script lang="ts">
  import type { Account, Api, Connection, SyncRun } from '../../lib/api/client';
  import { ago, canSync, chip } from '../../lib/banks';
  import { isoDay } from '../../lib/dates';
  import { errorText } from '../../lib/errors';
  import { t, type MessageKey } from '../../lib/i18n/index.svelte';
  import { fullDay, keyEnded, lastDay, moment, runText } from '../../lib/trading212';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';

  let {
    api,
    connection,
    account,
    most = 8,
    onChanged,
    onReplace,
    onRemoved,
  }: {
    api: Api;
    connection: Connection;
    account: Account | undefined;
    /** How many of the last syncs to list. */
    most?: number;
    /** After a sync, a change of the account, or once the key is erased. */
    onChanged: () => Promise<unknown>;
    onReplace: (connection: Connection) => void;
    onRemoved?: () => void;
  } = $props();

  const STATUS = {
    active: 'accounts.active',
    expiring: 'accounts.expiring',
    expired: 'accounts.expired',
    revoked: 't212.key_refused',
    error: 'accounts.error',
    // Only an Edenred connection gets here.
    reauth_required: 'accounts.reauth_required',
  } as const satisfies Record<Connection['status'], MessageKey>;

  let now = $state(new Date());
  let runs = $state.raw<SyncRun[]>([]);
  let busy = $state(false);
  let error = $state('');
  let removing = $state(false);

  const id = $derived(connection.id);
  const details = $derived(connection.trading212);
  const first = $derived(details?.first_sync ?? null);
  const expires = $derived(lastDay(connection));
  const ended = $derived(keyEnded(connection));
  const ready = $derived(canSync(connection, now) && !first);

  $effect(() => {
    let current = true;
    // Again after each sync, whoever asked for it, and once the first one ended.
    void first;
    void connection.synced_at;
    api.runs(id).then(
      (answer) => {
        if (current) runs = answer;
      },
      () => {
        // The rest works without them.
      },
    );
    return () => (current = false);
  });

  $effect(() => {
    const tick = setInterval(() => (now = new Date()), 30_000);
    return () => clearInterval(tick);
  });

  async function act(work: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    error = '';
    try {
      await work();
      await onChanged();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
      now = new Date();
    }
  }

  const sync = () =>
    act(async () => {
      runs = await api.sync(id);
    });

  const remove = () =>
    act(async () => {
      await api.removeTrading212(id);
      onRemoved?.();
    });

  const track = (tracked: boolean) =>
    act(async () => {
      if (account) await api.updateAccount(account.id, { tracked });
    });
</script>

{#if error}<ErrorBanner message={error} />{/if}
{#if removing}
  <section class="stack-sm" aria-labelledby="t212-remove">
    <h3 id="t212-remove">{t('t212.remove_title')}</h3>
    <p class="small">{t('t212.remove_text')}</p>
    <p class="small muted">{t('t212.remove_there')}</p>
    <button class="btn btn--danger btn--block" type="button" disabled={busy} onclick={remove}>
      {t('t212.remove_do')}
    </button>
    <button class="btn btn--secondary btn--block" type="button" onclick={() => (removing = false)}>
      {t('t212.keep')}
    </button>
  </section>
{:else if details}
  <section class="stack-sm" aria-labelledby="t212-connection">
    <h3 class="overline" id="t212-connection">{t('t212.connection')}</h3>
    <dl class="en-fields">
      <div>
        <dt>{t('t212.status')}</dt>
        <dd>
          <span class="chip chip--{chip(connection.status)}">
            {t(STATUS[connection.status])}
          </span>
        </dd>
      </div>
      <div>
        <dt>{t('t212.money')}</dt>
        <dd>{t(details.environment === 'demo' ? 't212.demo_practice' : 't212.live')}</dd>
      </div>
      <div>
        <dt>{t('t212.key')}</dt>
        <dd>
          <span class="num">•••• {details.key_end}</span> ·
          {t('t212.key_added', { day: fullDay(isoDay(new Date(details.key_added_at))) })}
        </dd>
      </div>
      <div>
        <dt>{t('t212.expires')}</dt>
        <dd>
          {expires ? fullDay(expires) : t('t212.expires_none')}
        </dd>
      </div>
      <div>
        <dt>{t('t212.worth')}</dt>
        <dd>
          {account?.investment
            ? t('t212.worth_when', { time: moment(account.investment.read_at, now) })
            : t('sync.not_yet')}
        </dd>
      </div>
      <div>
        <dt>{t('t212.history')}</dt>
        <dd>
          {connection.synced_at
            ? t('t212.history_when', { time: moment(connection.synced_at, now) })
            : t('sync.not_yet')}
        </dd>
      </div>
    </dl>
    <div class="iv-conn__acts">
      {#if !ended}
        <button class="mo-act" type="button" disabled={!ready || busy} onclick={sync}>
          {t(busy ? 'sync.syncing' : 'sync.now')}
        </button>
      {/if}
      <button class="mo-act" type="button" onclick={() => onReplace(connection)}>
        {t('t212.replace')}
      </button>
      <button class="mo-act" type="button" onclick={() => (removing = true)}>
        {t('t212.remove')}
      </button>
    </div>
    {#if !ended && !ready && !first && connection.sync_again_at}
      <p class="small muted">
        {t('t212.again_at', { time: moment(connection.sync_again_at, now) })}
      </p>
    {/if}
  </section>
  {#if account}
    <label class="row row--between">
      <span>
        <span class="d-block">{t('banks.tracked')}</span>
        <span class="small muted d-block">{t('banks.tracked_text')}</span>
      </span>
      <span class="switch">
        <input
          type="checkbox"
          checked={account.tracked}
          disabled={busy}
          onchange={(e) => track(e.currentTarget.checked)}
        /><span></span>
      </span>
    </label>
  {/if}
  <section class="stack-sm" aria-labelledby="t212-runs">
    <h3 class="overline" id="t212-runs">{t('sync.runs')}</h3>
    <ul class="list">
      {#each runs.slice(0, most) as run (run.id)}
        <li class="lrow">
          <span class="lrow__body">
            <span class="lrow__title d-block">
              {t(run.job === 'value' ? 't212.worth' : 't212.history')}
            </span>
            <span class="lrow__meta d-block" class:amount--bad={run.error}>{runText(run)}</span>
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
  </section>
{/if}

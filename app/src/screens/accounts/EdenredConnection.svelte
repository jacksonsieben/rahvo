<!--
  The connection of a meal card: how it does, what Rahvo keeps of it, when it
  syncs and its last syncs. Syncs it now, signs it in again, removes it, or
  leaves the account out of the month.
-->
<script lang="ts">
  import type { Account, Api, Connection, SyncRun } from '../../lib/api/client';
  import { ago, canSync } from '../../lib/banks';
  import { shortDay } from '../../lib/dates';
  import { chipOf, isNight, runText, stateOf } from '../../lib/edenred';
  import { errorText } from '../../lib/errors';
  import { t } from '../../lib/i18n/index.svelte';
  import { moment } from '../../lib/trading212';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';

  let {
    api,
    connection,
    account,
    runs,
    now,
    onChanged,
    onSignIn,
  }: {
    api: Api;
    connection: Connection;
    account: Account;
    /** Its last syncs, newest first. */
    runs: readonly SyncRun[];
    now: Date;
    /** After a sync, a change of the account, or once it is removed. */
    onChanged: () => Promise<unknown>;
    onSignIn: (connection: Connection) => void;
  } = $props();

  /** How many of the last syncs to list. */
  const MOST = 4;

  let busy = $state(false);
  let syncing = $state(false);
  let error = $state('');
  let removing = $state(false);

  const state_ = $derived(stateOf(connection, now));
  const chip = $derived(chipOf(connection, now));
  const ready = $derived(canSync(connection, now) && state_ !== 'first');
  const details = $derived(connection.edenred);
  const mine = $derived(
    runs.filter(({ account_id }) => account_id === null || account_id === account.id),
  );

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
    }
  }

  async function sync() {
    syncing = true;
    await act(() => api.sync(connection.id));
    syncing = false;
  }

  const remove = () => act(() => api.removeEdenred(connection.id));
  const track = (tracked: boolean) => act(() => api.updateAccount(account.id, { tracked }));
</script>

{#if error}<ErrorBanner message={error} />{/if}
{#if removing}
  <section class="stack-sm" aria-labelledby="ed-remove">
    <h3 id="ed-remove">{t('t212.remove_title')}</h3>
    <p class="small">{t('ed.remove_text')}</p>
    <p class="small muted">{t('ed.remove_there')}</p>
    <div class="en-acts__row">
      <button class="btn btn--secondary" type="button" onclick={() => (removing = false)}>
        {t('t212.keep')}
      </button>
      <button class="btn btn--danger" type="button" disabled={busy} onclick={remove}>
        {t('t212.remove_do')}
      </button>
    </div>
  </section>
{:else}
  <section class="stack-sm" aria-labelledby="ed-connection">
    <h3 class="overline" id="ed-connection">{t('ed.connection')}</h3>
    <dl class="en-fields">
      <div>
        <dt>{t('ed.status')}</dt>
        <dd><span class="chip chip--{chip.tone}">{chip.text}</span></dd>
      </div>
      <div>
        <dt>{t('ed.card')}</dt>
        <dd>{account.name}</dd>
      </div>
      {#if details}
        <div>
          <dt>{t('ed.kept')}</dt>
          <dd>{t('ed.kept_text', { email: details.email })}</dd>
        </div>
      {/if}
      <div>
        <dt>{t('ed.syncs')}</dt>
        <dd>
          {t('ed.syncs_text')}
          {#if details?.next_sync_at}
            · {t('ed.syncs_next', { time: moment(details.next_sync_at, now) })}
          {/if}
        </dd>
      </div>
      {#if account.history_start}
        <div>
          <dt>{t('ed.history_label')}</dt>
          <dd>{t('ed.history_from', { day: shortDay(account.history_start) })}</dd>
        </div>
      {/if}
    </dl>
    <div class="iv-conn__acts">
      {#if state_ !== 'reauth'}
        <button class="mo-act" type="button" disabled={!ready || busy} onclick={sync}>
          {t(syncing ? 'sync.syncing' : 'sync.now')}
        </button>
      {/if}
      <button class="mo-act" type="button" disabled={busy} onclick={() => onSignIn(connection)}>
        {t('ed.do_renew')}
      </button>
      <button class="mo-act" type="button" disabled={busy} onclick={() => (removing = true)}>
        {t('t212.remove')}
      </button>
    </div>
    {#if state_ !== 'reauth' && state_ !== 'first'}
      {#if !ready && connection.sync_again_at}
        <p class="small muted">
          {t('t212.again_at', { time: moment(connection.sync_again_at, now) })}
        </p>
      {:else if isNight(now)}
        <p class="small muted">{t('ed.night_warning')}</p>
      {/if}
    {/if}
  </section>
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
  <section class="stack-sm" aria-labelledby="ed-runs">
    <h3 class="overline" id="ed-runs" tabindex="-1">{t('sync.runs')}</h3>
    <ul class="list">
      {#each mine.slice(0, MOST) as run (run.id)}
        <li class="lrow">
          <span class="lrow__body">
            <span class="lrow__title d-block">{t(`sync.trigger_${run.trigger}`)}</span>
            <span
              class="lrow__meta d-block"
              class:amount--bad={run.error && run.error !== 'maintenance'}
            >
              {runText(run)}
            </span>
          </span>
          <span class="lrow__trail small muted">{ago(run.finished_at, now)}</span>
        </li>
      {:else}
        <li class="lrow"><span class="lrow__body small muted">{t('sync.runs_none')}</span></li>
      {/each}
    </ul>
  </section>
{/if}

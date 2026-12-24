<!--
  One Trading 212 connection: how far its first sync is, whether the key still
  works and until when, what Rahvo reads and when it last did. Syncs it now,
  gives it another key, or erases the key.
-->
<script lang="ts">
  import type { Account, Api, Connection, SyncRun } from '../../lib/api/client';
  import { ago, canSync, chip } from '../../lib/banks';
  import { isoDay } from '../../lib/dates';
  import { TINT } from '../../lib/dm';
  import { errorText } from '../../lib/errors';
  import { t, tn, type MessageKey } from '../../lib/i18n/index.svelte';
  import { money } from '../../lib/money';
  import { mark } from '../../lib/month/cascade';
  import { amount } from '../../lib/month/text';
  import {
    failureText,
    fullDay,
    keyEnded,
    lastDay,
    moment,
    runText,
    stepText,
    warning,
  } from '../../lib/trading212';
  import Amount from '../../lib/ui/Amount.svelte';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';
  import Icon from '../../lib/ui/Icon.svelte';
  import Sheet from '../../lib/ui/Sheet.svelte';
  import Svg from '../../lib/ui/Svg.svelte';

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

  const STATUS = {
    active: 'accounts.active',
    expiring: 'accounts.expiring',
    expired: 'accounts.expired',
    revoked: 't212.key_refused',
    error: 'accounts.error',
  } as const satisfies Record<Connection['status'], MessageKey>;

  let now = $state(new Date());
  let runs = $state.raw<SyncRun[]>([]);
  let busy = $state(false);
  let error = $state('');
  let removing = $state(false);

  const details = $derived(connection?.trading212 ?? null);
  const first = $derived(details?.first_sync ?? null);
  const warned = $derived(connection ? warning(connection, isoDay(now)) : null);
  const expires = $derived(connection ? lastDay(connection) : null);
  const ended = $derived(connection ? keyEnded(connection) : false);
  const ready = $derived(connection ? canSync(connection, now) && !first : false);
  const title = $derived(
    removing ? t('t212.remove_title') : fresh ? t('t212.connected') : (account?.name ?? ''),
  );

  $effect(() => {
    if (open) return;
    error = '';
    runs = [];
    removing = false;
  });

  $effect(() => {
    if (!open || !connection) return;
    const id = connection.id;
    // Again once the first sync ended, which wrote the first runs.
    void first;
    api.runs(id).then(
      (answer) => {
        if (connection?.id === id) runs = answer;
      },
      () => {
        // The sheet works without them.
      },
    );
  });

  $effect(() => {
    if (!open) return;
    now = new Date();
    const tick = setInterval(() => (now = new Date()), 30_000);
    return () => clearInterval(tick);
  });

  async function act(work: (id: string) => Promise<unknown>) {
    if (!connection || busy) return;
    busy = true;
    error = '';
    try {
      await work(connection.id);
      await onChanged();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
      now = new Date();
    }
  }

  const sync = () =>
    act(async (id) => {
      runs = await api.sync(id);
    });

  const remove = () =>
    act(async (id) => {
      await api.removeTrading212(id);
      open = false;
    });

  const STEP_MARK = {
    done: mark('square', TINT.circle),
    running: mark('half', TINT.half),
    waiting: mark('ring', 'var(--ink-3)'),
    failed: mark('diamond', TINT.diamond),
  };
</script>

<Sheet bind:open id="trading212" reading {title}>
  {#if error}<ErrorBanner message={error} />{/if}
  {#if connection && details}
    {#if removing}
      <p class="small">{t('t212.remove_text')}</p>
      <p class="small muted">{t('t212.remove_there')}</p>
      <button class="btn btn--danger btn--block" type="button" disabled={busy} onclick={remove}>
        {t('t212.remove_do')}
      </button>
      <button
        class="btn btn--secondary btn--block"
        type="button"
        onclick={() => (removing = false)}
      >
        {t('t212.keep')}
      </button>
    {:else}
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
            <button
              class="mo-act"
              type="button"
              onclick={() => connection && onReplace(connection)}
            >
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
      {#if first}
        <section class="stack-sm" aria-labelledby="t212-first">
          <h3 class="overline" id="t212-first">{t('t212.first_sync')}</h3>
          <ol class="iv-runs">
            {#each first.steps as step (step.part)}
              <li class="iv-run iv-run--{step.state}">
                <Svg svg={STEP_MARK[step.state]} />
                <span>
                  <b>{t(`t212.part_${step.part}`)}</b>
                  <span>
                    {#if step.part === 'value' && step.state === 'done' && account?.investment}
                      <Amount value={money(account.balance_minor ?? 0, account.currency)} /> ·
                      {tn('t212.holdings', account.investment.holdings)}
                    {:else}
                      {stepText(step)}
                    {/if}
                  </span>
                </span>
              </li>
            {/each}
          </ol>
          <p class="small muted">{t('t212.first_text')}</p>
        </section>
      {/if}
      {#if account?.investment}
        <dl class="en-fields">
          <div>
            <dt>{t('t212.worth')}</dt>
            <dd class="num">
              <Amount value={money(account.balance_minor ?? 0, account.currency)} />
            </dd>
          </div>
          <div>
            <dt>{t('t212.cash')}</dt>
            <dd class="num">
              <Amount value={money(account.investment.cash_minor, account.currency)} />
            </dd>
          </div>
          <div>
            <dt>{t('t212.invested')}</dt>
            <dd class="num">
              <Amount value={money(account.investment.invested_minor, account.currency)} />
            </dd>
          </div>
        </dl>
        {#if account.balance_off_minor}
          <div class="banner banner--warn" role="note">
            <Icon name="info" />
            <div>
              {t('t212.cash_off', {
                amount: amount(Math.abs(account.balance_off_minor), account.currency),
              })}
            </div>
          </div>
        {/if}
      {/if}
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
          <button class="mo-act" type="button" onclick={() => connection && onReplace(connection)}>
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
      <section class="stack-sm" aria-labelledby="t212-runs">
        <h3 class="overline" id="t212-runs">{t('sync.runs')}</h3>
        <ul class="list">
          {#each runs.slice(0, 8) as run (run.id)}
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
      <button class="btn btn--block" type="button" onclick={() => (open = false)}>
        {t('sheet.done')}
      </button>
    {/if}
  {/if}
</Sheet>

<!--
  The accounts of one bank connection (spec 02, step 5): with their name, IBAN
  and currency. Each can be left out of the month (it is still synced), given
  its kind, or merged with the account that was kept by hand for it until now.
  It opens by itself when the bank sends the person back.
-->
<script lang="ts">
  import type { Account, AccountKind, Api, Connection } from '../../lib/api/client';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { errorText } from '../../lib/errors';
  import { t, type MessageKey } from '../../lib/i18n/index.svelte';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';
  import Icon from '../../lib/ui/Icon.svelte';
  import Sheet from '../../lib/ui/Sheet.svelte';

  let {
    open = $bindable(false),
    api,
    desk,
    connection,
    fresh = false,
  }: {
    open?: boolean;
    api: Api;
    desk: Desk;
    connection: Connection | null;
    /** Just connected: the sheet says so. */
    fresh?: boolean;
  } = $props();

  const KINDS: { value: AccountKind; label: MessageKey }[] = [
    { value: 'checking', label: 'accounts.type_checking' },
    { value: 'savings', label: 'accounts.type_savings' },
    { value: 'investment', label: 'accounts.type_investment' },
  ];

  const accounts = $derived(
    connection ? desk.accounts.filter((account) => account.connection_id === connection.id) : [],
  );

  let error = $state('');
  let busy = $state<string | null>(null);
  /** For each connected account, the account kept by hand chosen to merge into it. */
  let merging = $state<Record<string, string | undefined>>({});

  $effect(() => {
    if (open) return;
    error = '';
    merging = {};
  });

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
  {#if error}<ErrorBanner message={error} />{/if}
  {#each accounts as account (account.id)}
    <div class="card stack" aria-busy={busy === account.id ? 'true' : undefined}>
      <div>
        <b class="d-block">{account.name}</b>
        <span class="small muted d-block num">
          {[account.iban, account.currency].filter(Boolean).join(' · ')}
        </span>
      </div>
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
  <div class="banner" role="note">
    <Icon name="info" />
    <div>{t('banks.sync_later')}</div>
  </div>
  <button class="btn btn--block" type="button" onclick={() => (open = false)}>
    {t('sheet.done')}
  </button>
</Sheet>

<!--
  Choose your bank (spec 02, step 1): the banks of a country, searched by name.
  Choosing one opens the bank's own page in a new tab; the bank sends the
  person back to the accounts screen, which says how it went.
-->
<script lang="ts">
  import type { Api, Bank } from '../../lib/api/client';
  import { COUNTRIES, countryName, initials, matches } from '../../lib/banks';
  import { errorText } from '../../lib/errors';
  import { locale, t } from '../../lib/i18n/index.svelte';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';
  import Icon from '../../lib/ui/Icon.svelte';
  import Sheet from '../../lib/ui/Sheet.svelte';

  let {
    open = $bindable(false),
    api,
    country: home,
  }: {
    open?: boolean;
    api: Api;
    /** The server's country, listed first. */
    country: string;
  } = $props();

  // svelte-ignore state_referenced_locally
  let country = $state(home);
  let search = $state('');
  let banks = $state.raw<Bank[] | null>(null);
  let error = $state('');
  /** The bank being opened. */
  let opening = $state<string | null>(null);

  const countries = $derived(
    [...COUNTRIES]
      .map((code) => ({ code, name: countryName(code, locale()) }))
      .sort((a, b) => a.name.localeCompare(b.name, locale())),
  );
  const shown = $derived((banks ?? []).filter((bank) => matches(bank.name, search)));

  // Lists the banks of the country chosen, each time the sheet opens on it.
  $effect(() => {
    if (!open) return;
    const asked = country;
    banks = null;
    error = '';
    api.banks(asked).then(
      (list) => {
        if (asked === country) banks = list;
      },
      (e: unknown) => {
        if (asked === country) error = errorText(e);
      },
    );
  });

  $effect(() => {
    if (open) return;
    search = '';
    opening = null;
  });

  /**
   * The bank's page goes in a new tab, opened at once so that the browser
   * doesn't take it for a pop-up; without a tab, this one goes to the bank.
   */
  async function choose(bank: Bank) {
    opening = bank.name;
    error = '';
    const tab = window.open?.('about:blank', '_blank') ?? null;
    if (tab) tab.opener = null;
    try {
      const { url } = await api.connect({ bank: bank.name, country: bank.country });
      if (tab) {
        tab.location.href = url;
        open = false;
      } else {
        location.assign(url);
      }
    } catch (e) {
      tab?.close();
      error = errorText(e);
      opening = null;
    }
  }
</script>

<Sheet bind:open id="connect" title={t('banks.title')}>
  <label class="field">
    <span class="field__label">{t('banks.country')}</span>
    <select class="input" bind:value={country}>
      {#each countries as option (option.code)}
        <option value={option.code}>{option.name}</option>
      {/each}
    </select>
  </label>
  <div class="field__control">
    <input
      class="input"
      style="padding-left: 48px"
      type="search"
      placeholder={t('banks.search', { country: countryName(country, locale()) })}
      aria-label={t('banks.search_label')}
      bind:value={search}
    />
    <span class="icon-btn" style="left: 0; right: auto; pointer-events: none">
      <Icon name="search" />
    </span>
  </div>
  {#if error}<ErrorBanner message={error} />{/if}
  {#if banks === null}
    {#if !error}<p class="small muted" role="status">{t('app.loading')}</p>{/if}
  {:else if shown.length === 0}
    <p class="small muted" role="status">
      {t(banks.length === 0 ? 'banks.none' : 'banks.no_match')}
    </p>
  {:else}
    <div class="card card--flush">
      <ul class="list">
        {#each shown as bank (bank.name)}
          <li>
            <button
              class="lrow"
              type="button"
              disabled={opening !== null}
              aria-busy={opening === bank.name ? 'true' : undefined}
              onclick={() => choose(bank)}
            >
              <span class="lrow__lead" aria-hidden="true">{initials(bank.name)}</span>
              <span class="lrow__body">
                <span class="lrow__title d-block">{bank.name}</span>
                {#if opening === bank.name}
                  <span class="lrow__meta d-block">{t('banks.opening')}</span>
                {/if}
              </span>
              {#if bank.beta}<span class="chip">{t('banks.beta')}</span>{/if}
              <Icon name="chevron" class="lrow__chev" />
            </button>
          </li>
        {/each}
      </ul>
    </div>
  {/if}
  <p class="small muted">{t('banks.own_site')}</p>
</Sheet>

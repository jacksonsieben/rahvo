<!-- Which period to look at, or several added up, and in which accounts. -->
<script lang="ts">
  import { inRange, span, type Choice, type Range } from '../../lib/analytics.svelte';
  import type { Account, PeriodRef, Spending } from '../../lib/api/client';
  import { capital, monthName, shortDay } from '../../lib/dates';
  import { t } from '../../lib/i18n/index.svelte';

  let {
    spending,
    accounts,
    range,
    chosen,
    onShow,
    onCancel,
  }: {
    spending: Spending;
    accounts: Account[];
    /** The periods added up now, if they are. */
    range: Range | null;
    /** The accounts looked at now; none for all of them. */
    chosen: string[];
    onShow: (choice: Choice, accounts: string[]) => void;
    onCancel: () => void;
  } = $props();

  const newest = $derived(spending.periods[0]?.start);
  // One reached with the arrows may be older than the ones offered.
  const periods = $derived.by((): PeriodRef[] => {
    const { start, month } = spending.period;
    const offered = spending.periods.some((one) => one.start === start);
    return offered ? spending.periods : [...spending.periods, { start, month }];
  });

  // The form starts from what is on screen, and is drawn anew each time.
  // svelte-ignore state_referenced_locally
  let period = $state<string>(range ?? spending.period.start);
  // svelte-ignore state_referenced_locally
  let ticked = $state(chosen.length > 0 ? [...chosen] : accounts.map(({ id }) => id));

  const name = ({ month }: PeriodRef) => `${capital(monthName(month))} ${month.slice(0, 4)}`;

  /** Those that add up more than the one before them would. */
  const ranges = $derived.by(() => {
    const offered: Range[] = ['year'];
    if (spending.periods.length > 3) offered.unshift('last_6');
    if (spending.periods.length > 1) offered.unshift('last_3');
    return offered.map((one) => {
      const added = [...inRange(one, spending.periods)].reverse();
      const text =
        one === 'year'
          ? t('analytics.year_text', { year: added[0]?.month.slice(0, 4) ?? '' })
          : t('analytics.range_text', { span: span(added) });
      return { range: one, text };
    });
  });

  function show(event: SubmitEvent) {
    event.preventDefault();
    const all = ticked.length === accounts.length;
    const several = ranges.find((one) => one.range === period);
    onShow(
      several ? { range: several.range } : { from: period === newest ? null : period },
      all ? [] : [...ticked],
    );
  }
</script>

<form class="an-pickr" onsubmit={show}>
  <p class="overline">{t('analytics.show')}</p>
  <h2 class="an-d__h" id="analytics-panel">{t('analytics.picker')}</h2>
  <fieldset class="en-set">
    <legend class="field__label">{t('analytics.period')}</legend>
    <div class="en-radio an-periods">
      {#each periods as one (one.start)}
        <label>
          <input type="radio" name="period" value={one.start} bind:group={period} />
          <span>
            {#if one.start === newest}
              <b>{t('analytics.this_period')}</b>
              <span>{t('analytics.month_so_far', { month: name(one) })}</span>
            {:else}
              <b>{name(one)}</b>
              <span>{t('analytics.since', { day: shortDay(one.start) })}</span>
            {/if}
          </span>
        </label>
        {#if one.start === newest}
          {#each ranges as { range: several, text } (several)}
            <label>
              <input type="radio" name="period" value={several} bind:group={period} />
              <span>
                <b>{t(`analytics.${several}`)}</b>
                <span>{text}</span>
              </span>
            </label>
          {/each}
        {/if}
      {/each}
    </div>
  </fieldset>
  {#if accounts.length > 0}
    <fieldset class="en-set">
      <legend class="field__label">{t('nav.accounts')}</legend>
      <div class="en-radio">
        {#each accounts as account (account.id)}
          <label>
            <input type="checkbox" name="account" value={account.id} bind:group={ticked} />
            <span>
              <b>{account.name}</b>
              <span>
                {t(account.by_hand ? 'analytics.by_hand' : 'analytics.synced')} · {account.currency}
              </span>
            </span>
          </label>
        {/each}
      </div>
    </fieldset>
    <p class="field__hint">{t('analytics.picker_hint')}</p>
  {/if}
  <div class="mo-detail__acts">
    <button
      class="btn btn--block"
      type="submit"
      disabled={accounts.length > 0 && ticked.length === 0}
    >
      {t('analytics.show')}
    </button>
    <button class="btn btn--secondary btn--block" type="button" onclick={onCancel}>
      {t('analytics.cancel')}
    </button>
  </div>
</form>

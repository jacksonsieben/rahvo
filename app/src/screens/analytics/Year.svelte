<!--
  The year: what it has added to the accounts so far and what it will have at
  its end, with the four lines of both.
-->
<script lang="ts">
  import type { LineName } from '../../lib/analytics.svelte';
  import type { Projection, Spending, TrendsView } from '../../lib/api/client';
  import { capital, monthName, shortDay } from '../../lib/dates';
  import { TINT } from '../../lib/dm';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { mark } from '../../lib/month/cascade';
  import { amount } from '../../lib/month/text';
  import DotFigure from '../../lib/ui/DotFigure.svelte';
  import Svg from '../../lib/ui/Svg.svelte';

  let {
    spending,
    trends,
    projection,
    currency,
    onOpen,
  }: {
    /** The periods of the year so far, added up. */
    spending: Spending;
    trends: TrendsView;
    /** Null while only some accounts are looked at. */
    projection: Projection | null;
    currency: string;
    onOpen: (line: LineName) => void;
  } = $props();

  const LINES: LineName[] = ['came_in', 'spent', 'kept', 'left'];

  const projected = $derived(projection?.year.projected ?? null);
  const soFar = $derived(spending.kept_minor + spending.left_minor);
  const atEnd = $derived(projected && projected.kept_minor + projected.left_minor);

  function write(line: LineName, minor: number): string {
    if (line === 'came_in') return amount(minor, currency, { sign: true });
    return amount(line === 'left' ? minor : 0 - minor, currency);
  }

  const day = (iso: string) => `${shortDay(iso)} ${iso.slice(0, 4)}`;

  /** What the figures are, and where the projected ones come from. */
  const notes = $derived.by((): string[] => {
    if (!projection) return [t('analytics.projection_accounts')];
    const { year, close, period } = projection;
    const said = [t('analytics.year_note', { from: day(year.start), to: day(year.end) })];
    const partial = trends.periods.find((one) => one.partial && one.start === year.start);
    if (partial) {
      said.push(t('analytics.year_partial', { month: capital(monthName(partial.month)) }));
    }
    if (!close) {
      const today = period.day ?? 0;
      return [...said, t('analytics.too_early', { from: projection.from_day, day: today })];
    }
    if (!projected || !year.projected_to_come) {
      return [...said, t('analytics.year_no_income')];
    }
    const month = monthName(period.month);
    said.push(
      t('analytics.year_projected', {
        month,
        spent: amount(close.spent_minor, currency),
        saving: amount(close.saving_to_come_minor, currency),
      }),
    );
    if (year.to_come > 0) {
      const next = year.projected_to_come;
      said.push(
        tn('analytics.year_to_come', year.to_come, {
          came_in: amount(next.came_in_minor, currency),
          spent: amount(next.spent_minor, currency),
          kept: amount(next.kept_minor, currency),
        }),
      );
    } else if (atEnd !== null && atEnd < soFar) {
      said.push(t('analytics.year_lower', { month }));
    }
    return said;
  });
</script>

<section class="card hero" aria-label={t('analytics.kept_this_year')}>
  <p class="overline">{t('analytics.kept_this_year')}</p>
  <div class="an-head__fig"><DotFigure minor={soFar} {currency} height={40} /></div>
  <ul class="mo-hero__facts an-head__facts">
    <li>
      <b>{atEnd === null ? '—' : amount(atEnd, currency)}</b>
      {t('analytics.at_year_end')}
    </li>
    <li>{t('analytics.kept_plus_left')}</li>
  </ul>
</section>

<section aria-labelledby="analytics-year">
  <div class="section-title">
    <h2 id="analytics-year">{t('analytics.four_lines')}</h2>
    {#if projected && projection?.close?.method === 'pace'}
      <span class="chip chip--plain">{t('analytics.rough')}</span>
    {/if}
  </div>
  <div class="card card--flush an-tab-wrap">
    <table class="an-ytab">
      <thead>
        <tr>
          <td></td>
          <th scope="col">{t('analytics.col_so_far')}</th>
          <th scope="col">{t('analytics.projected_estimate')}</th>
        </tr>
      </thead>
      <tbody>
        {#each LINES as line (line)}
          {@const tone = line === 'came_in' ? 'amount--in' : ''}
          <tr>
            <th scope="row">
              <button type="button" class="an-cell" onclick={() => onOpen(line)}>
                {t(`analytics.${line}`)}
              </button>
            </th>
            <td class="amount {tone}">{write(line, spending[`${line}_minor`])}</td>
            <td class="amount {projected ? tone : ''}">
              {projected ? write(line, projected[`${line}_minor`]) : '—'}
            </td>
          </tr>
        {/each}
        <tr class="is-total">
          <th scope="row">{t('analytics.kept_year')}</th>
          <td class="amount">{amount(soFar, currency)}</td>
          <td class="amount">{atEnd === null ? '—' : amount(atEnd, currency)}</td>
        </tr>
      </tbody>
    </table>
  </div>
  <p class="an-note">{notes.join(' ')}</p>
  {#if projected}
    <div class="banner an-gap">
      <Svg svg={mark('half', TINT.half)} />
      <div>
        <b>{t('analytics.not_projected')}</b>
        {t('analytics.not_projected_text')}
      </div>
    </div>
  {/if}
</section>

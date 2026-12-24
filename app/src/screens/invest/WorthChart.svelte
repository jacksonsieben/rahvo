<!-- What the account was worth, week by week, over what was put in. -->
<script lang="ts">
  import type { WorthPoint } from '../../lib/api/client';
  import { t } from '../../lib/i18n/index.svelte';
  import { axisLabel, worthChart, worthTip } from '../../lib/investments';
  import { minorPerUnit, money } from '../../lib/money';
  import { prefs } from '../../lib/prefs.svelte';
  import { fullDay } from '../../lib/trading212';
  import Svg from '../../lib/ui/Svg.svelte';

  let {
    points,
    currency,
    worth,
    putIn,
    since,
  }: {
    points: WorthPoint[];
    currency: string;
    /** What it is worth now. */
    worth: number;
    /** What was put in until now, net. */
    putIn: number;
    /** The first day there is any history of. */
    since: string;
  } = $props();

  const unit = $derived(minorPerUnit(currency));
  const drawn = $derived(
    worthChart(points, unit, prefs.hideAmounts ? null : (point) => worthTip(point, currency)),
  );
  const unread = $derived(points.some((point) => point.worth_minor === null));
  const label = $derived(
    prefs.hideAmounts
      ? t('invest.chart_label_hidden', { day: fullDay(since) })
      : t('invest.chart_label', {
          worth: money(worth, currency),
          put_in: money(putIn, currency),
          day: fullDay(since),
        }),
  );
</script>

<figure class="ch-plot">
  <div class="ch-axis" aria-hidden="true">
    {#each drawn.axis as minor (minor)}<span>{axisLabel(minor, currency, unit)}</span>{/each}
  </div>
  <div role="img" aria-label={label}><Svg svg={drawn.svg} /></div>
  <figcaption class="ch-key">
    {t('invest.chart_key')}
    {#if drawn.before > 0}{t('invest.chart_before', { day: fullDay(since) })}{/if}
    {#if unread}<span class="d-block">{t('invest.chart_unread')}</span>{/if}
  </figcaption>
</figure>

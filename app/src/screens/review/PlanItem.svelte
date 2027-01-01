<!-- "Looks like it repeats": payments that may belong in the plan. -->
<script lang="ts">
  import { daysBetween } from '../../lib/dates';
  import type { Desk, Suggested } from '../../lib/entry/desk.svelte';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { mark } from '../../lib/month/cascade';
  import { amount } from '../../lib/month/text';
  import { sideAmount } from '../../lib/review';
  import { rhythmInside, whenText } from '../../lib/rhythm';
  import Svg from '../../lib/ui/Svg.svelte';

  let {
    desk,
    question,
    at,
    onAnswered,
  }: {
    desk: Desk;
    question: Suggested;
    /** "1 of 3" */
    at: string;
    onAnswered: () => void;
  } = $props();

  /** The payments shown one by one. */
  const SHOWN = 6;

  const payments = $derived(question.payments);
  const currency = $derived(payments[0]?.currency ?? desk.currency);
  const yearly = $derived(question.repeat?.kind === 'every_months' && question.repeat.every === 12);
  const figure = (minor: number) => amount(minor, currency);

  /** "4 payments, €20.00 to €22.00." */
  const found = $derived.by(() => {
    const paid = payments.map(({ amount_minor }) => Math.abs(amount_minor));
    const [least, most] = [Math.min(...paid), Math.max(...paid)];
    const amounts =
      least === most
        ? figure(most)
        : t('review.plan_range', { from: figure(least), to: figure(most) });
    return yearly && payments.length === 2
      ? t('review.plan_twice', { amounts })
      : t('review.plan_found', { count: payments.length, amounts });
  });
  /** "about every 6–8 weeks, €22.00" */
  const what = $derived(
    [
      question.repeat ? rhythmInside(question.repeat) : t('review.plan_monthly'),
      figure(question.amount_minor),
    ].join(', '),
  );
  const next = $derived.by(() => {
    const { on, until } = question.next;
    const day = (one: string) => whenText({ on: one, until: one }, desk.today());
    return on === until
      ? t('review.plan_next', { day: day(on) })
      : t('review.plan_next_between', { from: day(on), to: day(until) });
  });

  /** "7 weeks after the one before" */
  function gap(place: number): string {
    const [one, before] = [payments[place], payments[place + 1]];
    if (!one || !before) return '';
    return tn('review.plan_gap', Math.round(daysBetween(before.booked_on, one.booked_on) / 7));
  }

  async function decline() {
    const [newest] = payments;
    if (newest && (await desk.answer({ answer: 'not_plan_item', transaction_id: newest.id })))
      onAnswered();
  }
</script>

<section class="card rv-q" aria-labelledby="review-title" aria-busy={desk.busy}>
  <p class="overline">{t('review.plan_over')} · {at}</p>
  <h2 id="review-title" tabindex="-1">{question.name || '—'}</h2>
  <ul class="list">
    {#each payments.slice(0, SHOWN) as one, place (one.id)}
      {@const after = gap(place)}
      <li class="lrow">
        <span class="lrow__lead"><Svg svg={mark('quarter')} /></span>
        <span class="lrow__body">
          <span class="lrow__title d-block">
            {whenText({ on: one.booked_on, until: one.booked_on })}
            {one.booked_on.slice(0, 4)}
          </span>
          {#if after}<span class="lrow__meta d-block">{after}</span>{/if}
        </span>
        <span class="lrow__trail"><span class="amount">{sideAmount(one)}</span></span>
      </li>
    {/each}
  </ul>
  {#if payments.length > SHOWN}
    <p class="small muted">{tn('review.plan_more', payments.length - SHOWN)}</p>
  {/if}
  <p class="small muted">{found} {t('review.plan_add', { what })} {next}</p>
  <div class="rv-acts">
    <button
      class="btn"
      type="button"
      disabled={desk.busy}
      onclick={() => desk.startSuggested(question)}
    >
      {t('review.plan_yes')}
    </button>
    <button class="btn btn--secondary" type="button" disabled={desk.busy} onclick={decline}>
      {t('review.plan_no')}
    </button>
  </div>
</section>

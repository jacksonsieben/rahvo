<!-- How much of a closed month's result goes into the next: all, nothing or part. -->
<script lang="ts">
  import type { Carry, ClosedPeriod, Month } from '../../lib/api/client';
  import { capital, monthName } from '../../lib/dates';
  import { t } from '../../lib/i18n/index.svelte';
  import { money, parseMoney, typedMoney } from '../../lib/money';
  import { amount } from '../../lib/month/text';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';

  let {
    previous,
    month,
    currency,
    busy,
    error,
    onSave,
  }: {
    previous: ClosedPeriod;
    month: Month;
    currency: string;
    busy: boolean;
    error: string;
    onSave: (carry: Carry) => void;
  } = $props();

  /** The whole result, without its sign: a part is typed without one. */
  const most = $derived(Math.abs(previous.result_minor));

  // The form opens on the choice in force and then follows the person's.
  // svelte-ignore state_referenced_locally
  const before = previous.carry;
  let kind = $state<Carry['kind']>(before.kind);
  // svelte-ignore state_referenced_locally
  let part = $state(
    typedMoney(
      before.kind === 'part' ? Math.min(before.amount_minor, most) : Math.round(most / 2),
      currency,
    ),
  );

  /** What is carried, without its sign; null while the part typed isn't one. */
  const carried = $derived.by(() => {
    if (kind === 'all') return most;
    if (kind === 'nothing') return 0;
    const typed = parseMoney(part, currency);
    return typed !== null && typed <= most ? typed : null;
  });

  const from = $derived(monthName(previous.month));
  const next = $derived(monthName(month.period.month));

  const outcome = $derived.by(() => {
    if (carried === null) return '';
    const result = previous.result_minor;
    if (carried === 0) {
      return t('month.carry_clean', {
        next: capital(next),
        month: capital(from),
        result: amount(result, currency),
      });
    }
    const starts = t(result < 0 ? 'month.carry_tighter' : 'month.carry_looser', {
      next: capital(next),
      amount: amount(carried, currency),
    });
    if (kind === 'all') return starts;
    const rest = amount((most - carried) * Math.sign(result), currency);
    return `${starts} ${t('month.carry_keeps', { month: capital(from), rest })}`;
  });

  function save(event: SubmitEvent) {
    event.preventDefault();
    if (carried === null) return;
    onSave(kind === 'part' ? { kind, amount_minor: carried } : { kind });
  }

  const CHOICES = [
    { kind: 'all', label: 'month.carry_all' },
    { kind: 'nothing', label: 'month.carry_nothing' },
    { kind: 'part', label: 'month.carry_part' },
  ] as const;
</script>

<form class="stack" onsubmit={save}>
  <p class="overline">
    {t('month.carry_sub', {
      month: capital(from),
      amount: amount(previous.result_minor, currency),
    })}
  </p>
  <div class="seg mo-seg" role="radiogroup" aria-label={t('month.carry_how')}>
    {#each CHOICES as choice (choice.kind)}
      <label>
        <input type="radio" name="carry" value={choice.kind} bind:group={kind} />
        <span>{t(choice.label)}</span>
      </label>
    {/each}
  </div>
  {#if kind === 'part'}
    <label class="field">
      <span class="field__label">{t('month.carry_amount')}</span>
      <span class="field__control">
        <input
          class="input amount"
          inputmode="decimal"
          autocomplete="off"
          aria-describedby="carry-hint"
          aria-invalid={carried === null}
          bind:value={part}
        />
      </span>
      <span class="field__hint" class:amount--bad={carried === null} id="carry-hint">
        {t('month.carry_hint', {
          min: money(0, currency),
          max: amount(most, currency),
          month: from,
        })}
      </span>
    </label>
  {/if}
  <p class="mo-carry__out" aria-live="polite">{outcome}</p>
  <p class="small muted">{t('month.carry_later', { month: from })}</p>
  {#if error}<ErrorBanner message={error} />{/if}
  <button class="btn btn--block" disabled={busy || carried === null}>{t('month.done')}</button>
</form>

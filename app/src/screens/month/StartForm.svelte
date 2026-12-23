<!--
  A month starts on a day the user picks: the next one, when no salary says
  when, or this one, moved (spec 04, "The user can move any period's start date").
-->
<script lang="ts">
  import type { Month } from '../../lib/api/client';
  import { addDays, monthName } from '../../lib/dates';
  import { t } from '../../lib/i18n/index.svelte';
  import { isClosed, title } from '../../lib/month/text';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';

  let {
    month,
    today,
    busy,
    error,
    move = false,
    onSave,
  }: {
    month: Month;
    today: string;
    busy: boolean;
    error: string;
    /** Moves this month's own start instead of starting the next one. */
    move?: boolean;
    onSave: (day: string) => void;
  } = $props();

  const previous = $derived(month.previous);

  // Moved, the month keeps at least its first day and leaves the one before at
  // least one: it can't start before the day after the previous one started, nor
  // after its own last day (or today, while it is open).
  const min = $derived(
    move ? (previous ? addDays(previous.start, 1) : undefined) : addDays(month.period.start, 1),
  );
  const max = $derived(move && isClosed(month) ? month.period.end : today);

  const text = $derived.by(() => {
    if (!move) return t('month.start_text', { month: title(month) });
    return previous
      ? t('month.move_text', { month: title(month), previous: monthName(previous.month) })
      : t('month.move_text_first', { month: title(month) });
  });

  // svelte-ignore state_referenced_locally
  let day = $state(move ? month.period.start : today);

  function save(event: SubmitEvent) {
    event.preventDefault();
    onSave(day);
  }
</script>

<form class="stack" onsubmit={save}>
  <p class="small muted">{text}</p>
  <label class="field">
    <span class="field__label">{t('month.start_day')}</span>
    <input class="input" type="date" required {min} {max} bind:value={day} />
  </label>
  {#if error}<ErrorBanner message={error} />{/if}
  <button class="btn btn--block" disabled={busy || (move && day === month.period.start)}>
    {t(move ? 'month.move_save' : 'month.start_save')}
  </button>
</form>

<!-- The next month starts on a day the user picks, when no salary says when. -->
<script lang="ts">
  import type { Month } from '../../lib/api/client';
  import { addDays } from '../../lib/dates';
  import { t } from '../../lib/i18n/index.svelte';
  import { title } from '../../lib/month/text';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';

  let {
    month,
    today,
    busy,
    error,
    onSave,
  }: {
    month: Month;
    today: string;
    busy: boolean;
    error: string;
    onSave: (day: string) => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let day = $state(today);

  function save(event: SubmitEvent) {
    event.preventDefault();
    onSave(day);
  }
</script>

<form class="stack" onsubmit={save}>
  <p class="small muted">{t('month.start_text', { month: title(month) })}</p>
  <label class="field">
    <span class="field__label">{t('month.start_day')}</span>
    <input
      class="input"
      type="date"
      required
      min={addDays(month.period.start, 1)}
      max={today}
      bind:value={day}
    />
  </label>
  {#if error}<ErrorBanner message={error} />{/if}
  <button class="btn btn--block" disabled={busy}>{t('month.start_save')}</button>
</form>

<!--
  Moves the day one statement closed on, when the bank closed it on another day
  than usual. What it would change is worked out by the API first.
-->
<script lang="ts">
  import type { Api, ClosingPreview, Statement, StatementLine } from '../../lib/api/client';
  import { statementTitle } from '../../lib/cards';
  import { capital, monthName, nextMonth, shortDay } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { errorText } from '../../lib/errors';
  import { t } from '../../lib/i18n/index.svelte';
  import { amount } from '../../lib/month/text';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';
  import Field from '../entry/Field.svelte';

  let {
    api,
    desk,
    card,
    currency,
    statement,
    onDone,
  }: {
    api: Api;
    desk: Desk;
    /** The id of the card's account. */
    card: string;
    currency: string;
    statement: Statement;
    onDone: () => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let day = $state(statement.closes_on);
  let preview = $state.raw<ClosingPreview | null>(null);
  let wrong = $state('');

  /** Long enough not to ask at every key. */
  const PAUSE_MS = 250;

  $effect(() => {
    const [asked, month] = [day, statement.month];
    preview = null;
    wrong = '';
    if (!asked) return;
    let current = true;
    const timer = setTimeout(async () => {
      try {
        const answer = await api.previewClosing(desk.today(), card, month, asked);
        if (current) preview = answer;
      } catch (error) {
        if (current) wrong = errorText(error);
      }
    }, PAUSE_MS);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  });

  const figure = (minor: number) => amount(minor, currency);
  const after = $derived(nextMonth(statement.month));

  const rows = $derived.by(() => {
    if (!preview) return [];
    const here = capital(monthName(statement.month));
    const next = capital(monthName(after));
    // Only the end of the statement moves, so what moves is the next one's.
    const line = (one: StatementLine, from: string, to: string) => ({
      id: one.id,
      label: `${one.name} · ${shortDay(one.on)} · ${figure(one.amount_minor)}`,
      from,
      to,
    });
    const { before, after: then, bank_total_minor: bank } = preview;
    const list = [
      ...preview.joined.map((one) => line(one, next, here)),
      ...preview.left.map((one) => line(one, here, next)),
      {
        id: 'total',
        label: statementTitle(statement),
        from: figure(before.total_minor),
        to: figure(then.total_minor),
      },
    ];
    if (bank !== null)
      list.push({
        id: 'off',
        label: t('cards.off_bank', { amount: figure(bank) }),
        from: figure(bank - before.total_minor),
        to: figure(bank - then.total_minor),
      });
    return list;
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (day && (await desk.moveClosing(card, statement, day))) onDone();
  }
</script>

<form class="stack" novalidate onsubmit={submit}>
  <p class="small muted">{statementTitle(statement)}</p>
  <div class="cd-two">
    <div class="field">
      <span class="field__label">{t('cards.usually_closes')}</span>
      <p class="cd-usual">{shortDay(statement.usually_closes_on)}</p>
    </div>
    <Field id="closing-day" label={t('cards.this_time')}>
      {#snippet control(props)}
        <input {...props} type="date" min={statement.from} bind:value={day} />
      {/snippet}
    </Field>
  </div>
  <p class="field__hint">{t('cards.closing_hint', { month: monthName(after) })}</p>
  <div class="en-fx" aria-live="polite">
    <p class="overline">{t('entry.fx_title')}</p>
    {#if wrong || !day}
      <p>{wrong || t('entry.date_missing')}</p>
    {:else if !preview}
      <p>{t('entry.fx_working')}</p>
    {:else}
      <dl class="mo-sum">
        {#each rows as row (row.id)}
          <div>
            <dt>{row.label}</dt>
            <dd class="amount">
              {#if row.from === row.to}{row.to}{:else}<s>{row.from} →</s>
                <b>{row.to}</b>{/if}
            </dd>
          </div>
        {/each}
      </dl>
      <p>{t('cards.month_same')}</p>
    {/if}
  </div>
  {#if desk.failed}<ErrorBanner message={desk.failed} />{/if}
  <button class="btn btn--block" type="submit" disabled={desk.busy || !day || wrong !== ''}>
    {t('cards.move')}
  </button>
</form>

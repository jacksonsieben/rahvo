<!-- How often a plan item comes: every month, or less often with its next date. -->
<script lang="ts">
  import type { Desk } from '../../lib/entry/desk.svelte';
  import {
    aboutHint,
    chooseRepeat,
    countTexts,
    maySpread,
    REPEATS,
    spreads,
    type RepeatChoice,
  } from '../../lib/entry/repeat';
  import { t } from '../../lib/i18n/index.svelte';
  import { parseMoney } from '../../lib/money';
  import Field from './Field.svelte';

  let { desk }: { desk: Desk } = $props();

  const draft = $derived(desk.item.repeat);
  const choice = $derived(draft.choice);
  const spread = $derived(spreads(draft));
  const counts = $derived(
    countTexts(
      draft,
      parseMoney(desk.item.amount, desk.currency),
      desk.currency,
      desk.outlook,
      desk.mode === 'new-item' && desk.item.when === 'now',
    ),
  );
  const OPTIONS = [
    { value: true, label: 'repeat.count_spread', text: 'spread' },
    { value: false, label: 'repeat.count_whole', text: 'whole' },
  ] as const;
</script>

{#snippet number(id: string, label: string, key: 'every' | 'to', error = '')}
  <Field {id} {label} {error}>
    {#snippet control(props)}
      <input
        {...props}
        inputmode="numeric"
        maxlength="3"
        autocomplete="off"
        bind:value={desk.item.repeat[key]}
      />
    {/snippet}
  </Field>
{/snippet}

{#snippet date(label: string, hint = '', max: string | undefined = undefined)}
  <Field id="entry-on" {label} {hint} error={desk.errors.on}>
    {#snippet control(props)}
      <input {...props} type="date" {max} bind:value={desk.item.repeat.on} />
    {/snippet}
  </Field>
{/snippet}

<Field id="entry-repeat" label={t('repeat.label')}>
  {#snippet control(props)}
    <select
      {...props}
      value={choice}
      onchange={(e) =>
        (desk.item.repeat = chooseRepeat(draft, e.currentTarget.value as RepeatChoice))}
    >
      {#each REPEATS as one (one)}
        <option value={one}>{t(`repeat.choice_${one}`)}</option>
      {/each}
    </select>
  {/snippet}
</Field>

{#if choice === 'year'}
  {@render date(t('repeat.next_on'), t('repeat.year_hint'))}
{:else if choice === 'months' || choice === 'weeks'}
  <div class="cd-two rc-range">
    {@render number(
      'entry-every',
      t(choice === 'months' ? 'repeat.every_months' : 'repeat.every_weeks'),
      'every',
      desk.errors.every,
    )}
    {@render date(t('repeat.next_on'))}
  </div>
  {#if choice === 'weeks'}<p class="field__hint">{t('repeat.weeks_hint')}</p>{/if}
{:else if choice === 'about'}
  <div class="cd-two rc-range">
    {@render number('entry-every', t('repeat.every'), 'every', desk.errors.every)}
    {@render number('entry-to', t('repeat.to_weeks'), 'to')}
  </div>
  {@render date(t('repeat.last_time'), aboutHint(draft), desk.today())}
{:else if choice === 'once'}
  {@render date(t('repeat.on'), t('repeat.once_hint'))}
{/if}

{#if maySpread(draft, desk.item.kind)}
  <fieldset class="en-set">
    <legend class="field__label">{t('repeat.count')}</legend>
    <div class="en-radio">
      {#each OPTIONS as { value, label, text } (label)}
        <label>
          <input
            type="radio"
            name="entry-count"
            checked={spread === value}
            onchange={() => (desk.item.repeat.spread = value)}
          />
          <span>
            <b>{t(label)}</b>
            {#if counts[text]}<span>{counts[text]}</span>{/if}
          </span>
        </label>
      {/each}
    </div>
  </fieldset>
{/if}

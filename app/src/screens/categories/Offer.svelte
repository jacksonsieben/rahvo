<!--
  "From now on…": the rule offered with a category, kept unless it is unticked,
  how many more it changes, and the way to change what it goes by.
-->
<script lang="ts">
  import type { Api } from '../../lib/api/client';
  import { byOf, closedText, offeredRule } from '../../lib/category-rules';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { previewOf } from '../../lib/entry/preview.svelte';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { shortIban } from '../../lib/review';
  import Field from '../entry/Field.svelte';
  import RuleText from './RuleText.svelte';

  let { api, desk }: { api: Api; desk: Desk } = $props();

  let editing = $state(false);

  const offer = $derived(desk.offer);
  const category = $derived(desk.categoryOf(offer.category));
  const option = $derived(offer.options[offer.at]);
  /** As it is said, also while it isn't kept. */
  const rule = $derived(offeredRule({ ...offer, keep: true }));
  const text = $derived(offer.text ?? option?.payee ?? option?.description ?? '');
  // The sentence has the rule and the category in the middle of it.
  const sentence = $derived(t('offer.from_now_on').split(/(\{when\}|\{category\})/));

  const tried = previewOf(
    () => desk.offerChange,
    (change) => api.previewCategoryRule(desk.today(), change),
  );
  const said = $derived.by(() => {
    if (!tried.asked) return '';
    if (tried.failed) return t('entry.fx_failed');
    if (!tried.answer) return t('entry.fx_working');
    const { transactions } = tried.answer;
    if (transactions === 0) return t('offer.none');
    return `${tn('offer.others', transactions)} ${closedText(tried.answer)}`.trim();
  });
</script>

{#if category && option && rule}
  <div class="ca-offer">
    <label class="rv-check">
      <input type="checkbox" bind:checked={desk.offer.keep} />
      <span>
        {#each sentence as part, i (i)}
          {#if part === '{when}'}
            <RuleText when={rule} kind={category.kind} accounts={desk.accounts} offered />
          {:else if part === '{category}'}<b>{category.name}</b>{:else}{part}{/if}
        {/each}
        <span class="field__hint" aria-live="polite">{said}</span>
      </span>
    </label>
  </div>
  {#if offer.keep}
    {#if editing}
      <div class="ca-cond">
        <Field id="offer-by" label={t('offer.when')}>
          {#snippet control(props)}
            <select
              {...props}
              value={offer.at}
              onchange={(e) => {
                desk.offer.at = Number(e.currentTarget.value);
                desk.offer.text = null;
              }}
            >
              {#each offer.options as one, at (at)}
                <option value={at}>{t(`offer.by_${byOf(one)}`)}</option>
              {/each}
            </select>
          {/snippet}
        </Field>
        {#if option.counterparty_iban}
          <p>{shortIban(option.counterparty_iban)}</p>
        {:else}
          {@const words = byOf(option) === 'description'}
          <Field
            id="offer-text"
            label={t(words ? 'offer.text' : 'offer.payee')}
            hint={words ? t('offer.text_hint') : ''}
            error={desk.errors.text}
          >
            {#snippet control(props)}
              <input
                {...props}
                autocomplete="off"
                maxlength="254"
                value={text}
                oninput={(e) => (desk.offer.text = e.currentTarget.value)}
              />
            {/snippet}
          </Field>
        {/if}
      </div>
    {:else}
      <p>
        <button class="mo-act" type="button" onclick={() => (editing = true)}>
          {t('offer.change')}
        </button>
      </p>
    {/if}
  {/if}
  <p class="field__hint">{t('offer.yours')}</p>
{/if}

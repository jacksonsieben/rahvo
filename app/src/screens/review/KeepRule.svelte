<!-- "From now on…": the rule an answer makes, kept unless it is unticked. -->
<script lang="ts">
  import type { NewRule } from '../../lib/api/client';
  import { ruleText } from '../../lib/review';
  import { t } from '../../lib/i18n/index.svelte';

  let {
    rule,
    accounts,
    keep = $bindable(),
    words = $bindable(),
  }: {
    rule: NewRule;
    accounts: readonly { id: string; name: string }[];
    keep: boolean;
    /** What the description must say; unused when the rule goes by an IBAN. */
    words: string;
  } = $props();

  let editing = $state(false);
</script>

<label class="rv-check">
  <input type="checkbox" bind:checked={keep} />
  <span>{t('review.from_now_on', { rule: ruleText(rule, accounts) })}</span>
</label>
{#if keep && rule.description !== null}
  {#if editing}
    <div class="field">
      <label class="field__label" for="review-words">{t('rules.text')}</label>
      <input
        class="input"
        id="review-words"
        autocomplete="off"
        maxlength="254"
        aria-describedby="review-words-hint"
        bind:value={words}
      />
      <span class="field__hint" id="review-words-hint">{t('rules.text_hint')}</span>
    </div>
  {:else}
    <button class="mo-act" type="button" onclick={() => (editing = true)}>
      {t('review.change_words')}
    </button>
  {/if}
{/if}

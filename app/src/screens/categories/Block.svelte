<!--
  The category of a transaction, in its panel: which, why, and changing it. One
  only suggested is asked about, and counts once the person says yes.
-->
<script lang="ts">
  import type { Transaction } from '../../lib/api/client';
  import { kindFor } from '../../lib/categories';
  import { askedOf, suggestionText } from '../../lib/category-rules';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { navigate } from '../../lib/router.svelte';
  import Chip from './Chip.svelte';
  import RuleText from './RuleText.svelte';

  let { desk, tx }: { desk: Desk; tx: Transaction } = $props();

  const takes = $derived(kindFor(tx) !== null);
  const category = $derived(desk.categoryOf(tx.category));
  const parent = $derived(desk.categoryOf(category?.parent ?? null));
  const asked = $derived(askedOf(tx));
  const maybe = $derived(desk.categoryOf(asked?.category ?? null));
  /** Suggested, and sure enough to count without asking. */
  const accepted = $derived(category && tx.suggestion?.accepted ? tx.suggestion : null);
  const rule = $derived(desk.categoryRules.find(({ id }) => id === tx.category_rule_id));
  const tag = $derived(
    accepted ? t('category.auto_tag') : tx.category_rule_id ? t('category.rule_tag') : '',
  );
  // The sentence has the rule in the middle of it.
  const byRule = $derived(t('category.by_rule').split('{rule}'));
  const idle = $derived(desk.categoryOf(tx.idle_category));

  const NONE = {
    transfer: 'category.none_transfer',
    saving: 'category.none_saving',
    ignored: 'category.none_ignored',
  } as const;
  const KEPT = {
    transfer: 'category.kept_transfer',
    ignored: 'category.kept_ignored',
  } as const;
  const none = $derived(tx.flow in NONE ? NONE[tx.flow as keyof typeof NONE] : null);
  const kept = $derived(tx.flow in KEPT ? KEPT[tx.flow as keyof typeof KEPT] : 'category.kept');
  // The sentence has the chip in the middle of it.
  const was = $derived(
    t(idle?.kind === 'income' ? 'category.was_income' : 'category.was_expense').split('{chip}'),
  );
</script>

<section class="ca-block">
  <p class="overline">{t('category.title')}</p>
  {#if none}
    <p class="ca-big">{t(none)}</p>
  {:else}
    <p class="ca-big">
      {#if maybe}<Chip category={maybe} ask />{:else}<Chip {category} {tag} />{/if}
      {#if parent && category}<span class="ca-path">{parent.name} › {category.name}</span>{/if}
    </p>
    {#if asked && maybe}
      <p class="field__hint">{suggestionText(asked, maybe.name)}</p>
      <p class="field__hint">{t('category.not_counted')}</p>
    {:else if accepted && category}
      <p class="field__hint">{suggestionText(accepted, category.name)}</p>
    {:else if rule && category}
      <p class="field__hint">
        {byRule[0]}<RuleText when={rule.when} kind={category.kind} accounts={desk.accounts} />
        → {category.name}{byRule[1]}
        <a href="/category-rules" onclick={(e) => navigate(e, '/category-rules')}>
          {t('category.see_rules')}
        </a>
      </p>
    {:else if category && !tx.category_rule_id}
      <p class="field__hint">{t('category.by_you')}</p>
    {:else if takes && !category && !tx.deleted}
      <p class="field__hint">{t('category.nothing_suggested')}</p>
    {/if}
  {/if}
  {#if idle}
    <p class="ca-was">{was[0]}<Chip category={idle} off />{was[1]}</p>
    <p class="field__hint">{t(kept)}</p>
  {/if}
  {#if takes && !tx.deleted}
    <div class="ca-btns">
      {#if asked && maybe}
        <button
          class="btn"
          type="button"
          disabled={desk.busy}
          onclick={() => desk.setCategory(maybe.id)}
        >
          {t('category.yes', { name: maybe.name })}
        </button>
      {:else if accepted && category}
        <button
          class="btn"
          type="button"
          disabled={desk.busy}
          onclick={() => desk.setCategory(category.id)}
        >
          {t('category.right')}
        </button>
      {/if}
      <button
        class="btn"
        class:btn--secondary={category !== undefined || maybe !== undefined}
        type="button"
        onclick={() => desk.show('pick-category', tx.id)}
      >
        {t(maybe ? 'category.pick_another' : category ? 'category.change' : 'category.choose')}
      </button>
    </div>
  {/if}
</section>

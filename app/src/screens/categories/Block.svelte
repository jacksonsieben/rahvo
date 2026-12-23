<!-- The category of a transaction, in its panel: which, why, and changing it. -->
<script lang="ts">
  import type { Transaction } from '../../lib/api/client';
  import { kindFor } from '../../lib/categories';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import Chip from './Chip.svelte';

  let { desk, tx }: { desk: Desk; tx: Transaction } = $props();

  const takes = $derived(kindFor(tx) !== null);
  const category = $derived(desk.categoryOf(tx.category));
  const parent = $derived(desk.categoryOf(category?.parent ?? null));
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
      <Chip {category} />
      {#if parent && category}<span class="ca-path">{parent.name} › {category.name}</span>{/if}
    </p>
    {#if category}<p class="field__hint">{t('category.by_you')}</p>{/if}
  {/if}
  {#if idle}
    <p class="ca-was">{was[0]}<Chip category={idle} off />{was[1]}</p>
    <p class="field__hint">{t(kept)}</p>
  {/if}
  {#if takes && !tx.deleted}
    <div class="ca-btns">
      <button
        class="btn"
        class:btn--secondary={category !== undefined}
        type="button"
        onclick={() => desk.show('pick-category', tx.id)}
      >
        {t(category ? 'category.change' : 'category.choose')}
      </button>
    </div>
  {/if}
</section>

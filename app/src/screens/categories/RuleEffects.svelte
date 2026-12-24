<!--
  "What saving changes": what the open rule form would do to the whole history,
  worked out by the API as it is typed.
-->
<script lang="ts">
  import type { CategoryRulePreview } from '../../lib/api/client';
  import { closedText, moveText } from '../../lib/category-rules';
  import { capital, monthName } from '../../lib/dates';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { effects } from '../../lib/entry/text';
  import { t } from '../../lib/i18n/index.svelte';
  import { mark } from '../../lib/month/cascade';
  import { amount } from '../../lib/month/text';
  import Svg from '../../lib/ui/Svg.svelte';

  let {
    desk,
    asked,
    failed,
    preview,
  }: {
    desk: Desk;
    /** The form says something else than the rule does. */
    asked: boolean;
    failed: boolean;
    preview: CategoryRulePreview | null;
  } = $props();

  const nameOf = (category: string | null) => desk.categoryOf(category)?.name ?? t('category.none');

  const rows = $derived.by(() => {
    if (!preview) return [];
    const { before, after, closed } = preview;
    const spent = (id: string) =>
      before.month?.items.find((item) => item.id === id)?.actual_minor ?? 0;
    // The envelopes it spends from or gives back to.
    const envelopes = (after.month?.items ?? [])
      .filter((item) => item.actual_minor !== spent(item.id))
      .map(({ id }) => id);
    const results = closed
      .filter((one) => one.result_before_minor !== one.result_after_minor)
      .map((one) => ({
        label: capital(t('month.result_of', { month: monthName(one.month) })),
        before: amount(one.result_before_minor, after.currency),
        after: amount(one.result_after_minor, after.currency),
      }));
    return [...results, ...effects(before, after, { envelopes })];
  });
  const closed = $derived(preview ? closedText(preview) : '');
</script>

<div class="en-fx" aria-live="polite">
  <p class="overline">{t('crules.what_changes')}</p>
  {#if !asked}
    <p>{t('crules.nothing_yet')}</p>
  {:else if failed}
    <p>{t('entry.fx_failed')}</p>
  {:else if !preview}
    <p>{t('entry.fx_working')}</p>
  {:else}
    {#each preview.moves as move, i (i)}
      <p class="ca-big-n">{moveText(move, nameOf)}</p>
    {:else}
      <p class="ca-big-n">{t('crules.no_moves')}</p>
    {/each}
    {#if closed}<p class="ca-closed"><Svg svg={mark('diamond')} />{closed}</p>{/if}
    <dl class="mo-sum">
      {#each rows as row, i (i)}
        <div>
          <dt>{row.label}</dt>
          <dd class="amount">
            {#if row.before === row.after}{row.after}{:else}<s>{row.before} →</s>
              <b>{row.after}</b>{/if}
          </dd>
        </div>
      {/each}
    </dl>
  {/if}
</div>

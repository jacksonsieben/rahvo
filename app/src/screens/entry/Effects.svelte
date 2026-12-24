<!--
  "What this changes": the month's figures before and after a change (what the
  open form describes, or what a button is about to do), worked out by the API
  as it is typed. When there is nothing to work out, `note` says why.
-->
<script lang="ts">
  import type { Api, Change, MonthPreview } from '../../lib/api/client';
  import { previewOf } from '../../lib/entry/preview.svelte';
  import { effects } from '../../lib/entry/text';
  import { t } from '../../lib/i18n/index.svelte';

  let {
    api,
    change,
    today,
    note = '',
    explain,
    envelopes = [],
    plan = false,
  }: {
    api: Api;
    /** What to try; null while there is nothing to try. */
    change: Change | null;
    /** The day it is for the person. */
    today: string;
    /** In place of the figures, while the form describes no change. */
    note?: string;
    /** A sentence under the figures. */
    explain?: (preview: MonthPreview) => string;
    /** The envelopes whose spending to show. */
    envelopes?: (string | null)[];
    /** Also shows what the plan leaves. */
    plan?: boolean;
  } = $props();

  const tried = previewOf(
    () => change,
    (one) => api.previewMonth(today, one),
  );
  const preview = $derived(tried.answer);

  const rows = $derived(preview ? effects(preview.before, preview.after, { envelopes, plan }) : []);
  const under = $derived(preview && explain ? explain(preview) : '');
</script>

<div class="en-fx" aria-live="polite">
  <p class="overline">{t('entry.fx_title')}</p>
  {#if !tried.asked}
    <p>{note}</p>
  {:else if tried.failed}
    <p>{t('entry.fx_failed')}</p>
  {:else if !preview}
    <p>{t('entry.fx_working')}</p>
  {:else}
    <dl class="mo-sum">
      {#each rows as row (row.label)}
        <div>
          <dt>{row.label}</dt>
          <dd class="amount">
            {#if row.before === row.after}{row.after}{:else}<s>{row.before} →</s>
              <b>{row.after}</b>{/if}
          </dd>
        </div>
      {/each}
    </dl>
    {#if under}<p>{under}</p>{/if}
  {/if}
</div>

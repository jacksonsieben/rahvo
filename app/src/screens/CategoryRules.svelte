<!--
  The rules about categories, in the order they apply: made from a transaction,
  and here changed, moved or deleted. The rules about transfers run first and
  are changed in Review. Reached from Settings.
-->
<script lang="ts">
  import type { Api, CategoryRule } from '../lib/api/client';
  import { ruleCount } from '../lib/category-rules';
  import { capital } from '../lib/dates';
  import type { Desk, Mode } from '../lib/entry/desk.svelte';
  import { locale, t } from '../lib/i18n/index.svelte';
  import { mark } from '../lib/month/cascade';
  import { ruleText } from '../lib/review';
  import { navigate } from '../lib/router.svelte';
  import EmptyState from '../lib/ui/EmptyState.svelte';
  import ErrorBanner from '../lib/ui/ErrorBanner.svelte';
  import Svg from '../lib/ui/Svg.svelte';
  import Chip from './categories/Chip.svelte';
  import RuleText from './categories/RuleText.svelte';
  import Tabs from './categories/Tabs.svelte';
  import Failed from './entry/Failed.svelte';
  import Panel from './entry/Panel.svelte';

  let { api, desk, onRetry }: { api: Api; desk: Desk; onRetry: () => void } = $props();

  const MODES: Mode[] = ['edit-category-rule'];
  const last = $derived(desk.categoryRules.length - 1);
</script>

{#snippet idle()}
  <p class="small muted">{t('crules.choose')}</p>
{/snippet}

{#snippet row(rule: CategoryRule, at: number)}
  {@const category = desk.categoryOf(rule.category)}
  {@const which = t('crules.one', { n: at + 1 })}
  <li class="ca-rule">
    <span class="ca-rule__n">{at + 1}</span>
    <button
      type="button"
      class="lrow en-row"
      data-row={rule.id}
      aria-current={desk.id === rule.id ? 'true' : undefined}
      onclick={() => desk.show('edit-category-rule', rule.id)}
    >
      <span class="lrow__body">
        <span class="lrow__title d-block">
          <RuleText when={rule.when} kind={category?.kind ?? 'expense'} accounts={desk.accounts} />
          →
          <Chip {category} off={category?.archived_at != null} />
          {#if category?.archived_at}
            <span class="chip chip--warn">{t('crules.archived')}</span>
          {/if}
        </span>
        <span class="lrow__meta d-block">{ruleCount(rule)}</span>
      </span>
    </button>
    <span class="ca-rule__move">
      <button
        type="button"
        class="icon-btn"
        aria-label="{t('crules.up')}: {which}"
        disabled={at === 0 || desk.busy}
        onclick={() => desk.moveCategoryRule(rule.id, -1)}
      >
        ↑
      </button>
      <button
        type="button"
        class="icon-btn"
        aria-label="{t('crules.down')}: {which}"
        disabled={at === last || desk.busy}
        onclick={() => desk.moveCategoryRule(rule.id, 1)}
      >
        ↓
      </button>
    </span>
  </li>
{/snippet}

{#if desk.error}<Failed error={desk.error} {onRetry} />{/if}

{#if desk.loaded}
  <div class="mo stack-lg en-screen">
    <p class="topbar__sub mo-sub">{t('crules.sub').toLocaleUpperCase(locale())}</p>

    <div class="stack-lg">
      <Tabs at="/category-rules" />
      {#if desk.failed && desk.mode === null}<ErrorBanner message={desk.failed} />{/if}
      {#if desk.categoryRules.length + desk.rules.length > 0}
        <section>
          <p class="small muted rv-note">{t('crules.order')}</p>
          <div class="card card--flush">
            <ul class="list" aria-label={t('crules.title')}>
              {#each desk.rules as rule (rule.id)}
                <li class="ca-rule en-off">
                  <span class="ca-rule__n"><Svg svg={mark('bar', 'var(--ink-3)')} /></span>
                  <a class="lrow en-row" href="/review" onclick={(e) => navigate(e, '/review')}>
                    <span class="lrow__body">
                      <span class="lrow__title d-block">
                        {capital(ruleText(rule, desk.accounts))}
                      </span>
                      <span class="lrow__meta d-block">{t('crules.flow_first')}</span>
                    </span>
                  </a>
                </li>
              {/each}
              {#each desk.categoryRules as rule, at (rule.id)}{@render row(rule, at)}{/each}
            </ul>
          </div>
        </section>
      {/if}
      {#if desk.categoryRules.length === 0}
        <section class="card lattice">
          <EmptyState art="list" title={t('crules.empty_title')} text={t('crules.made_from')} />
        </section>
      {:else}
        <p class="en-foot">{t('crules.made_from')}</p>
      {/if}
    </div>

    <Panel {api} {desk} modes={MODES} {idle} />
  </div>
{:else if !desk.error}
  <p class="sr-only" role="status">{t('app.loading')}</p>
{/if}

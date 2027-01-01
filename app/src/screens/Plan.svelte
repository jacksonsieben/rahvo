<!--
  The plan: the fixed items, savings and envelopes, with where each stands this month,
  and what they leave to spend.
-->
<script lang="ts">
  import { MediaQuery } from 'svelte/reactivity';
  import type { Api, PlanItem } from '../lib/api/client';
  import { capital } from '../lib/dates';
  import { TINT } from '../lib/dm';
  import type { Desk, Mode } from '../lib/entry/desk.svelte';
  import { itemState, versionOf, type ItemDraft } from '../lib/entry/draft';
  import { planMeta } from '../lib/entry/text';
  import { locale, t } from '../lib/i18n/index.svelte';
  import { money } from '../lib/money';
  import { envelopeCells, mark, putCells } from '../lib/month/cascade';
  import { amount, lineTitle, subtitle } from '../lib/month/text';
  import { navigate } from '../lib/router.svelte';
  import Amount from '../lib/ui/Amount.svelte';
  import EmptyState from '../lib/ui/EmptyState.svelte';
  import Icon from '../lib/ui/Icon.svelte';
  import Svg from '../lib/ui/Svg.svelte';
  import Failed from './entry/Failed.svelte';
  import Chip from './categories/Chip.svelte';
  import Panel from './entry/Panel.svelte';
  import Sum from './month/Sum.svelte';
  import YearAhead from './plan/YearAhead.svelte';

  let { api, desk, error, onRetry }: { api: Api; desk: Desk; error: unknown; onRetry: () => void } =
    $props();

  const MODES: Mode[] = ['new-item', 'edit-item', 'delete-item', 'skip-item'];

  const wide = new MediaQuery('(min-width: 1100px)');
  const month = $derived(desk.open);

  /** What an item plans in the open month: a part, or nothing, when it isn't its time. */
  function inMonth(item: PlanItem): number {
    const now = itemState(item, desk.start)?.now;
    if (!now) return 0;
    return now.repeat ? (desk.itemInMonth(item.id)?.planned_minor ?? 0) : now.amount_minor;
  }

  const sections = $derived(
    (['fixed', 'saving', 'variable'] as const).map((kind) => {
      const items = desk.planned.filter((item) => item.type === kind);
      const total = items.reduce((sum, item) => sum + inMonth(item), 0);
      // Those of every month first; the others under their own heading.
      const apart = items.filter((item) => versionOf(item, desk.start)?.repeat);
      const monthly = items.filter((item) => !apart.includes(item));
      return { kind, items: [...monthly, ...apart], firstApart: apart[0]?.id, total };
    }),
  );

  const TEXTS = {
    fixed: { title: 'month.line_fixed', add: 'plan.add_fixed', why: 'plan.add_fixed_text' },
    saving: { title: 'month.line_saving', add: 'plan.add_saving', why: 'plan.add_saving_text' },
    variable: {
      title: 'month.line_variable',
      add: 'plan.add_variable',
      why: 'plan.add_variable_text',
    },
  } as const;

  function shape(item: PlanItem, kind: ItemDraft['kind']): string {
    const base = kind === 'fixed' ? 'square' : kind === 'saving' ? 'vbar' : 'triangle';
    const now = desk.itemInMonth(item.id);
    const planned = itemState(item, desk.start)?.now;
    if (!planned) return mark('ring', TINT[base]);
    if (planned.repeat) {
      if (now?.status === 'put_aside') return mark('half', TINT[base]);
      if (now?.status === 'missing') return mark('diamond', TINT.diamond);
      if (!now) return mark('ring', TINT[base]);
    }
    if (kind === 'variable') {
      const over = (now?.over_minor ?? 0) > 0;
      return over ? mark('diamond', TINT.diamond) : mark(base, TINT[base]);
    }
    if (now && now.payments.length > 0) return mark(base, TINT[base]);
    return now?.status === 'skipped' ? mark('bar', TINT.bar) : mark('ring', TINT[base]);
  }
</script>

{#snippet leaves()}
  {#if month}
    {@const { cascade } = month}
    {@const figure = (minor: number, sign = false) => money(minor, desk.currency, { sign })}
    <p class="overline">{t('plan.leaves')}</p>
    <Sum
      rows={[
        { label: t('month.line_income'), value: figure(cascade.income_minor, true) },
        cascade.carried_minor === null
          ? { label: t('month.line_carried'), value: '—', plain: true }
          : { label: lineTitle('carried', month), value: figure(cascade.carried_minor, true) },
        { label: t('month.line_fixed'), value: figure(0 - cascade.fixed_minor) },
        { label: t('month.line_saving'), value: figure(0 - cascade.saving_minor) },
        { label: t('month.line_variable'), value: figure(0 - cascade.variable_minor) },
        {
          label: t('month.line_free_to_spend'),
          value: figure(cascade.free_to_spend_minor),
          total: true,
        },
      ]}
    />
    <p class="mo-detail__foot">
      {t('plan.foot')}
      {#if month.items.some(({ status }) => status === 'put_aside')}{t('repeat.plan_foot')}{/if}
    </p>
  {/if}
{/snippet}

{#snippet oneOff()}
  <li>
    <button
      type="button"
      class="lrow en-row"
      onclick={() => desk.show('new-item', null, 'fixed', 'once')}
    >
      <span class="lrow__lead"><Icon name="plus" /></span>
      <span class="lrow__body">
        <span class="lrow__title d-block">{t('repeat.add_once')}</span>
        <span class="lrow__meta d-block">{t('repeat.add_once_text')}</span>
      </span>
    </button>
  </li>
{/snippet}

{#if error}<Failed {error} {onRetry} />{/if}

{#if desk.loaded && month}
  <div class="mo stack-lg en-screen">
    <p class="topbar__sub mo-sub">
      {`${capital(desk.monthName)} · ${subtitle(month)}`.toLocaleUpperCase(locale())}
    </p>

    <div class="stack-lg">
      {#if desk.planned.length === 0}
        <section class="card lattice">
          <EmptyState
            art="plan"
            title={t('plan.empty_title', { month: desk.monthName })}
            text={t('plan.empty_text')}
          />
        </section>
      {/if}
      {#each sections as { kind, items, firstApart, total } (kind)}
        {@const texts = TEXTS[kind]}
        <section class="en-{kind}">
          <div class="section-title">
            <h2>{t(texts.title)}</h2>
            <span class="amount">
              {#if items.length > 0}<Amount value={money(total, desk.currency)} />{:else}—{/if}
            </span>
          </div>
          <div class="card card--flush">
            <ul class="list">
              {#each items as item (item.id)}
                {@const version = versionOf(item, desk.start)}
                {@const now = desk.itemInMonth(item.id)}
                {@const ahead = version?.repeat ? desk.aheadOf(item.id) : undefined}
                {#if item.id === firstApart}<li class="rc-sub cd-day">{t('repeat.sub')}</li>{/if}
                <li>
                  <button
                    type="button"
                    class="lrow en-row"
                    class:en-off={now?.status === 'skipped'}
                    data-row={item.id}
                    aria-current={desk.id === item.id ? 'true' : undefined}
                    onclick={() => desk.show('edit-item', item.id)}
                  >
                    <span class="lrow__lead"><Svg svg={shape(item, kind)} /></span>
                    <span class="lrow__body">
                      <span class="lrow__title d-block">{version?.name}</span>
                      <span class="lrow__meta d-block" class:cd-wrap={version?.repeat}>
                        {planMeta(item, now, {
                          start: desk.start,
                          currency: desk.currency,
                          month: desk.monthName,
                          next: desk.nextName,
                          into: version?.account_id
                            ? desk.accountOf(version.account_id)?.name
                            : undefined,
                          ahead,
                          today: desk.today(),
                        })}
                      </span>
                      {#if version && version.categories.length > 0}
                        <span class="ca-chips">
                          {#each version.categories as id (id)}
                            <Chip category={desk.categoryOf(id)} />
                          {/each}
                        </span>
                      {/if}
                      {#if ahead?.spread && ahead.next}
                        {@const { put_aside_minor, amount_minor } = ahead.next}
                        <Svg svg={putCells(put_aside_minor, amount_minor)} />
                      {:else if kind === 'variable' && now}
                        <Svg svg={envelopeCells(now)} />
                      {/if}
                    </span>
                    <span class="lrow__trail">
                      {#if now?.status === 'put_aside'}
                        <span class="amount">{amount(now.planned_minor, desk.currency)}</span>
                        <span class="rc-trail">{t('repeat.this_month')}</span>
                      {:else}
                        <span class="amount">
                          {amount(version?.amount_minor ?? 0, desk.currency)}
                        </span>
                      {/if}
                    </span>
                  </button>
                </li>
              {/each}
              <li>
                <button
                  type="button"
                  class="lrow en-row"
                  onclick={() => desk.show('new-item', null, kind)}
                >
                  <span class="lrow__lead"><Icon name="plus" /></span>
                  <span class="lrow__body">
                    <span class="lrow__title d-block">{t(texts.add)}</span>
                    <span class="lrow__meta d-block">{t(texts.why)}</span>
                  </span>
                </button>
              </li>
              {#if kind === 'fixed'}{@render oneOff()}{/if}
            </ul>
          </div>
        </section>
      {/each}
      {#if desk.outlook && desk.outlook.items.length > 0}
        <YearAhead outlook={desk.outlook} currency={desk.currency} />
      {/if}
      {#if !wide.current}<section class="card">{@render leaves()}</section>{/if}
    </div>

    <Panel {api} {desk} modes={MODES} idle={leaves} />
  </div>
{:else if desk.loaded && desk.ready && !error}
  <section class="card lattice">
    <EmptyState art="plan" title={t('plan.no_month')} text={t('plan.no_month_text')}>
      {#snippet actions()}
        {#if desk.handAccounts.length > 0}
          <a class="btn" href="/transactions" onclick={(e) => navigate(e, '/transactions')}>
            {t('nav.transactions')}
          </a>
        {:else}
          <a class="btn" href="/accounts" onclick={(e) => navigate(e, '/accounts')}>
            {t('nav.accounts')}
          </a>
        {/if}
      {/snippet}
    </EmptyState>
  </section>
{:else if !error}
  <p class="sr-only" role="status">{t('app.loading')}</p>
{/if}

<!-- The month before any bank: every figure unlit, and what to do first. -->
<script lang="ts">
  import { CASCADE_STEPS, unlitRow } from '../../lib/dm';
  import { locale, t, type MessageKey } from '../../lib/i18n/index.svelte';
  import { navigate } from '../../lib/router.svelte';
  import EmptyFigure from '../../lib/ui/EmptyFigure.svelte';
  import EmptyState from '../../lib/ui/EmptyState.svelte';
  import Rule from '../../lib/ui/Rule.svelte';
  import Svg from '../../lib/ui/Svg.svelte';

  let { today = new Date() }: { today?: Date } = $props();

  const lastDay = $derived(new Date(today.getFullYear(), today.getMonth() + 1, 0).getDate());
  const shortMonth = $derived(
    new Intl.DateTimeFormat(locale(), { month: 'short' }).format(today).replace('.', ''),
  );
  const period = $derived(
    t('month.period', { last: lastDay, month: shortMonth }).toLocaleUpperCase(locale()),
  );

  const LABELS: Record<(typeof CASCADE_STEPS)[number]['key'], MessageKey> = {
    in: 'month.in',
    fixed: 'month.fixed',
    spending: 'month.spending',
    free: 'month.free',
  };

  const STEPS: { title: MessageKey; text: MessageKey }[] = [
    { title: 'month.step_bank', text: 'month.step_bank_text' },
    { title: 'month.step_salary', text: 'month.step_salary_text' },
    { title: 'month.step_plan', text: 'month.step_plan_text' },
    { title: 'month.step_transfers', text: 'month.step_transfers_text' },
  ];
</script>

<p class="topbar__sub">{period}</p>

<section class="card hero" aria-labelledby="free-now">
  <p class="overline" id="free-now">{t('month.free_now')}</p>
  <p style="margin-top: 12px"><EmptyFigure /></p>
  <p class="small muted" style="margin-top: 12px">{t('month.free_now_empty')}</p>
</section>

<section class="card" aria-label={t('month.steps_label')}>
  <div class="dmc" data-dm-cascade="">
    {#each CASCADE_STEPS as step (step.key)}
      <div class="dmc__row">
        <span class="dmc__label">{t(LABELS[step.key])}</span>
        <Svg svg={unlitRow(step.shape)} />
        <span class="dmc__val">—</span>
      </div>
    {/each}
  </div>
</section>

<Rule />

<section class="card lattice">
  <EmptyState art="bank" title={t('month.connect_title')} text={t('month.connect_text')}>
    {#snippet actions()}
      <a class="btn" href="/accounts" onclick={(e) => navigate(e, '/accounts')}>
        {t('month.connect')}
      </a>
      <a class="btn btn--secondary" href="/accounts" onclick={(e) => navigate(e, '/accounts')}>
        {t('month.by_hand')}
      </a>
    {/snippet}
  </EmptyState>
</section>

<section>
  <div class="section-title">
    <h2>{t('month.getting_started')}</h2>
    <span class="caption">{t('month.steps_done', { done: 0, total: STEPS.length })}</span>
  </div>
  <div class="card">
    <ol class="steps">
      {#each STEPS as step, i (step.title)}
        <li class={i === 0 ? 'is-next' : 'is-locked'}>
          <div>
            <b>{t(step.title)}</b>
            <p class="small muted">{t(step.text)}</p>
          </div>
        </li>
      {/each}
    </ol>
  </div>
</section>

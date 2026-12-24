<!--
  A category: a new one, one of the person's own to change, or one of Rahvo's or
  an archived one, which can only leave the pickers or come back.
-->
<script lang="ts">
  import type { Category } from '../../lib/api/client';
  import { countOf, MARKS, markOf, totalOf, treeOf } from '../../lib/categories';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { versionOf } from '../../lib/entry/draft';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { amount } from '../../lib/month/text';
  import Svg from '../../lib/ui/Svg.svelte';
  import Actions from '../entry/Actions.svelte';
  import Choice from '../entry/Choice.svelte';
  import Field from '../entry/Field.svelte';
  import Head from '../entry/Head.svelte';
  import { navigate } from '../../lib/router.svelte';
  import Chip from './Chip.svelte';
  import RuleText from './RuleText.svelte';

  let { desk, onSee }: { desk: Desk; onSee?: ((category: string) => void) | undefined } = $props();

  const old = $derived(desk.mode === 'edit-category' ? desk.openCategory : undefined);
  /** The fields can be written in. */
  const open = $derived(!old || (!old.built_in && old.archived_at === null));
  const draft = $derived(desk.category);
  const children = $derived(
    old ? desk.categories.filter((one) => one.parent === old.id && one.archived_at === null) : [],
  );
  const parent = $derived(desk.categoryOf(old?.parent ?? null));
  const count = $derived(old ? countOf(desk.categories, old.id) : 0);
  const rules = $derived(desk.categoryRules.filter(({ category }) => category === old?.id));
  const merged = $derived(desk.categoryOf(old?.merged_into ?? null));

  // Where it can go: any top-level one of its kind. Where it is stays a choice.
  const places = $derived.by(() => {
    const tops = treeOf(desk.categories, draft.kind)
      .map((branch) => branch.parent)
      .filter((one) => one.parent === null && one.id !== old?.id);
    const here = desk.categoryOf(draft.parent);
    return here && !tops.includes(here) ? [here, ...tops] : tops;
  });

  function facts(category: Category): [label: string, value: string][] {
    const total = totalOf(desk.open, desk.categories, category.id);
    const signed = category.kind === 'expense' ? 0 - total : total;
    const item = desk.items.find(({ id }) => id === category.plan_item_id);
    const version = item && versionOf(item, desk.start);
    const month =
      total !== 0 &&
      t('categories.this_month_total', { amount: amount(signed, desk.currency, { sign: true }) });
    return [
      [
        t('categories.transactions'),
        [tn('categories.count', count), month].filter(Boolean).join(' · '),
      ],
      [
        t('categories.in_plan'),
        version
          ? `${version.name} · ${amount(version.amount_minor, desk.currency)}`
          : t('categories.not_covered'),
      ],
    ];
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void desk.saveCategory();
  }
</script>

{#snippet about(category: Category)}
  <dl class="en-fields">
    {#each facts(category) as [label, value] (label)}
      <div>
        <dt>{label}</dt>
        <dd>{value}</dd>
      </div>
    {/each}
  </dl>
  {#if rules.length > 0}
    <div>
      <p class="overline">{t('categories.rules_that_set')}</p>
      <ul class="ca-list">
        {#each rules as { id, when } (id)}
          <li><RuleText {when} kind={category.kind} accounts={desk.accounts} /></li>
        {/each}
      </ul>
      <p>
        <a class="mo-act" href="/category-rules" onclick={(e) => navigate(e, '/category-rules')}>
          {t('category.see_rules')}
        </a>
      </p>
    </div>
  {/if}
  {#if onSee && count > 0}
    <p>
      <button class="mo-act" type="button" onclick={() => onSee(category.id)}>
        {t('categories.see')}
      </button>
    </p>
  {/if}
{/snippet}

{#snippet kindText()}
  {t(draft.kind === 'expense' ? 'categories.kind_expense' : 'categories.kind_income')}
{/snippet}

{#if old && !open}
  <div class="en-form">
    <Head {desk} over={parent?.name ?? t('category.title')} title={old.name} />
    <p class="ca-big"><Chip category={old} /><span class="ca-path">{@render kindText()}</span></p>
    <p class="small muted">
      {#if merged}
        {t('categories.merged_text', { name: old.name, into: merged.name })}
      {:else if old.archived_at}
        {t('categories.archived_text')}
      {:else if old.hidden}
        {t('categories.hidden_text')}
      {:else}
        {t(old.parent ? 'categories.built_in_child_text' : 'categories.built_in_text')}
      {/if}
    </p>
    {@render about(old)}
    <Actions {desk}>
      {#if old.built_in && old.parent === null && !old.hidden}
        <button class="btn" type="button" onclick={() => desk.addCategory(old.kind, old.id)}>
          {t('categories.add_inside')}
        </button>
      {/if}
      {#if old.built_in}
        <button class="btn btn--secondary" type="button" onclick={() => desk.putAway(!old.hidden)}>
          {t(old.hidden ? 'categories.show' : 'categories.hide')}
        </button>
      {:else}
        <button class="btn" type="button" onclick={() => desk.putAway(false)}>
          {t(merged ? 'categories.unmerge' : 'categories.unarchive')}
        </button>
      {/if}
    </Actions>
  </div>
{:else}
  <form class="en-form" novalidate onsubmit={submit}>
    <Head
      {desk}
      over={old ? (parent?.name ?? t('category.title')) : t('categories.title')}
      title={old?.name ?? t('categories.new')}
    />
    <Field id="category-name" label={t('plan.name')} error={desk.errors.name}>
      {#snippet control(props)}
        <input
          {...props}
          maxlength="60"
          autocomplete="off"
          placeholder={t('categories.name_example')}
          bind:value={desk.category.name}
        />
      {/snippet}
    </Field>
    {#if old}
      <div class="field">
        <p class="field__label">{t('categories.kind')}</p>
        <p>{@render kindText()}</p>
        <span class="field__hint">{t('categories.kind_hint')}</span>
      </div>
    {:else}
      <Choice
        name="category-kind"
        label={t('categories.kind')}
        value={draft.kind}
        options={[
          { value: 'expense', label: t('categories.kind_expense') },
          { value: 'income', label: t('categories.kind_income') },
        ]}
        onChange={(kind) => {
          desk.category.kind = kind;
          desk.category.parent = '';
        }}
      />
    {/if}
    <Field
      id="category-parent"
      label={t('categories.inside')}
      hint={t(children.length > 0 ? 'categories.has_children' : 'categories.inside_hint')}
    >
      {#snippet control(props)}
        <select {...props} disabled={children.length > 0} bind:value={desk.category.parent}>
          <option value="">{t('categories.top')}</option>
          {#each places as place (place.id)}
            <option value={place.id}>{place.name}</option>
          {/each}
        </select>
      {/snippet}
    </Field>
    {#if draft.parent}
      <p class="field__hint">{t('categories.mark_of_parent')}</p>
    {:else}
      <fieldset class="en-set">
        <legend class="field__label">{t('categories.mark')}</legend>
        <div class="ca-marks">
          {#each MARKS as mark (mark)}
            <label>
              <input
                type="radio"
                name="category-mark"
                value={mark}
                aria-label={t(`categories.mark_${mark}`)}
                bind:group={desk.category.mark}
              />
              <span><Svg svg={markOf({ mark }, 18)} /></span>
            </label>
          {/each}
        </div>
      </fieldset>
    {/if}
    {#if old}{@render about(old)}{/if}
    <Actions {desk}>
      <button class="btn" type="submit">
        {t(desk.failed ? 'entry.try_again' : old ? 'entry.save' : 'categories.add_button')}
      </button>
      {#if old}
        <div class="en-acts__row">
          <button
            class="btn btn--secondary"
            type="button"
            onclick={() => desk.show('merge-category', old.id)}
          >
            {t('categories.merge')}
          </button>
          {#if old.in_use}
            <button
              class="btn btn--secondary"
              type="button"
              onclick={() => desk.show('archive-category', old.id)}
            >
              {t('categories.archive')}
            </button>
          {:else}
            <button
              class="btn btn--danger"
              type="button"
              onclick={() => desk.show('delete-category', old.id)}
            >
              {t('entry.delete')}
            </button>
          {/if}
        </div>
      {/if}
    </Actions>
  </form>
{/if}

<!-- Making a category count as another one: into which, and what moves. -->
<script lang="ts">
  import type { Category } from '../../lib/api/client';
  import type { Desk } from '../../lib/entry/desk.svelte';
  import { itemState } from '../../lib/entry/draft';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import Actions from '../entry/Actions.svelte';
  import Choice from '../entry/Choice.svelte';
  import Field from '../entry/Field.svelte';
  import Head from '../entry/Head.svelte';
  import Options from './Options.svelte';

  let { desk, category }: { desk: Desk; category: Category } = $props();

  const { name } = $derived(category);
  const into = $derived(desk.categoryOf(desk.merge.into));
  const children = $derived(desk.categories.filter((one) => one.parent === category.id));
  const covering = $derived(
    desk.items.filter((item) => {
      const state = itemState(item, desk.start);
      return [state?.now, state?.next].some((one) => one?.categories.includes(category.id));
    }).length,
  );
  const without = (id: string) => id === category.id || children.some((one) => one.id === id);

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void desk.mergeCategory();
  }
</script>

<form class="en-form" novalidate onsubmit={submit}>
  <Head {desk} over={t('categories.merge')} title={t('categories.merge_ask', { name })} />
  <Field id="category-into" label={t('categories.into')} error={desk.errors.into}>
    {#snippet control(props)}
      <select
        {...props}
        value={desk.merge.into}
        onchange={(e) => (desk.merge = { into: e.currentTarget.value, children: 'top_level' })}
      >
        <option value="">{t('category.pick')}</option>
        <Options categories={desk.categories} kind={category.kind} {without} />
      </select>
    {/snippet}
  </Field>
  {#if children.length > 0 && into && into.parent === null}
    <Choice
      name="category-children"
      label={t('categories.children_go')}
      value={desk.merge.children}
      options={[
        { value: 'top_level', label: t('categories.children_top') },
        { value: 'under_target', label: t('categories.children_under', { into: into.name }) },
      ]}
      onChange={(go) => (desk.merge.children = go)}
    />
  {/if}
  <div class="en-fx" aria-live="polite">
    <p class="overline">{t('categories.what_moves')}</p>
    <dl class="mo-sum">
      <div>
        <dt>{t('categories.transactions')}</dt>
        <dd class="amount">{category.transactions}</dd>
      </div>
      <div>
        <dt>{t('crules.title')}</dt>
        <dd class="amount">{category.rules}</dd>
      </div>
      <div>
        <dt>{t('categories.plan_items')}</dt>
        <dd class="amount">{covering}</dd>
      </div>
      {#if children.length > 0}
        <div>
          <dt>{t('categories.children')}</dt>
          <dd class="amount">{tn('categories.children_count', children.length)}</dd>
        </div>
      {/if}
    </dl>
    {#if into}<p>{t('categories.merge_text', { name, into: into.name })}</p>{/if}
  </div>
  <Actions {desk}>
    <div class="en-acts__row">
      <button
        class="btn btn--secondary"
        type="button"
        onclick={() => desk.show('edit-category', category.id)}
      >
        {t('entry.keep')}
      </button>
      <button class="btn" type="submit">{t('categories.merge')}</button>
    </div>
  </Actions>
</form>

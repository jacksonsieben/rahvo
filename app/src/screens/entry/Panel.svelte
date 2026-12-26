<!--
  Where the forms and details of a screen go: the panel beside the list from
  1100 px, a dialog from 720 px and a bottom sheet on a phone. `modal` is for a
  form that floats over the list at every size.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import type { Api } from '../../lib/api/client';
  import type { Desk, Mode } from '../../lib/entry/desk.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import AccountForm from './AccountForm.svelte';
  import ItemDelete from './ItemDelete.svelte';
  import ItemForm from './ItemForm.svelte';
  import ItemSkip from './ItemSkip.svelte';
  import TransactionBetween from './TransactionBetween.svelte';
  import TransactionDelete from './TransactionDelete.svelte';
  import TransactionDetail from './TransactionDetail.svelte';
  import TransactionForm from './TransactionForm.svelte';
  import TransactionIgnore from './TransactionIgnore.svelte';
  import TransactionRefund from './TransactionRefund.svelte';
  import TransferUndo from './TransferUndo.svelte';
  import CategoryForm from '../categories/Form.svelte';
  import CategoryMerge from '../categories/Merge.svelte';
  import CategoryOffer from '../categories/OfferForm.svelte';
  import CategoryPicker from '../categories/Picker.svelte';
  import CategoryRemove from '../categories/Remove.svelte';
  import CategoryRuleForm from '../categories/RuleForm.svelte';
  import PickForSeveral from '../categories/PickForSeveral.svelte';
  import GroupForm from '../review/GroupForm.svelte';
  import CardForm from '../cards/CardForm.svelte';
  import InstalmentForm from '../cards/InstalmentForm.svelte';
  import PlanDetail from '../cards/PlanDetail.svelte';
  import PlanEnd from '../cards/PlanEnd.svelte';
  import SplitForm from '../cards/SplitForm.svelte';
  import RuleForm from '../review/RuleForm.svelte';

  let {
    api,
    desk,
    modes,
    modal = false,
    idle,
    onSee,
  }: {
    api: Api;
    desk: Desk;
    /** The panels this screen opens. */
    modes: readonly Mode[];
    modal?: boolean;
    /** Beside the list while nothing is open. */
    idle?: Snippet;
    /** Shows the transactions of a category. */
    onSee?: (category: string) => void;
  } = $props();

  const wide = new MediaQuery('(min-width: 1100px)');
  const beside = $derived(wide.current && !modal);
  const mode = $derived(desk.mode && modes.includes(desk.mode) ? desk.mode : null);

  let box = $state<HTMLElement>();

  const TARGETS = {
    field: 'input:not([type="radio"])',
    error: '[aria-invalid="true"]',
    panel: '[data-close]',
  };

  $effect(() => {
    const focus = desk.focus;
    if (focus && mode) box?.querySelector<HTMLElement>(TARGETS[focus.on])?.focus();
  });

  function keydown(event: KeyboardEvent) {
    if (mode && !beside && event.key === 'Escape') desk.leave();
  }
</script>

<svelte:window onkeydown={keydown} />

{#snippet body()}
  {#if mode === 'new-tx' || mode === 'edit-tx'}
    <TransactionForm {api} {desk} />
  {:else if mode === 'tx' && desk.transaction}
    <TransactionDetail {api} {desk} tx={desk.transaction} />
  {:else if mode === 'pick-category' && desk.transaction}
    <CategoryPicker {desk} tx={desk.transaction} />
  {:else if mode === 'offer-category' && desk.transaction}
    <CategoryOffer {api} {desk} tx={desk.transaction} />
  {:else if mode === 'pick-for-several'}
    <PickForSeveral {desk} />
  {:else if mode === 'category-group' && desk.openGroup}
    <GroupForm {api} {desk} group={desk.openGroup} />
  {:else if mode === 'edit-category-rule' && desk.openCategoryRule}
    <CategoryRuleForm {api} {desk} rule={desk.openCategoryRule} />
  {:else if mode === 'delete-tx' && desk.transaction}
    <TransactionDelete {api} {desk} tx={desk.transaction} />
  {:else if mode === 'ignore-tx' && desk.transaction}
    <TransactionIgnore {api} {desk} tx={desk.transaction} />
  {:else if mode === 'refund-tx' && desk.transaction}
    <TransactionRefund {desk} tx={desk.transaction} />
  {:else if mode === 'between-tx' && desk.transaction}
    <TransactionBetween {api} {desk} tx={desk.transaction} />
  {:else if mode === 'undo-transfer' && desk.transaction}
    <TransferUndo {api} {desk} tx={desk.transaction} />
  {:else if mode === 'split-tx'}
    <SplitForm {api} {desk} />
  {:else if mode === 'plan' && desk.plan}
    <PlanDetail {desk} plan={desk.plan} />
  {:else if mode === 'end-plan' && desk.plan}
    <PlanEnd {api} {desk} plan={desk.plan} />
  {:else if mode === 'correct-instalment' && desk.plan}
    <InstalmentForm {api} {desk} plan={desk.plan} />
  {:else if mode === 'new-rule' || (mode === 'edit-rule' && desk.openRule)}
    <RuleForm {desk} />
  {:else if mode === 'new-item' || mode === 'edit-item'}
    <ItemForm {api} {desk} />
  {:else if mode === 'delete-item' && desk.planItem}
    <ItemDelete {api} {desk} item={desk.planItem} />
  {:else if mode === 'skip-item' && desk.planItem}
    <ItemSkip {api} {desk} item={desk.planItem} />
  {:else if mode === 'new-account'}
    <AccountForm {desk} />
  {:else if mode === 'new-card' || mode === 'edit-card'}
    <CardForm {desk} />
  {:else if mode === 'new-category' || (mode === 'edit-category' && desk.openCategory)}
    <CategoryForm {desk} {onSee} />
  {:else if mode === 'merge-category' && desk.openCategory}
    <CategoryMerge {desk} category={desk.openCategory} />
  {:else if (mode === 'archive-category' || mode === 'delete-category') && desk.openCategory}
    <CategoryRemove {desk} category={desk.openCategory} />
  {/if}
{/snippet}

{#if !modal}
  <aside class="mo-aside en-aside" aria-label={t('entry.panel')}>
    {#if beside}
      {#if mode}
        <div bind:this={box}>{@render body()}</div>
      {:else}
        <div class="en-pad">{@render idle?.()}</div>
      {/if}
    {/if}
  </aside>
{/if}

{#if mode && !beside}
  <div
    class="sheet is-open en-sheet"
    class:en-modal={modal}
    role="dialog"
    aria-modal="true"
    aria-labelledby="entry-title"
  >
    <div class="sheet__scrim" aria-hidden="true" onclick={() => desk.leave()}></div>
    <div class="sheet__panel" bind:this={box}>
      <div class="sheet__grip"></div>
      {@render body()}
    </div>
  </div>
{/if}

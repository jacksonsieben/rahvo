<!--
  The bottom sheet: on a phone it slides up within thumb reach, on wider
  screens it is a centred dialog. The scrim, ✕ and Escape close it; focus goes
  in when it opens and back to where it was when it closes.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { t } from '../i18n/index.svelte';

  let {
    open = $bindable(false),
    title = '',
    id,
    class: cls = '',
    reading = false,
    header,
    children,
  }: {
    open?: boolean;
    title?: string;
    id: string;
    class?: string;
    /** Something to read from the top, not to fill in: focus stays on the sheet. */
    reading?: boolean;
    /** In place of the title: it must hold an element with the id `{id}-title`. */
    header?: Snippet;
    children: Snippet;
  } = $props();

  let panel = $state<HTMLElement>();
  let opener: HTMLElement | null = null;

  $effect(() => {
    if (!open || !panel) return;
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const field = reading
      ? null
      : panel.querySelector<HTMLElement>('input, a[href], button:not([data-close])');
    (field ?? panel).focus();
    return () => opener?.focus();
  });

  function close() {
    open = false;
  }

  function keydown(event: KeyboardEvent) {
    if (open && event.key === 'Escape') close();
  }
</script>

<svelte:window onkeydown={keydown} />

{#if open}
  <div class="sheet is-open {cls}" role="dialog" aria-modal="true" aria-labelledby="{id}-title">
    <div class="sheet__scrim" aria-hidden="true" onclick={close}></div>
    <div class="sheet__panel stack" bind:this={panel} tabindex="-1">
      <div class="sheet__grip"></div>
      <div class="row row--between">
        {#if header}{@render header()}{:else}<h2 id="{id}-title">{title}</h2>{/if}
        <button
          class="icon-btn"
          type="button"
          data-close
          aria-label={t('sheet.close')}
          onclick={close}
        >
          ✕
        </button>
      </div>
      {@render children()}
    </div>
  </div>
{/if}

<!--
  What is behind a figure. From 1100 px it lies over the other column, beside
  what was clicked, and moves nothing on the page; below that it is a bottom
  sheet.
-->
<script lang="ts">
  import { untrack, type Snippet } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { t } from '../../lib/i18n/index.svelte';

  let {
    over,
    label,
    paused = false,
    onClose,
    children,
  }: {
    /** The column to lie over. */
    over: HTMLElement | undefined;
    /** The id of its heading. */
    label: string;
    /** Something is open on top of it, which Escape closes first. */
    paused?: boolean;
    onClose: () => void;
    children: Snippet;
  } = $props();

  const wide = new MediaQuery('(min-width: 1100px)');
  let panel = $state<HTMLElement>();
  let box = $state.raw<{ left: number; width: number } | null>(null);
  const placed = $derived(wide.current ? box : null);

  function place() {
    box = over?.getBoundingClientRect() ?? null;
  }

  $effect(place);

  $effect(() => {
    const opener = document.activeElement;
    untrack(() => panel)?.focus({ preventScroll: true });
    return () => {
      if (opener instanceof HTMLElement) opener.focus({ preventScroll: true });
    };
  });

  function keydown(event: KeyboardEvent) {
    if (event.key === 'Escape' && !paused) onClose();
  }
</script>

<!-- In the capture phase: what is on top of it is still open then. -->
<svelte:window onresize={place} onkeydowncapture={keydown} />

<div
  class="sheet is-open mo-sheet an-sheet"
  role="dialog"
  aria-modal={!wide.current}
  aria-labelledby={label}
>
  <div class="sheet__scrim" aria-hidden="true" onclick={onClose}></div>
  <div
    class="sheet__panel mo-detail"
    bind:this={panel}
    tabindex="-1"
    style:left={placed && `${placed.left}px`}
    style:width={placed && `${placed.width}px`}
  >
    <div class="sheet__grip"></div>
    <button class="icon-btn an-close" type="button" aria-label={t('sheet.close')} onclick={onClose}>
      ✕
    </button>
    {@render children()}
  </div>
</div>

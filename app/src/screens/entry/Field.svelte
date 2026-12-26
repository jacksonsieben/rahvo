<!-- A label, its control, and under it what is wrong or a hint. -->
<script lang="ts" module>
  /** What the control needs to belong to its label and messages. */
  export interface ControlProps {
    id: string;
    'aria-invalid': 'true' | undefined;
    'aria-describedby': string | undefined;
    class: string;
  }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    id,
    label,
    hint,
    error,
    control,
  }: {
    id: string;
    label: string;
    hint?: string | undefined;
    error?: string | undefined;
    control: Snippet<[ControlProps]>;
  } = $props();

  const attributes = $derived<ControlProps>({
    id,
    'aria-invalid': error ? 'true' : undefined,
    'aria-describedby': error ? `${id}-error` : hint ? `${id}-hint` : undefined,
    class: error ? 'input input--error' : 'input',
  });
</script>

<div class="field">
  <label class="field__label" for={id}>{label}</label>
  {@render control(attributes)}
  {#if error}
    <span class="field__error" id="{id}-error">{error}</span>
  {:else if hint}
    <span class="field__hint" id="{id}-hint">{hint}</span>
  {/if}
</div>

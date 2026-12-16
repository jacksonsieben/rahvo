<!-- A password with a button that shows it while you type. -->
<script lang="ts">
  import { t } from '../i18n/index.svelte';
  import Icon from './Icon.svelte';

  let {
    value = $bindable(''),
    id,
    autocomplete,
    hint,
    label = t('auth.password'),
  }: {
    value?: string;
    id: string;
    autocomplete: 'current-password' | 'new-password';
    hint?: string;
    label?: string;
  } = $props();

  let shown = $state(false);
</script>

<div class="field">
  <label class="field__label" for={id}>{label}</label>
  <div class="field__control">
    <input
      class="input input--with-btn"
      {id}
      type={shown ? 'text' : 'password'}
      {autocomplete}
      required
      bind:value
      aria-describedby={hint ? `${id}-hint` : undefined}
    />
    <button
      class="icon-btn"
      type="button"
      aria-label={shown ? t('auth.hide_password') : t('auth.show_password')}
      aria-pressed={shown}
      onclick={() => (shown = !shown)}
    >
      <Icon name="eye" />
    </button>
  </div>
  {#if hint}<span class="field__hint" id="{id}-hint">{hint}</span>{/if}
</div>

<!-- From which month on: the open one or the next. -->
<script lang="ts">
  import type { Desk } from '../../lib/entry/desk.svelte';
  import type { When } from '../../lib/entry/draft';

  let {
    desk,
    legend,
    options,
  }: {
    desk: Desk;
    legend: string;
    options: { value: When; label: string; text: string }[];
  } = $props();
</script>

<fieldset class="en-set">
  <legend class="field__label">{legend}</legend>
  <div class="en-radio">
    {#each options as option (option.value)}
      <label>
        <input type="radio" name="entry-when" value={option.value} bind:group={desk.item.when} />
        <span><b>{option.label}</b><span>{option.text}</span></span>
      </label>
    {/each}
  </div>
</fieldset>

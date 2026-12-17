<!-- A few choices side by side, one of them taken. -->
<script lang="ts" generics="T extends string">
  let {
    value,
    name,
    label,
    options,
    onChange,
  }: {
    value: T;
    name: string;
    label: string;
    options: { value: T; label: string }[];
    onChange: (value: T) => void;
  } = $props();
</script>

<div class="seg mo-seg" role="radiogroup" aria-label={label}>
  {#each options as option (option.value)}
    <label>
      <input
        type="radio"
        {name}
        value={option.value}
        checked={option.value === value}
        onchange={() => onChange(option.value)}
      />
      <span>{option.label}</span>
    </label>
  {/each}
</div>

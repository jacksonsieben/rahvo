<!-- A figure with no value yet: three unlit dashes. -->
<script lang="ts">
  import { text } from '../dm';
  import { t } from '../i18n/index.svelte';
  import Svg from './Svg.svelte';

  let { size = 'hero' }: { size?: 'hero' | 'md' } = $props();
</script>

<span
  class="figure figure--empty"
  class:figure--hero={size === 'hero'}
  class:figure--md={size === 'md'}
  role="img"
  aria-label={t('month.no_value')}
>
  <span class="figure__int">
    <Svg
      svg={text('———', { height: size === 'md' ? '28px' : '44px', ghost: true, shape: 'square' })}
    />
  </span>
</span>

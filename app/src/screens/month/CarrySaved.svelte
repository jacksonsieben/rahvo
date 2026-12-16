<!-- Says what the choice just made did, with the way back to it. -->
<script lang="ts">
  import type { ClosedPeriod, Month } from '../../lib/api/client';
  import { t } from '../../lib/i18n/index.svelte';
  import { carryOutcome } from '../../lib/month/text';
  import Signal from './Signal.svelte';

  let {
    previous,
    month,
    currency,
    onCarry,
    onClose,
  }: {
    previous: ClosedPeriod;
    month: Month;
    currency: string;
    onCarry: () => void;
    onClose: () => void;
  } = $props();

  const text = $derived(
    carryOutcome(
      month,
      previous,
      previous.carry.kind,
      Math.abs(month.cascade.carried_minor ?? 0),
      currency,
    ),
  );
</script>

<Signal title={t('month.carry_saved')} {text} warn={false}>
  {#snippet actions()}
    <button class="mo-act" type="button" onclick={onCarry}>{t('month.carry_again')}</button>
    <button class="mo-act" type="button" onclick={onClose}>{t('month.carry_ok')}</button>
  {/snippet}
</Signal>

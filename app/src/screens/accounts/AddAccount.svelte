<!--
  What to add: a bank, a Trading 212 account, an Edenred meal card, or one or a card kept by hand. What this
  server can't connect stays in the list and says why.
-->
<script lang="ts">
  import type { OpenBankingStatus } from '../../lib/api/client';
  import { t } from '../../lib/i18n/index.svelte';
  import { TINT } from '../../lib/dm';
  import { mark } from '../../lib/month/cascade';
  import Icon from '../../lib/ui/Icon.svelte';
  import Sheet from '../../lib/ui/Sheet.svelte';
  import Svg from '../../lib/ui/Svg.svelte';

  let {
    open = $bindable(false),
    status,
    onBank,
    onTrading212,
    onEdenred,
    onByHand,
    onCard,
  }: {
    open?: boolean;
    /** What this server can connect; unknown until it answers. */
    status: OpenBankingStatus | undefined;
    onBank: () => void;
    onTrading212: () => void;
    onEdenred: () => void;
    onByHand: () => void;
    onCard: () => void;
  } = $props();

  function pick(next: () => void) {
    open = false;
    next();
  }
</script>

<Sheet bind:open id="add-account" title={t('accounts.add_title')}>
  <div class="card card--flush">
    <ul class="list">
      <li>
        <button
          class="lrow"
          type="button"
          disabled={!status?.configured}
          onclick={() => pick(onBank)}
        >
          <span class="lrow__lead" aria-hidden="true">BK</span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('accounts.add_bank')}</span>
            <span class="lrow__meta d-block">
              {t(status?.configured === false ? 'accounts.add_bank_off' : 'accounts.add_bank_text')}
            </span>
          </span>
          <Icon name="chevron" class="lrow__chev" />
        </button>
      </li>
      <li>
        <button
          class="lrow"
          type="button"
          disabled={!status?.trading212}
          onclick={() => pick(onTrading212)}
        >
          <span class="lrow__lead" aria-hidden="true">T2</span>
          <span class="lrow__body">
            <span class="lrow__title d-block">Trading 212</span>
            <span class="lrow__meta d-block">
              {t(status?.trading212 === false ? 'accounts.add_t212_off' : 'accounts.add_t212_text')}
            </span>
          </span>
          <Icon name="chevron" class="lrow__chev" />
        </button>
      </li>
      <li>
        <button
          class="lrow"
          type="button"
          disabled={!status?.edenred}
          onclick={() => pick(onEdenred)}
        >
          <span class="lrow__lead" aria-hidden="true">ER</span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('accounts.add_edenred')}</span>
            <span class="lrow__meta d-block">
              {t(
                status?.edenred === false
                  ? 'accounts.add_edenred_off'
                  : 'accounts.add_edenred_text',
              )}
            </span>
          </span>
          <Icon name="chevron" class="lrow__chev" />
        </button>
      </li>
      <li>
        <button class="lrow" type="button" onclick={() => pick(onByHand)}>
          <span class="lrow__lead"><Svg svg={mark('square', TINT.square)} /></span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('accounts.kept')}</span>
            <span class="lrow__meta d-block">
              {t(status?.edenred ? 'accounts.add_cash_text' : 'accounts.add_hand_text')}
            </span>
          </span>
          <Icon name="chevron" class="lrow__chev" />
        </button>
      </li>
      <li>
        <button class="lrow" type="button" onclick={() => pick(onCard)}>
          <span class="lrow__lead"><Svg svg={mark('square', 'var(--ink)')} /></span>
          <span class="lrow__body">
            <span class="lrow__title d-block">{t('cards.add_card')}</span>
            <span class="lrow__meta d-block">{t('cards.add_text')}</span>
          </span>
          <Icon name="chevron" class="lrow__chev" />
        </button>
      </li>
    </ul>
  </div>
</Sheet>

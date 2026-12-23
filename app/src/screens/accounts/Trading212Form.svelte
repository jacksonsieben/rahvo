<!--
  A Trading 212 key: how to make one, and the form that gives it to Rahvo. The
  server tries everything it will read before it stores the key, so what is
  wrong shows here: the key, or the permission it lacks. The same form replaces
  the key of a connection.
-->
<script lang="ts">
  import { tick } from 'svelte';
  import {
    ApiError,
    type Api,
    type Connection,
    type Trading212Environment,
  } from '../../lib/api/client';
  import { isoDay } from '../../lib/dates';
  import { TINT } from '../../lib/dm';
  import { errorText } from '../../lib/errors';
  import { t } from '../../lib/i18n/index.svelte';
  import { mark } from '../../lib/month/cascade';
  import { missingScope, SCOPES, scopeName } from '../../lib/trading212';
  import ErrorBanner from '../../lib/ui/ErrorBanner.svelte';
  import Sheet from '../../lib/ui/Sheet.svelte';
  import Svg from '../../lib/ui/Svg.svelte';
  import Choice from '../entry/Choice.svelte';
  import Field from '../entry/Field.svelte';

  let {
    open = $bindable(false),
    api,
    replacing = null,
    onDone,
  }: {
    open?: boolean;
    api: Api;
    /** The connection that gets another key; null makes a new one. */
    replacing?: Connection | null;
    onDone: (connection: Connection) => void;
  } = $props();

  const NAME = 'Trading 212 Invest';

  let key = $state('');
  let secret = $state('');
  let expires = $state('');
  let environment = $state<Trading212Environment>('live');
  let name = $state(NAME);
  let busy = $state(false);
  let failure = $state<unknown>(null);
  /** Something required was left empty. */
  let checked = $state(false);

  // Neither the key nor the secret stays in the page once the form is closed.
  $effect(() => {
    if (open) return;
    key = secret = expires = '';
    environment = 'live';
    name = NAME;
    failure = null;
    checked = false;
  });

  const code = $derived(failure instanceof ApiError ? failure.code : undefined);
  const lacks = $derived(missingScope(code));
  const refused = $derived(code === 'trading212_key_refused');
  const message = $derived(
    lacks ? t('t212.missing_form', { permission: scopeName(lacks) }) : errorText(failure),
  );
  /** Said under its field, and not on top. */
  const inField = $derived(code === 'key_date_passed' || code === 'name_missing');

  const errors = $derived({
    key: checked && !key.trim() ? t('t212.key_missing') : refused ? t('t212.key_check') : undefined,
    secret:
      checked && !secret.trim()
        ? t('t212.secret_missing')
        : refused
          ? t('t212.secret_check')
          : undefined,
    expires: code === 'key_date_passed' ? errorText(failure) : undefined,
    name:
      (checked && !replacing && !name.trim()) || code === 'name_missing'
        ? t('error.name_missing')
        : undefined,
  });

  let form = $state<HTMLFormElement>();

  /** The button is at the end of a long form, and what went wrong at its start. */
  async function showProblem() {
    await tick();
    form
      ?.querySelector('[role="alert"], [aria-invalid="true"]')
      ?.scrollIntoView?.({ block: 'center' });
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    checked = true;
    failure = null;
    if (!key.trim() || !secret.trim() || (!replacing && !name.trim())) {
      void showProblem();
      return;
    }
    busy = true;
    const given = { key: key.trim(), secret: secret.trim(), expires_on: expires || null };
    try {
      const connection = replacing
        ? await api.replaceTrading212Key(replacing.id, given)
        : await api.connectTrading212({ ...given, environment, name: name.trim() });
      open = false;
      onDone(connection);
    } catch (e) {
      failure = e;
      void showProblem();
    } finally {
      busy = false;
    }
  }
</script>

<Sheet
  bind:open
  id="trading212-form"
  reading={!replacing}
  title={t(replacing ? 't212.replace' : 't212.connect')}
>
  <form
    bind:this={form}
    class="stack"
    novalidate
    onsubmit={submit}
    aria-busy={busy ? 'true' : undefined}
  >
    {#if failure && !inField}<ErrorBanner {message} />{/if}
    {#if replacing}
      <p class="small muted">{t('t212.replace_text')}</p>
    {:else}
      <ol class="iv-steps">
        <li>{t('t212.how_make')}</li>
        <li>
          {t('t212.how_permissions')}
          <ul class="iv-scopes">
            {#each SCOPES as scope (scope)}
              <li class:iv-scope--bad={lacks === scope}>
                <Svg
                  svg={lacks === scope
                    ? mark('diamond', TINT.diamond)
                    : mark('ring', 'var(--ink-2)')}
                />
                <span>{scopeName(scope)}</span>
                {#if lacks === scope}<b class="iv-scope__why">{t('t212.not_allowed')}</b>{/if}
              </li>
            {/each}
          </ul>
        </li>
        <li>{t('t212.how_address')}</li>
        <li>{t('t212.how_copy')}</li>
      </ol>
    {/if}
    <Field id="t212-key" label={t('t212.key')} error={errors.key}>
      {#snippet control(props)}
        <input
          {...props}
          autocomplete="off"
          autocapitalize="off"
          spellcheck="false"
          maxlength="512"
          bind:value={key}
        />
      {/snippet}
    </Field>
    <Field
      id="t212-secret"
      label={t('t212.secret')}
      hint={t('t212.secret_hint')}
      error={errors.secret}
    >
      {#snippet control(props)}
        <input {...props} type="password" autocomplete="off" maxlength="512" bind:value={secret} />
      {/snippet}
    </Field>
    <Field
      id="t212-expires"
      label={t('t212.expires_optional')}
      hint={t('t212.expires_hint')}
      error={errors.expires}
    >
      {#snippet control(props)}
        <input {...props} type="date" min={isoDay(new Date())} bind:value={expires} />
      {/snippet}
    </Field>
    {#if !replacing}
      <div class="field">
        <span class="field__label">{t('t212.money')}</span>
        <Choice
          name="t212-environment"
          label={t('t212.money')}
          value={environment}
          options={[
            { value: 'live', label: t('t212.live') },
            { value: 'demo', label: t('t212.demo_practice') },
          ]}
          onChange={(value) => (environment = value)}
        />
        <span class="field__hint">{t('t212.demo_hint')}</span>
      </div>
      <Field id="t212-name" label={t('t212.name')} hint={t('t212.name_hint')} error={errors.name}>
        {#snippet control(props)}
          <input {...props} maxlength="80" autocomplete="off" bind:value={name} />
        {/snippet}
      </Field>
    {/if}
    <button class="btn btn--block" type="submit" disabled={busy}>
      {t(busy ? 't212.checking' : replacing ? 't212.check_replace' : 't212.check_connect')}
    </button>
  </form>
</Sheet>

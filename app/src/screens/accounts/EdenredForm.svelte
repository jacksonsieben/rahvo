<!--
  Connecting an Edenred meal card, or signing one in again, in three steps: the
  e-mail and password, the code Edenred e-mails, and the PIN of its app. The
  server holds what the steps share for 10 minutes; closing the form drops it.
  A new card ends in a last page, with how far its first sync is.
-->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { mealCardQuery } from '../../lib/address';
  import {
    ApiError,
    type Account,
    type Api,
    type Connection,
    type EdenredConnected,
  } from '../../lib/api/client';
  import { TINT } from '../../lib/dm';
  import { errorText } from '../../lib/errors';
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { mark } from '../../lib/month/cascade';
  import { amount } from '../../lib/month/text';
  import { navigate } from '../../lib/router.svelte';
  import Sheet from '../../lib/ui/Sheet.svelte';
  import Svg from '../../lib/ui/Svg.svelte';
  import Field from '../entry/Field.svelte';

  let {
    open = $bindable(false),
    api,
    renews = null,
    connections = [],
    accounts = [],
    onDone,
  }: {
    open?: boolean;
    api: Api;
    /** The connection that signs in again; null connects a new login. */
    renews?: Connection | null;
    /** With `accounts`, how far the first sync is, for the last page. */
    connections?: readonly Connection[];
    accounts?: readonly Account[];
    onDone: (made: EdenredConnected) => void;
  } = $props();

  const STEPS = ['ed.step_login', 'ed.step_code', 'ed.step_pin'] as const;
  /** What ends the setup at the server: only starting again helps. */
  const ENDS: readonly (string | undefined)[] = [
    'edenred_setup_lost',
    'setup_not_found',
    'edenred_pin_challenge',
    'edenred_no_card',
    'edenred_other_login',
  ];

  let step = $state<1 | 2 | 3 | 4>(1);
  let email = $state('');
  let password = $state('');
  let code = $state('');
  let pin = $state('');
  /** The setup at the server; not on screen, so not a state. */
  let setup: string | null = null;
  let sentTo = $state('');
  let resent = $state(false);
  let busy = $state(false);
  let failure = $state<unknown>(null);
  /** The setup is over at the server. */
  let ended = $state(false);
  /** Something required was left empty. */
  let checked = $state(false);
  let made = $state.raw<EdenredConnected | null>(null);
  let form = $state<HTMLFormElement>();

  /** Which time the form is open: an answer to an earlier one changes nothing. */
  let times = 0;

  // What was typed never outlives the form, here nor at the server.
  $effect(() => {
    if (!open) return;
    untrack(() => (email = renews?.edenred?.email ?? ''));
    return () => {
      times += 1;
      if (setup) drop(setup);
      email = password = code = pin = sentTo = '';
      step = 1;
      setup = made = failure = null;
      busy = checked = ended = resent = false;
    };
  });

  function drop(id: string) {
    api.cancelEdenred(id).catch(() => {
      // It ends by itself in 10 minutes.
    });
  }

  const errorCode = $derived(failure instanceof ApiError ? failure.code : undefined);
  const refused = $derived(errorCode === 'edenred_credentials');

  const errors = $derived({
    email:
      checked && !email.includes('@')
        ? t('error.email_invalid')
        : refused
          ? t('ed.email_check')
          : undefined,
    password:
      checked && !password
        ? t('ed.password_missing')
        : refused
          ? t('ed.password_check')
          : undefined,
    code:
      checked && !code.trim()
        ? t('ed.code_missing')
        : errorCode === 'edenred_code' || errorCode === 'edenred_code_expired'
          ? errorText(failure)
          : undefined,
    pin:
      checked && !pin.trim()
        ? t('ed.pin_missing')
        : errorCode === 'edenred_pin'
          ? errorText(failure)
          : undefined,
  });

  /** What went wrong, on top: unless its field says it. */
  const problem = $derived.by(() => {
    if (!failure) return null;
    switch (errorCode) {
      case 'edenred_code':
      case 'edenred_code_expired':
      case 'edenred_pin':
        return null;
      case 'edenred_credentials':
        return { warn: false, title: t('ed.refused'), text: t('ed.refused_text') };
      case 'edenred_unavailable':
        return { warn: true, title: t('ed.down'), text: t('ed.down_text') };
      case 'edenred_setup_lost':
      case 'setup_not_found':
        return { warn: false, title: t('ed.lost'), text: t('ed.lost_text') };
      case 'edenred_other_login':
        return { warn: false, title: t('ed.other'), text: t('ed.other_text') };
      default:
        return { warn: false, title: '', text: errorText(failure) };
    }
  });

  /** To what is wrong, or to the first field of a step. */
  async function show(what: 'problem' | 'step') {
    await tick();
    if (what === 'step') {
      form?.querySelector<HTMLElement>('input')?.focus();
      return;
    }
    const field = form?.querySelector<HTMLElement>('[aria-invalid="true"]');
    field?.focus();
    (form?.querySelector('[role="alert"]') ?? field)?.scrollIntoView?.({ block: 'center' });
  }

  function goTo(next: 1 | 2 | 3) {
    step = next;
    failure = null;
    checked = ended = resent = false;
    void show('step');
  }

  /** Asks Edenred through the server. `ends` says whether a failure ends the setup. */
  async function ask<T>(
    work: () => Promise<T>,
    done: (answer: T) => void,
    ends: (code: string | undefined) => boolean = () => false,
  ) {
    const mine = times;
    busy = true;
    failure = null;
    resent = false;
    try {
      const answer = await work();
      if (mine === times) busy = false;
      done(answer);
    } catch (e) {
      if (mine !== times) return;
      busy = false;
      failure = e;
      const why = e instanceof ApiError ? e.code : undefined;
      if (ENDS.includes(why) || ends(why)) {
        ended = true;
        setup = null;
      }
      void show('problem');
    }
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    if (ended) {
      code = pin = '';
      goTo(1);
      return;
    }
    checked = true;
    failure = null;
    if (step === 1) return login();
    if (step === 2) return check();
    return finish();
  }

  function login() {
    if (errors.email || errors.password) return void show('problem');
    const mine = times;
    void ask(
      () =>
        api.startEdenred({
          email: email.trim(),
          password,
          ...(renews && { connection_id: renews.id }),
        }),
      (answer) => {
        // Closed meanwhile: nobody goes on with it.
        if (mine !== times) return drop(answer.setup_id);
        setup = answer.setup_id;
        sentTo = answer.sent_to;
        code = '';
        goTo(2);
      },
    );
  }

  function check() {
    if (errors.code) return void show('problem');
    const [id, mine] = [setup, times];
    if (!id) return;
    void ask(
      () => api.giveEdenredCode(id, { code: code.trim() }),
      () => {
        if (mine === times) goTo(3);
      },
      (why) => why === 'edenred_changed' || why === 'edenred_locked',
    );
  }

  function resend() {
    const [id, mine] = [setup, times];
    if (!id || busy) return;
    checked = false;
    void ask(
      () => api.resendEdenredCode(id),
      (answer) => {
        if (mine !== times) return;
        sentTo = answer.sent_to;
        code = '';
        resent = true;
        void show('step');
      },
      // Any answer but "wait" ended it: the server had to start over.
      (why) => why !== undefined && why !== 'edenred_setup_busy',
    );
  }

  function finish() {
    if (errors.pin) return void show('problem');
    const [id, mine, again] = [setup, times, renews !== null];
    if (!id) return;
    void ask(
      () => api.giveEdenredPin(id, { pin: pin.trim() }),
      (answer) => {
        // Even if the form was closed meanwhile, the card is connected.
        if (mine === times) {
          setup = null;
          if (again) open = false;
          else {
            made = answer;
            password = pin = code = '';
            step = 4;
          }
        }
        onDone(answer);
      },
    );
  }

  const connection = $derived(connections.find(({ id }) => id === made?.connection_id));
  const synced = $derived(Boolean(connection?.synced_at));
  const notRead = $derived(!synced && Boolean(connection?.last_error));
  const first = $derived.by(() => {
    const ids = made?.accounts.map(({ id }) => id) ?? [];
    const mine = accounts.filter(({ id }) => ids.includes(id));
    const waiting = t(notRead ? 'ed.not_read' : 'ed.reading');
    const state = synced ? 'done' : notRead ? 'failed' : 'running';
    return [
      { state: 'done', name: t('ed.first_pin'), text: t('ed.first_pin_text') },
      {
        state,
        name: t('ed.balance'),
        text: synced
          ? mine.map((one) => amount(one.balance_minor ?? 0, one.currency)).join(' · ')
          : waiting,
      },
      {
        state,
        name: t('ed.movements'),
        text: synced
          ? t('sync.run_new', { count: mine.reduce((sum, one) => sum + one.transactions, 0) })
          : waiting,
      },
    ] as const;
  });

  const MARK = {
    done: mark('square', TINT.circle),
    running: mark('half', TINT.half),
    failed: mark('diamond', TINT.diamond),
    waiting: mark('ring', 'var(--ink-3)'),
  };
</script>

{#snippet stepper()}
  <ol class="ed-steps" aria-label={t('ed.step_of', { step: Math.min(step, 3) })}>
    {#each STEPS as name, i (name)}
      {@const is = i + 1 < step ? 'done' : i + 1 === step ? 'running' : 'waiting'}
      <li class="ed-step ed-step--{is}" aria-current={is === 'running' ? 'step' : undefined}>
        <Svg svg={MARK[is]} />
        <span>{i + 1} · {t(name)}</span>
      </li>
    {/each}
  </ol>
{/snippet}

<Sheet
  bind:open
  id="edenred-form"
  title={t(made ? 'ed.connected' : renews ? 'ed.reauth' : 'ed.connect')}
>
  {@render stepper()}
  {#if made}
    {@const [only] = made.accounts}
    <div class="banner mo-signal" role="status">
      <span class="mo-signal__mark"><Svg svg={mark('circle', TINT.circle)} /></span>
      <div class="grow"><b>{t('ed.let_in')}</b> {tn('ed.found', made.accounts.length)}</div>
    </div>
    <div class="card card--flush">
      <ul class="list">
        {#each made.accounts as card (card.id)}
          <li class="lrow">
            <span class="lrow__lead iv-tk" aria-hidden="true">ER</span>
            <span class="lrow__body">
              <span class="lrow__title d-block">{card.name}</span>
              <span class="lrow__meta d-block">{t('ed.meal_card')}</span>
            </span>
            <span class="lrow__trail">
              <span class="chip chip--ok">{t(card.existing ? 'ed.existing' : 'ed.added')}</span>
            </span>
          </li>
        {/each}
        {#each made.unsupported as card, i (i)}
          <li class="lrow">
            <span class="lrow__lead"><Svg svg={mark('ring', 'var(--ink-3)')} /></span>
            <span class="lrow__body">
              <span class="lrow__title d-block">
                {card.product}{card.number_end ? ` · •••• ${card.number_end}` : ''}
              </span>
              <span class="lrow__meta d-block">{t('ed.unsupported')}</span>
            </span>
          </li>
        {/each}
      </ul>
    </div>
    <section class="stack-sm" aria-labelledby="ed-first">
      <h3 class="overline" id="ed-first">{t('ed.first_sync')}</h3>
      <ol class="iv-runs">
        {#each first as part (part.name)}
          <li class="iv-run iv-run--{part.state}">
            <Svg svg={MARK[part.state]} />
            <span><b>{part.name}</b><span>{part.text}</span></span>
          </li>
        {/each}
      </ol>
    </section>
    <p class="small muted">{t('ed.first_text')}</p>
    <div class="en-acts__row">
      <button class="btn btn--secondary" type="button" onclick={() => (open = false)}>
        {t('sheet.close')}
      </button>
      {#if only}
        {@const query = mealCardQuery(only.id)}
        <a class="btn" href="/meal-card{query}" onclick={(e) => navigate(e, '/meal-card', query)}>
          {t('ed.open_account')}
        </a>
      {/if}
    </div>
  {:else}
    <form
      bind:this={form}
      class="stack"
      novalidate
      onsubmit={submit}
      aria-busy={busy ? 'true' : undefined}
    >
      {#if problem}
        <div class="banner mo-signal banner--{problem.warn ? 'warn' : 'bad'}" role="alert">
          <span class="mo-signal__mark">
            <Svg
              svg={problem.warn ? mark('half', 'currentColor') : mark('diamond', 'currentColor')}
            />
          </span>
          <div class="grow">
            {#if problem.title}<b>{problem.title}</b>{/if}
            {problem.text}
          </div>
        </div>
      {/if}
      {#if step === 1}
        {#if renews}
          <div class="ed-note">
            <p>
              {#if renews.status === 'reauth_required' && renews.last_error !== 'key_lost'}
                <b>{t('ed.reauth_why')}</b> {t('ed.reauth_why_text')}
              {/if}
              {t('ed.reauth_stays')}
            </p>
            <p>{t('ed.reauth_same')}</p>
          </div>
        {:else}
          <div class="ed-note">
            <p><b>{t('ed.unofficial')}</b> {t('ed.unofficial_text')}</p>
            <p><b>{t('ed.keeps')}</b> {t('ed.keeps_text')}</p>
          </div>
        {/if}
        <Field id="ed-email" label={t('ed.email')} error={errors.email}>
          {#snippet control(props)}
            <input
              {...props}
              type="email"
              autocomplete="off"
              autocapitalize="off"
              spellcheck="false"
              maxlength="512"
              bind:value={email}
            />
          {/snippet}
        </Field>
        <Field
          id="ed-password"
          label={t('ed.password')}
          hint={t('ed.password_hint')}
          error={errors.password}
        >
          {#snippet control(props)}
            <input
              {...props}
              type="password"
              autocomplete="off"
              maxlength="512"
              bind:value={password}
            />
          {/snippet}
        </Field>
      {:else if step === 2}
        <p class="small">{t('ed.sent_to')} <b>{sentTo}</b>. {t('ed.sent_text')}</p>
        <Field id="ed-code" label={t('ed.step_code')} error={errors.code}>
          {#snippet control(props)}
            <input
              {...props}
              class="{props.class} input--code"
              inputmode="numeric"
              autocomplete="one-time-code"
              maxlength="32"
              disabled={ended}
              bind:value={code}
            />
          {/snippet}
        </Field>
        {#if !ended}
          <p class="small muted">
            {t('ed.no_email')}
            <button class="mo-act" type="button" disabled={busy} onclick={resend}>
              {t('ed.resend')}
            </button>
          </p>
        {/if}
        <p class="small" role="status">{resent ? t('ed.resent') : ''}</p>
      {:else}
        <p class="small">{t('ed.pin_text')}</p>
        <Field id="ed-pin" label={t('ed.pin')} hint={t('ed.pin_hint')} error={errors.pin}>
          {#snippet control(props)}
            <input
              {...props}
              type="password"
              inputmode="numeric"
              autocomplete="off"
              maxlength="32"
              disabled={ended}
              bind:value={pin}
            />
          {/snippet}
        </Field>
      {/if}
      <div class="en-acts__row">
        {#if step === 2 && !ended}
          <button class="btn btn--secondary" type="button" disabled={busy} onclick={() => goTo(1)}>
            {t('entry.back')}
          </button>
        {/if}
        <button class="btn" type="submit" disabled={busy}>
          {#if busy}
            {t('ed.asking')}
          {:else if ended}
            {t('ed.restart')}
          {:else if step === 1}
            {t('ed.send_code')}
          {:else if step === 2}
            {t('ed.check_code')}
          {:else}
            {t(renews ? 'ed.do_reauth' : 'ed.do_connect')}
          {/if}
        </button>
      </div>
    </form>
  {/if}
</Sheet>

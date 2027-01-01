import { NOTHING_AHEAD } from './screens/plan/fixture';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import App from './App.svelte';
import {
  Api,
  type Account,
  type Bank,
  type Connection,
  type Me,
  type SignInProvider,
  type SyncRun,
} from './lib/api/client';
import { setLocale } from './lib/i18n/index.svelte';
import { setHideAmounts } from './lib/prefs.svelte';
import { go } from './lib/router.svelte';

const ALEX: Me = {
  id: '00000000-0000-4000-8000-000000000001',
  name: 'Alex Doe',
  email: 'alex@example.com',
  initials: 'AD',
  is_admin: true,
  signed_in_with: null,
  email_confirmation: null,
};

/** A code was just sent: another waits a minute. */
const SENT = { can_send: true, code_sent: true, resend_in_seconds: 60 };

/** Signed up a moment ago: no code sent yet. */
const UNCONFIRMED: Me = {
  ...ALEX,
  is_admin: false,
  email_confirmation: { can_send: true, code_sent: false, resend_in_seconds: 0 },
};

const error = (status: number, code: string) =>
  Response.json({ error: { code, message: code } }, { status });

/**
 * A server in memory: who is signed in, whether it needs its first account and
 * whether sign-up is open. Answers like the API does.
 */
function server(
  state: {
    me?: Me | null;
    needed?: boolean;
    signUpOpen?: boolean;
    providers?: SignInProvider[];
    version?: string;
    /** Whether the server can connect banks. */
    openBanking?: boolean;
    /** Whether it can connect Trading 212. */
    trading212?: boolean;
    banks?: Bank[];
    connections?: Connection[];
    accounts?: Account[];
    /** What a sync of any connection brings. */
    runs?: SyncRun[];
  } = {},
) {
  let me = state.me ?? null;
  let accounts = state.accounts ?? [];
  let connections = state.connections ?? [];
  let runs: SyncRun[] = [];
  const needed = state.needed ?? false;
  const calls: { method: string; path: string; body?: unknown }[] = [];
  /** The apps get a token in a header, as the API gives them one. */
  const token = (init?: RequestInit) =>
    init?.credentials === 'omit' ? { headers: { 'Rahvo-Session': 'token-1' } } : {};
  const fetchFn = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const path = String(input);
    const method = init?.method ?? 'GET';
    const body = init?.body ? (JSON.parse(String(init.body)) as Record<string, string>) : undefined;
    calls.push({ method, path, body });
    const account = /^\/api\/accounts\/([^/]+)(\/merge)?$/.exec(path);
    const syncing = /^\/api\/connections\/([^/]+)\/(runs|sync)$/.exec(path);
    if (me && syncing?.[2] === 'runs') return Response.json(runs);
    if (me && syncing?.[2] === 'sync') {
      const id = syncing[1];
      const again = connections.find((c) => c.id === id)?.sync_again_at;
      if (again) return error(429, 'sync_too_soon');
      runs = [...(state.runs ?? []), ...runs];
      connections = connections.map((c) =>
        c.id === id
          ? { ...c, synced_at: '2026-12-14T11:59:00Z', sync_again_at: '2999-01-01T00:14:00Z' }
          : c,
      );
      return Response.json(runs);
    }
    const consent = /^\/api\/connections\/([^/]+?)(?:\/(renew|snooze|data))?$/.exec(path);
    if (me && consent && method !== 'GET') {
      const [, id, what] = consent;
      const set = (change: Partial<Connection>) => {
        connections = connections.map((c) => (c.id === id ? { ...c, ...change } : c));
      };
      if (what === 'renew') {
        return Response.json({ url: 'https://bank.example.com/authorize?id=2' });
      }
      if (what === 'snooze') set({ warning: false });
      if (what === 'data') {
        connections = connections.filter((c) => c.id !== id);
        accounts = accounts.filter((a) => a.connection_id !== id);
      }
      if (!what) set({ status: 'revoked', removed: true, stopped_at: '2026-12-14T11:00:00Z' });
      return new Response(null, { status: 204 });
    }
    if (me && account && method === 'PATCH') {
      accounts = accounts.map((a) => (a.id === account[1] ? { ...a, ...body } : a));
      return Response.json(accounts.find((a) => a.id === account[1]));
    }
    if (me && account && method === 'POST' && account[2]) {
      const synced = accounts.find((a) => a.id === account[1]);
      const hand = body?.['manual_account_id'];
      accounts = accounts
        .filter((a) => a.id !== synced?.id)
        .map((a) =>
          a.id === hand
            ? { ...a, by_hand: false, connection_id: synced?.connection_id ?? null }
            : a,
        );
      return Response.json(accounts.find((a) => a.id === hand));
    }
    switch (
      `${method} ${path.replace(/^https:\/\/rahvo\.example\.com/, '').replace(/\?.*$/, '')}`
    ) {
      case 'GET /health':
        return Response.json({ status: 'ok', version: state.version ?? '0.1.0' });
      case 'GET /api/me':
        return me ? Response.json(me) : error(401, 'unauthorized');
      case 'GET /api/month':
        return me
          ? Response.json({ today: '2026-12-14', currency: 'EUR', month: null })
          : error(401, 'unauthorized');
      case 'GET /api/accounts':
        return me ? Response.json(accounts) : error(401, 'unauthorized');
      case 'GET /api/banks': {
        const country = new URL(path, 'https://rahvo.example.com').searchParams.get('country');
        return Response.json((state.banks ?? []).filter((bank) => bank.country === country));
      }
      case 'POST /api/connections':
        return Response.json({ url: 'https://bank.example.com/authorize?id=1' }, { status: 201 });
      case 'GET /api/connections':
        return me ? Response.json(connections) : error(401, 'unauthorized');
      case 'POST /api/trading212/values':
        return Response.json({ refreshed: 0 });
      case 'GET /api/transactions':
      case 'GET /api/categories':
      case 'GET /api/plan-items':
      case 'GET /api/review':
      case 'GET /api/rules':
      case 'GET /api/category-rules':
      case 'GET /api/review/categories':
      case 'GET /api/transfers/rejected':
        return me ? Response.json([]) : error(401, 'unauthorized');
      case 'GET /api/plan-items/outlook':
        return me ? Response.json(NOTHING_AHEAD) : error(401, 'unauthorized');
      case 'GET /api/instalments':
        return me ? Response.json({ plans: [], declined: [] }) : error(401, 'unauthorized');
      case 'GET /api/open-banking':
        return me
          ? Response.json({
              configured: state.openBanking ?? false,
              country: 'PT',
              trading212: state.trading212 ?? false,
              edenred: false,
            })
          : error(401, 'unauthorized');
      case 'PATCH /api/me':
        if (!body?.['name']?.trim()) return error(422, 'name_missing');
        me = { ...ALEX, name: body['name'], initials: 'AL' };
        return Response.json(me);
      case 'PUT /api/me/password':
        if (body?.['current'] !== 'a long passphrase') return error(403, 'password_wrong');
        return new Response(null, { status: 204 });
      case 'GET /api/setup':
        return Response.json({
          needed,
          sign_up_open: state.signUpOpen ?? false,
          providers: state.providers ?? [],
        });
      case 'POST /api/setup':
        if (body?.['code'] !== 'K7QM-4TPA') return error(403, 'setup_code_wrong');
        me = { ...ALEX, name: body['name'] ?? '' };
        return Response.json(me, { status: 201 });
      case 'POST /api/session':
        if (body?.['password'] !== 'a long passphrase') return error(401, 'sign_in_failed');
        me = ALEX;
        return Response.json(me, token(init));
      case 'POST /api/sign-up':
        if (!state.signUpOpen) return error(403, 'sign_up_closed');
        me = { ...ALEX, name: body?.['name'] ?? '', initials: 'M', is_admin: false };
        return Response.json(me, { status: 201 });
      case 'DELETE /api/session':
        me = null;
        return new Response(null, { status: 204 });
      case 'POST /api/me/email/code':
        if (!me?.email_confirmation) return error(409, 'email_confirmed');
        me = { ...me, email_confirmation: SENT };
        return Response.json(me);
      case 'POST /api/me/email/confirm':
        if (!me?.email_confirmation) return error(409, 'email_confirmed');
        if (body?.['code'] !== '123456') return error(400, 'code_wrong');
        me = { ...me, email_confirmation: null };
        return Response.json(me);
      case 'PUT /api/me/email':
        if (!me?.email_confirmation) return error(409, 'email_confirmed');
        me = { ...me, email: body?.['email'] ?? '', email_confirmation: SENT };
        return Response.json(me);
    }
    return error(404, 'not_found');
  });
  return { api: new Api('', fetchFn), fetchFn, calls };
}

const TODAY = new Date(2026, 11, 14);

function open(
  path:
    | '/'
    | '/account'
    | '/accounts'
    | '/settings'
    | '/sign-up'
    | '/setup'
    | '/review'
    | '/transactions'
    | '/privacy',
) {
  go(path, { replace: true });
}

async function type(label: string | RegExp, value: string) {
  await fireEvent.input(screen.getByLabelText(label), { target: { value } });
}

beforeEach(() => {
  vi.unstubAllGlobals();
  localStorage.clear();
  setHideAmounts(false);
  setLocale('en');
  open('/');
});

describe('signing in with a provider', () => {
  const providers = [
    { id: 'google', name: 'Google' },
    { id: 'oidc', name: 'Home' },
  ];

  it('offers the ones the server has, and leaves the app for them', async () => {
    const { api } = server({ providers });
    render(App, { api, today: TODAY });
    expect(await screen.findByRole('link', { name: 'Continue with Google' })).toHaveAttribute(
      'href',
      '/api/oauth/google/start',
    );
    expect(screen.getByRole('link', { name: 'Continue with Home' })).toHaveAttribute(
      'href',
      '/api/oauth/oidc/start',
    );
  });

  it('offers nothing when the server has none', async () => {
    const { api } = server();
    render(App, { api, today: TODAY });
    await screen.findByRole('heading', { name: 'Sign in' });
    expect(screen.queryByText('or')).not.toBeInTheDocument();
    expect(screen.queryByRole('link', { name: /Continue with/ })).not.toBeInTheDocument();
  });

  it('says once, in the person’s language, why the provider led back', async () => {
    setLocale('pt-BR');
    history.replaceState(null, '', '/sign-in?error=oauth_no_account&provider=google');
    const { api } = server({ providers });
    render(App, { api, today: TODAY });
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Nenhuma conta neste servidor usa o e-mail da sua conta Google.',
    );
    expect(location.pathname + location.search).toBe('/sign-in');
  });

  it('never shows text that comes from the address', async () => {
    history.replaceState(null, '', '/sign-in?error=call+this+number&provider=Evil');
    const { api } = server({ providers });
    render(App, { api, today: TODAY });
    expect(await screen.findByRole('alert')).toHaveTextContent('Something went wrong. Try again.');
  });

  it('the account menu says which one, and signing out offers them again', async () => {
    const { api } = server({ providers, me: { ...ALEX, signed_in_with: 'Google' } });
    render(App, { api, today: TODAY });
    await screen.findByRole('heading', { name: 'December' });
    const [avatar] = screen.getAllByRole('button', { name: /^Account and settings/ });
    await fireEvent.click(avatar as HTMLElement);
    expect(await screen.findByText('Signed in with Google')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: 'Sign out' }));
    expect(await screen.findByRole('link', { name: 'Continue with Google' })).toBeInTheDocument();
  });
});

describe('first run', () => {
  it('a server with no users asks for the setup code and makes the admin', async () => {
    const { api, calls } = server({ needed: true });
    render(App, { api, today: TODAY });

    expect(await screen.findByRole('heading', { name: 'Welcome to Rahvo' })).toBeInTheDocument();
    expect(location.pathname).toBe('/setup');

    await type(/^Setup code/, 'K7QM-4TPA');
    await type('Your name', 'Alex Doe');
    await type(/^Email/, 'alex@example.com');
    await type('Password', 'a long passphrase');
    await fireEvent.click(screen.getByRole('button', { name: 'Create account' }));

    expect(await screen.findByRole('heading', { name: 'December' })).toBeInTheDocument();
    expect(location.pathname).toBe('/');
    expect(calls).toContainEqual({
      method: 'POST',
      path: '/api/setup',
      body: {
        code: 'K7QM-4TPA',
        name: 'Alex Doe',
        email: 'alex@example.com',
        password: 'a long passphrase',
      },
    });
  });

  it('a wrong setup code says so and stays', async () => {
    const { api } = server({ needed: true });
    render(App, { api, today: TODAY });
    await screen.findByLabelText(/^Setup code/);
    await type(/^Setup code/, 'AAAA-BBBB');
    await type('Your name', 'Alex');
    await type(/^Email/, 'alex@example.com');
    await type('Password', 'a long passphrase');
    await fireEvent.click(screen.getByRole('button', { name: 'Create account' }));

    expect(await screen.findByRole('alert')).toHaveTextContent(
      'This is not the setup code in the server’s log.',
    );
    expect(location.pathname).toBe('/setup');
  });
});

describe('signing in', () => {
  it('without a session, any place leads to sign in, then to the month', async () => {
    const { api } = server();
    open('/accounts');
    render(App, { api, today: TODAY });

    expect(await screen.findByRole('heading', { name: 'Sign in' })).toBeInTheDocument();
    expect(location.pathname).toBe('/sign-in');
    // Sign-up is closed: no way to create an account from here.
    expect(screen.queryByRole('link', { name: 'Create an account' })).not.toBeInTheDocument();

    await type(/^Email/, 'alex@example.com');
    await type('Password', 'wrong password!');
    await fireEvent.click(screen.getByRole('button', { name: 'Sign in' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Email or password is wrong.');

    await type('Password', 'a long passphrase');
    await fireEvent.click(screen.getByRole('button', { name: 'Sign in' }));
    expect(await screen.findByRole('heading', { name: 'December' })).toBeInTheDocument();
  });

  it('privacy and terms open without a session, and the sign-in links to them', async () => {
    const { api } = server();
    open('/privacy');
    render(App, { api, today: TODAY });

    expect(await screen.findByRole('heading', { name: 'Privacy' })).toBeInTheDocument();
    expect(screen.getByText(/doesn’t sell your data/)).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('link', { name: 'Terms of use' }));
    expect(await screen.findByRole('heading', { name: 'Terms of use' })).toBeInTheDocument();
    expect(location.pathname).toBe('/terms');

    await fireEvent.click(screen.getByRole('link', { name: 'Back to Rahvo' }));
    expect(await screen.findByRole('heading', { name: 'Sign in' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Privacy' })).toHaveAttribute('href', '/privacy');
    expect(screen.getByRole('link', { name: 'Terms of use' })).toHaveAttribute('href', '/terms');
  });

  it('the eye shows the password and hides it again', async () => {
    const { api } = server();
    render(App, { api, today: TODAY });
    const password = await screen.findByLabelText('Password');
    expect(password).toHaveAttribute('type', 'password');
    await fireEvent.click(screen.getByRole('button', { name: 'Show password' }));
    expect(password).toHaveAttribute('type', 'text');
    expect(screen.getByRole('button', { name: 'Hide password' })).toHaveAttribute(
      'aria-pressed',
      'true',
    );
  });

  it('the setup screen is gone once the server has an account', async () => {
    const { api } = server();
    open('/setup');
    render(App, { api, today: TODAY });
    expect(await screen.findByRole('heading', { name: 'Sign in' })).toBeInTheDocument();
  });
});

describe('sign-up', () => {
  it('is not there while the server keeps it closed', async () => {
    const { api } = server();
    open('/sign-up');
    render(App, { api, today: TODAY });
    expect(await screen.findByRole('heading', { name: 'Sign in' })).toBeInTheDocument();
    expect(location.pathname).toBe('/sign-in');
  });

  it('when the server opens it, anyone creates an account, without a setup code', async () => {
    const { api, calls } = server({ signUpOpen: true });
    render(App, { api, today: TODAY });

    await fireEvent.click(await screen.findByRole('link', { name: 'Create an account' }));
    expect(await screen.findByRole('heading', { name: 'Create an account' })).toBeInTheDocument();
    expect(screen.queryByLabelText(/^Setup code/)).not.toBeInTheDocument();

    await type('Your name', 'Mia Lund');
    await type(/^Email/, 'mia@example.com');
    await type('Password', 'another long passphrase');
    await fireEvent.click(screen.getByRole('button', { name: 'Create account' }));

    expect(await screen.findByRole('heading', { name: 'December' })).toBeInTheDocument();
    expect(calls.map((c) => `${c.method} ${c.path}`)).toContain('POST /api/sign-up');
  });
});

describe('confirming the email', () => {
  it('comes before Rahvo: sends a code, and opens the month once it is typed', async () => {
    const { api, calls, fetchFn } = server({ me: UNCONFIRMED });
    render(App, { api, today: TODAY });
    await screen.findByRole('heading', { name: 'Confirm your email' });
    expect(
      await screen.findByText(/We sent a 6-digit code to alex@example.com/),
    ).toBeInTheDocument();
    const sent = fetchFn.mock.calls.find(([path]) => path === '/api/me/email/code');
    expect((sent?.[1]?.headers as Record<string, string>)['Accept-Language']).toBe('en');
    // Nothing else is asked of the server before the email is confirmed.
    expect(calls.some(({ path }) => path.startsWith('/api/month'))).toBe(false);
    expect(screen.getByRole('button', { name: 'Send another code in 60 s' })).toBeDisabled();

    await type('Code', '654321');
    await fireEvent.click(screen.getByRole('button', { name: 'Confirm' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('This code is wrong.');

    await type('Code', '123456');
    await fireEvent.click(screen.getByRole('button', { name: 'Confirm' }));
    await screen.findByRole('heading', { name: /December/ });
    expect(calls.some(({ path }) => path.startsWith('/api/month'))).toBe(true);
  });

  it('a mistyped email is corrected, and the code goes to the new one', async () => {
    setLocale('pt-BR');
    const { api, calls } = server({ me: { ...UNCONFIRMED, email_confirmation: SENT } });
    render(App, { api, today: TODAY });
    await fireEvent.click(await screen.findByRole('button', { name: 'Digitou o e-mail errado?' }));
    await type('Seu e-mail', 'mia@example.com');
    await fireEvent.click(screen.getByRole('button', { name: 'Enviar o código para este e-mail' }));
    expect(
      await screen.findByText(/Enviamos um código de 6 dígitos para mia@example.com/),
    ).toBeInTheDocument();
    expect(calls).toContainEqual({
      method: 'PUT',
      path: '/api/me/email',
      body: { email: 'mia@example.com' },
    });
    // The code had been sent already: none is sent again by itself.
    expect(calls.some(({ path }) => path === '/api/me/email/code')).toBe(false);
  });

  it('a server that sends no email says so, and signing out works', async () => {
    const { api } = server({
      me: {
        ...UNCONFIRMED,
        email_confirmation: { can_send: false, code_sent: false, resend_in_seconds: 0 },
      },
    });
    render(App, { api, today: TODAY });
    expect(await screen.findByText(/This server can’t send email yet/)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Wrong email/ })).not.toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: 'Sign out' }));
    await screen.findByRole('heading', { name: 'Sign in' });
  });
});

describe('signed in', () => {
  it('the month starts empty, with the first step to take', async () => {
    const { api } = server({ me: ALEX });
    render(App, { api, today: TODAY });

    expect(await screen.findByRole('heading', { name: 'December' })).toBeInTheDocument();
    expect(await screen.findByText('1–31 DEC · CALENDAR MONTH')).toBeInTheDocument();
    expect(screen.getByRole('img', { name: 'no value yet' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Connect your first bank' })).toBeInTheDocument();
    expect(screen.getByText('0 of 4')).toBeInTheDocument();
  });

  it('the navigation moves between the places and marks the current one', async () => {
    const { api } = server({ me: ALEX });
    render(App, { api, today: TODAY });
    const nav = await screen.findByRole('navigation', { name: 'Main' });

    expect(within(nav).getByRole('link', { name: 'Month' })).toHaveAttribute(
      'aria-current',
      'page',
    );
    await fireEvent.click(within(nav).getByRole('link', { name: 'Accounts' }));
    expect(await screen.findByRole('heading', { name: 'Accounts' })).toBeInTheDocument();
    expect(location.pathname).toBe('/accounts');
    expect(within(nav).getByRole('link', { name: 'Accounts' })).toHaveAttribute(
      'aria-current',
      'page',
    );
    expect(await screen.findByRole('heading', { name: 'No bank connected' })).toBeInTheDocument();

    await fireEvent.click(within(nav).getByRole('link', { name: 'Review' }));
    expect(await screen.findByRole('heading', { name: 'Nothing to review' })).toBeInTheDocument();

    await fireEvent.click(within(nav).getByRole('link', { name: 'Transactions' }));
    expect(await screen.findByRole('heading', { name: 'No transactions yet' })).toBeInTheDocument();
  });

  it('the sign-in screens send a signed-in person to the month', async () => {
    const { api } = server({ me: ALEX });
    open('/setup');
    render(App, { api, today: TODAY });
    expect(await screen.findByRole('heading', { name: 'December' })).toBeInTheDocument();
    expect(location.pathname).toBe('/');
  });

  it('settings switch the language and sign out', async () => {
    const { api, calls } = server({ me: ALEX });
    open('/settings');
    render(App, { api, today: TODAY });

    expect(await screen.findByRole('heading', { name: 'Settings' })).toBeInTheDocument();
    expect(screen.getByText('alex@example.com · Admin')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'This server' })).toBeInTheDocument();

    expect(screen.getByText('Rahvo 0.1.0').nextElementSibling).toHaveTextContent(location.host);
    await fireEvent.click(screen.getByRole('button', { name: /^Language\s*English/ }));
    const sheet = screen.getByRole('dialog', { name: 'Language' });
    expect(within(sheet).getByRole('radio', { name: 'English' })).toBeChecked();
    await fireEvent.click(within(sheet).getByRole('radio', { name: 'Português (Brasil)' }));
    expect(await screen.findByRole('heading', { name: 'Ajustes' })).toBeInTheDocument();
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(document.documentElement.lang).toBe('pt-BR');

    await fireEvent.click(screen.getByRole('button', { name: 'Sair' }));
    expect(await screen.findByRole('heading', { name: 'Entrar' })).toBeInTheDocument();
    expect(calls.map((c) => `${c.method} ${c.path}`)).toContain('DELETE /api/session');
  });

  it('the rows for later work say so when opened', async () => {
    const { api } = server({ me: ALEX });
    open('/settings');
    render(App, { api, today: TODAY });

    await fireEvent.click(await screen.findByRole('button', { name: /^Signed-in devices/ }));
    const sheet = screen.getByRole('dialog', { name: 'Signed-in devices' });
    expect(within(sheet).getByRole('status')).toHaveTextContent('This comes in a later version');
  });

  it('a server without open banking credentials says why no bank connects, and how to', async () => {
    const { api } = server({ me: ALEX });
    open('/accounts');
    render(App, { api, today: TODAY });
    expect(
      await screen.findByText(/this server has no open banking credentials/),
    ).toHaveTextContent('Settings, under This server, says how to add them.');
    expect(screen.getByRole('button', { name: 'Connect a bank' })).toHaveAccessibleDescription(
      /^Banks can’t be connected/,
    );

    open('/settings');
    const row = await screen.findByRole('button', { name: /^Open banking credentials/ });
    await waitFor(() => expect(row).toHaveTextContent('To do'));
    await fireEvent.click(row);
    const sheet = screen.getByRole('dialog', { name: 'Open banking credentials' });
    expect(sheet).toHaveTextContent(`https://${location.host}/api/connections/callback`);
  });

  it('someone who is not the admin is told whom to ask for them', async () => {
    const { api } = server({ me: { ...ALEX, is_admin: false } });
    open('/accounts');
    render(App, { api, today: TODAY });
    expect(await screen.findByText(/no open banking credentials/)).toHaveTextContent(
      'Ask whoever runs it to add them.',
    );
  });

  it('a server with open banking credentials says they are set', async () => {
    const { api } = server({ me: ALEX, openBanking: true });
    open('/settings');
    render(App, { api, today: TODAY });
    const row = await screen.findByRole('button', { name: /^Open banking credentials/ });
    await waitFor(() => expect(row).toHaveTextContent('Set on the server'));
    expect(row).not.toHaveTextContent('To do');

    open('/accounts');
    expect(await screen.findByRole('heading', { name: 'No bank connected' })).toBeInTheDocument();
    expect(screen.queryByText(/no open banking credentials/)).not.toBeInTheDocument();
  });

  it('someone who is not the admin sees no server settings', async () => {
    const { api } = server({ me: { ...ALEX, is_admin: false } });
    open('/settings');
    render(App, { api, today: TODAY });
    expect(await screen.findByRole('heading', { name: 'Settings' })).toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: 'This server' })).not.toBeInTheDocument();
  });
});

describe('connecting a bank', () => {
  const BANKS: Bank[] = [
    { name: 'Banco Exemplo', country: 'PT', consent_days: 180, beta: false },
    { name: 'Crédito Agrícola', country: 'PT', consent_days: 90, beta: true },
    { name: 'Banco Ejemplo', country: 'ES', consent_days: 180, beta: false },
  ];
  const CONNECTION: Connection = {
    id: 'c1',
    provider: 'bank',
    institution: 'Banco Exemplo',
    country: 'PT',
    status: 'active',
    consent_expires_at: '2027-06-12T10:00:00Z',
    created_at: '2026-12-14T10:00:00Z',
    synced_at: null,
    last_error: null,
    sync_again_at: null,
    warning: false,
    stopped_at: null,
    removed: false,
    trading212: null,
    edenred: null,
  };
  const SYNCED: Account = {
    id: 'a1',
    name: 'Daily',
    kind: 'checking',
    currency: 'EUR',
    by_hand: false,
    connection_id: 'c1',
    tracked: true,
    iban: 'PT50000000000000000000154',
    balance_minor: null,
    transactions: 0,
    last_booked_on: null,
    pending: 0,
    history_start: null,
    balance_off_minor: null,
    shared: true,
    gaps: [],
    investment: null,
    card: null,
  };
  const DOLLARS: Account = { ...SYNCED, id: 'a2', name: 'Travel', currency: 'USD', iban: null };
  const HAND: Account = {
    ...SYNCED,
    id: 'h1',
    name: 'Old checking',
    by_hand: true,
    connection_id: null,
    iban: null,
  };

  /** Comes back from the bank to the accounts screen, with what it says. */
  function back(search: string) {
    history.replaceState(null, '', `/accounts${search}`);
    open('/accounts');
  }

  it('lists the banks of the server’s country, and opens the chosen one in a new tab', async () => {
    const tab = { opener: {} as unknown, location: { href: '' }, close: vi.fn() };
    vi.stubGlobal(
      'open',
      vi.fn(() => tab),
    );
    const { api, calls } = server({ me: ALEX, openBanking: true, banks: BANKS });
    open('/accounts');
    render(App, { api, today: TODAY });

    const connect = await screen.findByRole('button', { name: 'Connect a bank' });
    await waitFor(() => expect(connect).not.toHaveAttribute('aria-disabled'));
    await fireEvent.click(connect);
    const sheet = screen.getByRole('dialog', { name: 'Choose your bank' });
    expect(await within(sheet).findByRole('button', { name: /Banco Exemplo/ })).toBeVisible();
    expect(within(sheet).getByRole('button', { name: /Crédito Agrícola/ })).toHaveTextContent(
      'Beta',
    );
    expect(within(sheet).queryByText('Banco Ejemplo')).not.toBeInTheDocument();
    expect(within(sheet).getByPlaceholderText('Search banks in Portugal')).toBeVisible();
    expect(sheet).toHaveTextContent('Rahvo never sees your bank password.');

    await type('Search banks', 'agricola');
    expect(within(sheet).queryByText('Banco Exemplo')).not.toBeInTheDocument();
    await type('Search banks', '');

    await fireEvent.click(within(sheet).getByRole('button', { name: /Banco Exemplo/ }));
    await waitFor(() => expect(tab.location.href).toBe('https://bank.example.com/authorize?id=1'));
    expect(tab.opener).toBeNull();
    expect(calls).toContainEqual({
      method: 'POST',
      path: '/api/connections',
      body: { bank: 'Banco Exemplo', country: 'PT' },
    });
    expect(screen.queryByRole('dialog', { name: 'Choose your bank' })).not.toBeInTheDocument();
  });

  it('lists another country’s banks', async () => {
    const { api } = server({ me: ALEX, openBanking: true, banks: BANKS });
    open('/accounts');
    render(App, { api, today: TODAY });
    const connect = await screen.findByRole('button', { name: 'Connect a bank' });
    await waitFor(() => expect(connect).not.toHaveAttribute('aria-disabled'));
    await fireEvent.click(connect);

    await fireEvent.change(screen.getByLabelText('Country'), { target: { value: 'ES' } });
    const sheet = screen.getByRole('dialog', { name: 'Choose your bank' });
    expect(await within(sheet).findByRole('button', { name: /Banco Ejemplo/ })).toBeVisible();
    expect(within(sheet).queryByText('Banco Exemplo')).not.toBeInTheDocument();
  });

  it('back from the bank, shows the new accounts to untrack, retype or merge', async () => {
    const { api, calls } = server({
      me: ALEX,
      openBanking: true,
      connections: [CONNECTION],
      accounts: [SYNCED, DOLLARS, HAND],
    });
    back('?connected=c1');
    render(App, { api, today: TODAY });

    const sheet = await screen.findByRole('dialog', { name: 'Banco Exemplo is connected' });
    expect(location.search).toBe('');
    expect(sheet).toHaveTextContent('PT50000000000000000000154 · EUR');
    expect(sheet).toHaveTextContent('Travel');

    const daily = within(sheet).getAllByRole('checkbox', { name: /Counts in the month/ })[0];
    if (!daily) throw new Error('no tracked switch');
    await fireEvent.click(daily);
    await waitFor(() =>
      expect(calls).toContainEqual({
        method: 'PATCH',
        path: '/api/accounts/a1',
        body: { tracked: false },
      }),
    );

    const kind = within(sheet).getAllByLabelText('Type')[0];
    if (!kind) throw new Error('no kind');
    await fireEvent.change(kind, { target: { value: 'savings' } });
    await waitFor(() =>
      expect(calls).toContainEqual({
        method: 'PATCH',
        path: '/api/accounts/a1',
        body: { kind: 'savings' },
      }),
    );

    // Only the account in euros can be the one kept by hand in euros.
    await fireEvent.change(within(sheet).getByLabelText('Kept by hand until now as'), {
      target: { value: 'h1' },
    });
    await fireEvent.click(within(sheet).getByRole('button', { name: 'Merge' }));
    await waitFor(() =>
      expect(calls).toContainEqual({
        method: 'POST',
        path: '/api/accounts/a1/merge',
        body: { manual_account_id: 'h1' },
      }),
    );
    await waitFor(() => expect(sheet).not.toHaveTextContent('Daily'));
    expect(within(sheet).getByText('Old checking')).toBeVisible();
    expect(within(sheet).queryByLabelText('Kept by hand until now as')).not.toBeInTheDocument();

    await fireEvent.click(within(sheet).getByRole('button', { name: 'Done' }));
    const row = screen.getByRole('button', { name: /^Banco Exemplo/ });
    expect(row).toHaveTextContent(/2 accounts · not synced yet · access until/);
    expect(row).toHaveTextContent('Active');
  });

  it('syncs a connection now, once, and lists what each sync brought', async () => {
    const run: SyncRun = {
      id: 'r1',
      account_id: 'a1',
      job: 'history',
      trigger: 'on_demand',
      date_from: '2026-12-03',
      date_to: '2026-12-14',
      started_at: '2026-12-14T11:58:58Z',
      finished_at: '2026-12-14T11:59:00Z',
      received: 5,
      inserted: 3,
      known: 1,
      pending: 1,
      unread: 0,
      balance_off_minor: null,
      error: null,
    };
    const failed: SyncRun = { ...run, id: 'r2', account_id: 'a2', error: 'rate_limited' };
    const { api, calls } = server({
      me: ALEX,
      openBanking: true,
      connections: [CONNECTION],
      accounts: [{ ...SYNCED, pending: 1, history_start: '2025-01-02', balance_off_minor: -840 }],
      runs: [run, failed],
    });
    open('/accounts');
    render(App, { api, today: TODAY });
    await fireEvent.click(await screen.findByRole('button', { name: /^Banco Exemplo/ }));

    const sheet = await screen.findByRole('dialog', { name: 'Accounts at Banco Exemplo' });
    expect(sheet).toHaveTextContent('not synced yet');
    expect(sheet).toHaveTextContent('No sync yet.');
    expect(sheet).toHaveTextContent('history from 2 Jan · 1 pending');
    expect(sheet).toHaveTextContent('differ by €8.40');

    const now = within(sheet).getByRole('button', { name: 'Sync now' });
    await fireEvent.click(now);
    await waitFor(() =>
      expect(calls).toContainEqual({ method: 'POST', path: '/api/connections/c1/sync' }),
    );
    expect(await within(sheet).findByText('3 new · 1 known · 1 pending')).toBeVisible();
    expect(sheet).toHaveTextContent('By you');
    expect(sheet).toHaveTextContent('The bank limits how often it is read');
    // At most every 15 minutes: the button waits, and says until when.
    await waitFor(() =>
      expect(within(sheet).getByRole('button', { name: 'Sync now' })).toBeDisabled(),
    );
    expect(sheet).toHaveTextContent(/Again from .*every 15 minutes/);
  });

  it('back from the bank without a connection, says why and tries again', async () => {
    const { api } = server({ me: ALEX, openBanking: true, banks: BANKS });
    back('?bank_error=refused&reason=WRONG_AUTH_CODE');
    render(App, { api, today: TODAY });

    const alert = await screen.findByRole('alert');
    expect(alert).toHaveTextContent('The bank didn’t allow the connection.');
    expect(alert).toHaveTextContent('The bank said: WRONG_AUTH_CODE');
    expect(location.search).toBe('');

    await fireEvent.click(await within(alert).findByRole('button', { name: 'Try again' }));
    expect(screen.getByRole('dialog', { name: 'Choose your bank' })).toBeVisible();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  /** A tab for the bank's page. */
  function bankTab() {
    const tab = { opener: {} as unknown, location: { href: '' }, close: vi.fn() };
    vi.stubGlobal(
      'open',
      vi.fn(() => tab),
    );
    return tab;
  }

  const inDays = (days: number) => new Date(Date.now() + days * 86_400_000).toISOString();
  const ENDING: Connection = {
    ...CONNECTION,
    status: 'expiring',
    consent_expires_at: inDays(9),
    warning: true,
  };

  for (const place of ['/', '/accounts'] as const) {
    it(`warns on ${place} that an access is about to end, to renew or put off`, async () => {
      const tab = bankTab();
      const { api, calls } = server({ me: ALEX, connections: [ENDING], accounts: [SYNCED] });
      open(place);
      render(App, { api, today: TODAY });

      const warning = (await screen.findByText('Banco Exemplo access ends in 9 days.')).closest(
        '[role=status]',
      ) as HTMLElement;
      await fireEvent.click(within(warning).getByRole('button', { name: 'Renew' }));
      await waitFor(() =>
        expect(tab.location.href).toBe('https://bank.example.com/authorize?id=2'),
      );
      expect(calls).toContainEqual({ method: 'POST', path: '/api/connections/c1/renew' });

      await fireEvent.click(within(warning).getByRole('button', { name: 'Remind me tomorrow' }));
      await waitFor(() => expect(warning).not.toBeInTheDocument());
      expect(calls).toContainEqual({ method: 'POST', path: '/api/connections/c1/snooze' });
    });
  }

  it('says since when an account does not sync, and which days are missing', async () => {
    const { api } = server({
      me: ALEX,
      connections: [
        { ...ENDING, status: 'expired', stopped_at: '2026-12-02T12:00:00Z', warning: true },
      ],
      accounts: [
        {
          ...SYNCED,
          gaps: [{ from: '2026-03-03', to: '2026-03-20', reason: 'consent_lapsed' }],
        },
        { ...DOLLARS, shared: false },
      ],
    });
    open('/accounts');
    render(App, { api, today: TODAY });

    expect(await screen.findByText('Banco Exemplo is not syncing since 2 Dec.')).toBeVisible();
    expect(screen.getByText('not syncing since 2 Dec')).toBeVisible();
    expect(screen.getByText('No longer shared')).toBeVisible();
    expect(screen.getByText(/^No data: 3.*20 Mar\.$/)).toBeVisible();

    await fireEvent.click(screen.getByRole('button', { name: /^Banco Exemplo/ }));
    const sheet = await screen.findByRole('dialog', { name: 'Accounts at Banco Exemplo' });
    expect(sheet).toHaveTextContent('the bank no longer gives those days');
    expect(sheet).toHaveTextContent('You didn’t allow this account at the last renewal.');
    expect(within(sheet).queryByRole('button', { name: 'Sync now' })).toBeNull();
    expect(within(sheet).getByRole('button', { name: 'Renew' })).toBeEnabled();
  });

  it('back from a renewal, points out the accounts it brought', async () => {
    const { api } = server({
      me: ALEX,
      connections: [CONNECTION],
      accounts: [SYNCED, DOLLARS],
    });
    back('?renewed=c1&new=a2');
    render(App, { api, today: TODAY });

    const sheet = await screen.findByRole('dialog', { name: 'Banco Exemplo is renewed' });
    expect(sheet).toHaveTextContent('Your bank also shares accounts that Rahvo didn’t have.');
    expect(within(sheet).getAllByText('New')).toHaveLength(1);
    expect(location.search).toBe('');
  });

  it('back from a renewal that failed, tries that renewal again', async () => {
    const tab = bankTab();
    const { api, calls } = server({ me: ALEX, openBanking: true, connections: [CONNECTION] });
    back('?bank_error=cancelled&renewing=c1');
    render(App, { api, today: TODAY });

    const alert = await screen.findByRole('alert');
    expect(alert).toHaveTextContent('Banco Exemplo stays as it was');
    await fireEvent.click(within(alert).getByRole('button', { name: 'Try again' }));
    await waitFor(() => expect(tab.location.href).toBe('https://bank.example.com/authorize?id=2'));
    expect(calls).toContainEqual({ method: 'POST', path: '/api/connections/c1/renew' });
    expect(screen.queryByRole('dialog', { name: 'Choose your bank' })).not.toBeInTheDocument();
  });

  it('removes a connection, and only then offers to delete its data', async () => {
    const { api, calls } = server({
      me: ALEX,
      connections: [CONNECTION],
      accounts: [SYNCED, HAND],
    });
    open('/accounts');
    render(App, { api, today: TODAY });
    await fireEvent.click(await screen.findByRole('button', { name: /^Banco Exemplo/ }));
    const sheet = await screen.findByRole('dialog', { name: 'Accounts at Banco Exemplo' });
    const press = (name: string) => fireEvent.click(within(sheet).getByRole('button', { name }));
    const deletes = () => calls.filter((call) => call.method === 'DELETE').map((c) => c.path);

    expect(within(sheet).queryByRole('button', { name: 'Delete its data too' })).toBeNull();
    await press('Remove connection');
    expect(within(sheet).getByRole('alert')).toHaveTextContent('their transactions stay');
    expect(deletes()).toEqual([]);
    await press('Remove');
    await within(sheet).findByRole('button', { name: 'Delete its data too' });
    expect(deletes()).toEqual(['/api/connections/c1']);
    expect(sheet).toHaveTextContent('Daily');
    await waitFor(() =>
      expect(within(sheet).getByRole('button', { name: 'Connect again' })).toBeEnabled(),
    );

    await press('Delete its data too');
    expect(within(sheet).getByRole('alert')).toHaveTextContent('can’t be undone');
    await press('Delete for good');
    await waitFor(() => expect(screen.queryByText('Daily')).not.toBeInTheDocument());
    expect(deletes()).toEqual(['/api/connections/c1', '/api/connections/c1/data']);
    expect(screen.getByText('Old checking')).toBeVisible();
  });
});

describe('without the server', () => {
  it('says so and tries again', async () => {
    const fetchFn = vi
      .fn()
      .mockRejectedValueOnce(new TypeError('Failed to fetch'))
      .mockResolvedValue(Response.json(ALEX));
    render(App, { api: new Api('', fetchFn), today: TODAY });

    expect(await screen.findByRole('alert')).toHaveTextContent('Rahvo can’t reach its server.');
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
    expect(await screen.findByRole('heading', { name: 'December' })).toBeInTheDocument();
  });
});

describe('hide amounts', () => {
  it('shows •••• in place of every figure until one is tapped', async () => {
    const { api } = server({ me: ALEX });
    setHideAmounts(true);
    open('/transactions');
    render(App, { api, today: TODAY });

    expect(await screen.findByRole('heading', { name: 'Transactions' })).toBeInTheDocument();
    expect(screen.queryByText(/2,150/)).not.toBeInTheDocument();
    const hidden = await screen.findAllByRole('button', {
      name: 'Amount hidden. Tap to show it.',
      hidden: true,
    });
    expect(hidden).toHaveLength(3);
    const [, salary] = hidden as [HTMLElement, HTMLElement, HTMLElement];
    expect(salary).toHaveTextContent('••••');

    await fireEvent.click(salary);
    expect(salary).toHaveTextContent('+€2,150.00');
    await fireEvent.click(salary);
    expect(salary).toHaveTextContent('••••');
  });

  it('shows the figures when it is off', async () => {
    const { api } = server({ me: ALEX });
    open('/transactions');
    render(App, { api, today: TODAY });

    expect(await screen.findByText('+€2,150.00')).toBeInTheDocument();
  });
});

describe('the Android and desktop apps', () => {
  it('first ask for the server, then go on to create its first account', async () => {
    const { fetchFn, calls } = server({ needed: true });
    render(App, { native: true, fetchFn, today: TODAY });

    expect(
      await screen.findByRole('heading', { name: 'Where is your Rahvo?' }),
    ).toBeInTheDocument();
    await type(/^Server address/, ' rahvo.example.com/ ');
    await fireEvent.click(screen.getByRole('button', { name: 'Check address' }));

    expect(await screen.findByRole('status')).toHaveTextContent(
      'Rahvo 0.1.0 found. This server has no users yet: you will create the first one.',
    );
    expect(screen.getByLabelText(/^Server address/)).toHaveValue('https://rahvo.example.com');
    expect(calls.map((c) => c.path)).toEqual([
      'https://rahvo.example.com/health',
      'https://rahvo.example.com/api/setup',
    ]);

    await fireEvent.click(screen.getByRole('button', { name: 'Continue' }));
    expect(await screen.findByRole('heading', { name: 'Welcome to Rahvo' })).toBeInTheDocument();
    expect(localStorage.getItem('rahvo-server')).toBe('https://rahvo.example.com');
  });

  it('say when no Rahvo answers, or when it is too old', async () => {
    const { fetchFn } = server({ version: '0.0.9' });
    const failing = vi.fn().mockRejectedValueOnce(new TypeError('Failed to fetch'));
    failing.mockImplementation(fetchFn);
    render(App, { native: true, fetchFn: failing, today: TODAY });

    await screen.findByLabelText(/^Server address/);
    await type(/^Server address/, 'rahvo.example.com');
    await fireEvent.click(screen.getByRole('button', { name: 'Check address' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('No Rahvo answers at this address.');

    await fireEvent.click(screen.getByRole('button', { name: 'Check address' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'This Rahvo is too old for this app (needs 0.1.0 or later).',
    );

    await type(/^Server address/, 'ftp://rahvo.example.com');
    await fireEvent.click(screen.getByRole('button', { name: 'Check address' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Enter a web address');
  });

  it.each([
    ['en', true, 'The certificate is not valid.'],
    ['pt-BR', true, 'O certificado não é válido.'],
    ['en', false, 'No Rahvo answers at this address.'],
  ] as const)(
    'tell a bad certificate from no answer (%s, %s)',
    async (locale, invalid, message) => {
      setLocale(locale);
      const invoke = vi.fn().mockResolvedValue(invalid);
      vi.stubGlobal('__TAURI_INTERNALS__', { invoke });
      const fetchFn = vi.fn().mockRejectedValue(new TypeError('Load failed'));
      render(App, { native: true, fetchFn, today: TODAY });

      await fireEvent.input(await screen.findByRole('textbox'), {
        target: { value: 'rahvo.example.com' },
      });
      await fireEvent.click(screen.getByRole('button'));
      expect(await screen.findByRole('alert')).toHaveTextContent(message);
      expect(invoke.mock.calls[0]?.slice(0, 2)).toEqual([
        'certificate_invalid',
        { server: 'https://rahvo.example.com' },
      ]);
    },
  );

  it('sign in with a token, and the server pill leads back to the address', async () => {
    localStorage.setItem('rahvo-server', 'https://rahvo.example.com');
    const { fetchFn } = server();
    render(App, { native: true, fetchFn, today: TODAY });

    expect(await screen.findByRole('heading', { name: 'Sign in' })).toBeInTheDocument();
    await type(/^Email/, 'alex@example.com');
    await type('Password', 'a long passphrase');
    await fireEvent.click(screen.getByRole('button', { name: 'Sign in' }));
    expect(await screen.findByRole('heading', { name: 'December' })).toBeInTheDocument();
    expect(localStorage.getItem('rahvo-token')).toBe('token-1');

    await fireEvent.click(screen.getAllByRole('link', { name: 'Settings' })[0] as HTMLElement);
    expect((await screen.findByText('Rahvo 0.1.0')).nextElementSibling).toHaveTextContent(
      'rahvo.example.com',
    );
    await fireEvent.click(screen.getByRole('button', { name: 'Sign out' }));
    const signOut = fetchFn.mock.calls.find(([, init]) => init?.method === 'DELETE');
    expect(signOut?.[1]?.headers).toMatchObject({ Authorization: 'Bearer token-1' });
    expect(localStorage.getItem('rahvo-token')).toBeNull();

    const pill = await screen.findByRole('link', { name: /Server\s*rahvo\.example\.com/ });
    await fireEvent.click(pill);
    expect(
      await screen.findByRole('heading', { name: 'Where is your Rahvo?' }),
    ).toBeInTheDocument();
    expect(screen.getByLabelText(/^Server address/)).toHaveValue('https://rahvo.example.com');
  });

  it('on the web, there is no server screen nor pill', async () => {
    const { api } = server();
    go('/server' as '/', { replace: true });
    render(App, { api, today: TODAY });

    expect(await screen.findByRole('heading', { name: 'Sign in' })).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: /Server/ })).not.toBeInTheDocument();
  });
});

describe('the account menu', () => {
  it('the avatar opens the account, the settings and signing out', async () => {
    const { api, calls } = server({ me: ALEX });
    open('/');
    render(App, { api, today: TODAY });

    const [avatar] = await screen.findAllByRole('button', {
      name: 'Account and settings · Alex Doe',
    });
    await fireEvent.click(avatar as HTMLElement);
    let menu = screen.getByRole('dialog', { name: 'Alex Doe' });
    expect(within(menu).getByText('Signed in with e-mail and password')).toBeInTheDocument();

    await fireEvent.click(within(menu).getByRole('link', { name: /^Your account/ }));
    expect(await screen.findByRole('heading', { name: 'Your account' })).toBeInTheDocument();
    expect(location.pathname).toBe('/account');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

    await fireEvent.click(avatar as HTMLElement);
    menu = screen.getByRole('dialog', { name: 'Alex Doe' });
    await fireEvent.click(within(menu).getByRole('link', { name: /^Settings/ }));
    expect(await screen.findByRole('heading', { name: 'Settings' })).toBeInTheDocument();
    expect(location.pathname).toBe('/settings');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

    const [again] = screen.getAllByRole('button', { name: 'Account and settings · Alex Doe' });
    await fireEvent.click(again as HTMLElement);
    menu = screen.getByRole('dialog', { name: 'Alex Doe' });
    await fireEvent.click(within(menu).getByRole('button', { name: 'Sign out' }));
    expect(await screen.findByRole('heading', { name: 'Sign in' })).toBeInTheDocument();
    expect(calls.map((c) => `${c.method} ${c.path}`)).toContain('DELETE /api/session');
  });
});

describe('your account', () => {
  it('shows who is signed in and signs out', async () => {
    const { api } = server({ me: ALEX });
    open('/account');
    render(App, { api, today: TODAY });

    expect(await screen.findByRole('heading', { name: 'Your account' })).toBeInTheDocument();
    expect(screen.getByText('alex@example.com · Admin')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Ways to sign in' })).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: 'Sign out' }));
    expect(await screen.findByRole('heading', { name: 'Sign in' })).toBeInTheDocument();
  });

  it.each(['/account', '/settings'] as const)('the pencil in %s edits the name', async (path) => {
    const { api, calls } = server({ me: ALEX });
    open(path);
    render(App, { api, today: TODAY });

    await fireEvent.click(await screen.findByRole('button', { name: 'Edit profile' }));
    const sheet = screen.getByRole('dialog', { name: 'Edit profile' });
    expect(within(sheet).getByLabelText('Your name')).toHaveValue('Alex Doe');
    expect(within(sheet).getByText('alex@example.com')).toBeInTheDocument();

    await type('Your name', ' ');
    await fireEvent.click(within(sheet).getByRole('button', { name: 'Save' }));
    expect(await within(sheet).findByRole('alert')).toHaveTextContent('Write your name.');

    await type('Your name', 'Alex Lund');
    await fireEvent.click(within(sheet).getByRole('button', { name: 'Save' }));
    // The avatar's menu follows at once.
    expect(
      (await screen.findAllByRole('button', { name: 'Account and settings · Alex Lund' })).length,
    ).toBeGreaterThan(0);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(calls).toContainEqual({
      method: 'PATCH',
      path: '/api/me',
      body: { name: 'Alex Lund' },
    });
  });

  it.each([
    ['/account', /^E-mail and password/],
    ['/settings', /^Change password/],
  ] as const)('%s changes the password', async (path, row) => {
    const { api, calls } = server({ me: ALEX });
    open(path);
    render(App, { api, today: TODAY });

    await fireEvent.click(await screen.findByRole('button', { name: row }));
    const sheet = screen.getByRole('dialog', { name: 'Change password' });
    const submit = () =>
      fireEvent.click(within(sheet).getByRole('button', { name: 'Change password' }));
    await type('Current password', 'not my password');
    await type('New password', 'a brand new passphrase');
    await submit();
    expect(await within(sheet).findByRole('alert')).toHaveTextContent(
      'The current password is wrong.',
    );

    await type('Current password', 'a long passphrase');
    await submit();
    expect(await within(sheet).findByRole('status')).toHaveTextContent(
      'Password changed. Your other devices were signed out.',
    );
    expect(calls).toContainEqual({
      method: 'PUT',
      path: '/api/me/password',
      body: { current: 'a long passphrase', new: 'a brand new passphrase' },
    });

    // Opened again, it starts empty.
    await fireEvent.click(within(sheet).getByRole('button', { name: 'Done' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: row }));
    expect(screen.getByLabelText('Current password')).toHaveValue('');
  });
});

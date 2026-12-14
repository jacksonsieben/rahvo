import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import App from './App.svelte';
import { Api, type Me } from './lib/api/client';
import { setLocale } from './lib/i18n/index.svelte';
import { go } from './lib/router.svelte';

const ALEX: Me = {
  id: '00000000-0000-4000-8000-000000000001',
  name: 'Alex Doe',
  email: 'alex@example.com',
  initials: 'AD',
  is_admin: true,
};

const error = (status: number, code: string) =>
  Response.json({ error: { code, message: code } }, { status });

/**
 * A server in memory: who is signed in, whether it needs its first account and
 * whether sign-up is open. Answers like the API does.
 */
function server(state: { me?: Me | null; needed?: boolean; signUpOpen?: boolean } = {}) {
  let me = state.me ?? null;
  const needed = state.needed ?? false;
  const calls: { method: string; path: string; body?: unknown }[] = [];
  const fetchFn = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const path = String(input);
    const method = init?.method ?? 'GET';
    const body = init?.body ? (JSON.parse(String(init.body)) as Record<string, string>) : undefined;
    calls.push({ method, path, body });
    switch (`${method} ${path}`) {
      case 'GET /api/me':
        return me ? Response.json(me) : error(401, 'unauthorized');
      case 'GET /api/setup':
        return Response.json({ needed, sign_up_open: state.signUpOpen ?? false });
      case 'POST /api/setup':
        if (body?.['code'] !== 'K7QM-4TPA') return error(403, 'setup_code_wrong');
        me = { ...ALEX, name: body['name'] ?? '' };
        return Response.json(me, { status: 201 });
      case 'POST /api/session':
        if (body?.['password'] !== 'a long passphrase') return error(401, 'sign_in_failed');
        me = ALEX;
        return Response.json(me);
      case 'POST /api/sign-up':
        if (!state.signUpOpen) return error(403, 'sign_up_closed');
        me = { ...ALEX, name: body?.['name'] ?? '', initials: 'M', is_admin: false };
        return Response.json(me, { status: 201 });
      case 'DELETE /api/session':
        me = null;
        return new Response(null, { status: 204 });
    }
    return error(404, 'not_found');
  });
  return { api: new Api('', fetchFn), calls };
}

const TODAY = new Date(2026, 11, 14);

function open(path: '/' | '/accounts' | '/settings' | '/sign-up' | '/setup' | '/review') {
  go(path, { replace: true });
}

async function type(label: string | RegExp, value: string) {
  await fireEvent.input(screen.getByLabelText(label), { target: { value } });
}

beforeEach(() => {
  localStorage.clear();
  setLocale('en');
  open('/');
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

describe('signed in', () => {
  it('the month starts empty, with the first step to take', async () => {
    const { api } = server({ me: ALEX });
    render(App, { api, today: TODAY });

    expect(await screen.findByRole('heading', { name: 'December' })).toBeInTheDocument();
    expect(screen.getByText('1–31 DEC · CALENDAR MONTH')).toBeInTheDocument();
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
    expect(screen.getByRole('heading', { name: 'No bank connected' })).toBeInTheDocument();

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

    await fireEvent.change(screen.getByRole('combobox'), { target: { value: 'pt-BR' } });
    expect(await screen.findByRole('heading', { name: 'Ajustes' })).toBeInTheDocument();
    expect(document.documentElement.lang).toBe('pt-BR');

    await fireEvent.click(screen.getByRole('button', { name: 'Sair' }));
    expect(await screen.findByRole('heading', { name: 'Entrar' })).toBeInTheDocument();
    expect(calls.map((c) => `${c.method} ${c.path}`)).toContain('DELETE /api/session');
  });

  it('someone who is not the admin sees no server settings', async () => {
    const { api } = server({ me: { ...ALEX, is_admin: false } });
    open('/settings');
    render(App, { api, today: TODAY });
    expect(await screen.findByRole('heading', { name: 'Settings' })).toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: 'This server' })).not.toBeInTheDocument();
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

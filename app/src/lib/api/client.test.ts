import { describe, expect, it, vi } from 'vitest';
import { Api, ApiError, getHealth } from './client';

describe('getHealth', () => {
  it('calls GET /health on the base URL', async () => {
    const fetchFn = vi.fn().mockResolvedValue(Response.json({ status: 'ok' }));
    await expect(getHealth('https://rahvo.app', fetchFn)).resolves.toEqual({ status: 'ok' });
    expect(fetchFn).toHaveBeenCalledWith('https://rahvo.app/health', {
      headers: { Accept: 'application/json' },
    });
  });

  it('rejects with the status on an error answer', async () => {
    const fetchFn = vi.fn().mockResolvedValue(new Response('', { status: 500 }));
    await expect(getHealth('', fetchFn)).rejects.toMatchObject({ status: 500 });
  });

  it('rejects when the network fails', async () => {
    const fetchFn = vi.fn().mockRejectedValue(new TypeError('Failed to fetch'));
    await expect(getHealth('', fetchFn)).rejects.toBeInstanceOf(ApiError);
  });
});

describe('Api', () => {
  it('sends JSON with the session cookie', async () => {
    const me = {
      id: 'u1',
      name: 'Alex',
      email: 'alex@example.com',
      initials: 'A',
      is_admin: true,
      signed_in_with: null,
      email_confirmation: null,
    };
    const fetchFn = vi.fn().mockResolvedValue(Response.json(me));
    const api = new Api('https://rahvo.app', fetchFn);
    await expect(api.signIn({ email: 'alex@example.com', password: 'pw' })).resolves.toEqual(me);
    expect(fetchFn).toHaveBeenCalledWith('https://rahvo.app/api/session', {
      method: 'POST',
      credentials: 'include',
      headers: { Accept: 'application/json', 'Content-Type': 'application/json' },
      body: JSON.stringify({ email: 'alex@example.com', password: 'pw' }),
    });
  });

  it('turns an error body into its code, and Retry-After into seconds', async () => {
    const fetchFn = vi
      .fn()
      .mockResolvedValue(
        Response.json(
          { error: { code: 'too_many_attempts', message: 'Too many tries' } },
          { status: 429, headers: { 'Retry-After': '8' } },
        ),
      );
    const error = await new Api('', fetchFn)
      .signIn({ email: 'a@b.c', password: 'x' })
      .catch((e) => e);
    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({ status: 429, code: 'too_many_attempts', retryAfter: 8 });
  });

  it('keeps the status when the error is not JSON', async () => {
    const fetchFn = vi.fn().mockResolvedValue(new Response('<html>', { status: 502 }));
    await expect(new Api('', fetchFn).me()).rejects.toMatchObject({ status: 502, code: undefined });
  });

  it('has no status when the server is unreachable', async () => {
    const fetchFn = vi.fn().mockRejectedValue(new TypeError('Failed to fetch'));
    await expect(new Api('', fetchFn).setupStatus()).rejects.toMatchObject({ status: undefined });
  });

  it('in the apps, keeps the token it is handed and sends it as a bearer', async () => {
    let stored: string | null = null;
    const tokens = { get: () => stored, set: (t: string | null) => (stored = t) };
    const me = {
      id: 'u1',
      name: 'Alex',
      email: 'alex@example.com',
      initials: 'A',
      is_admin: true,
      signed_in_with: null,
      email_confirmation: null,
    };
    const fetchFn = vi
      .fn()
      .mockResolvedValueOnce(Response.json(me, { headers: { 'Rahvo-Session': 'tok-1' } }))
      .mockResolvedValueOnce(Response.json(me))
      .mockResolvedValueOnce(new Response(null, { status: 204 }));
    const api = new Api('https://rahvo.example.com', fetchFn, tokens);

    await api.signIn({ email: 'alex@example.com', password: 'pw' });
    expect(stored).toBe('tok-1');
    expect(fetchFn.mock.calls[0]?.[1]).toMatchObject({ credentials: 'omit' });

    await api.me();
    expect(fetchFn.mock.calls[1]?.[1]).toMatchObject({
      credentials: 'omit',
      headers: { Accept: 'application/json', 'Rahvo-Client': 'app', Authorization: 'Bearer tok-1' },
    });

    await api.signOut();
    expect(stored).toBeNull();
  });

  it('in the apps, forgets a token the server no longer knows', async () => {
    let stored: string | null = 'old';
    const tokens = { get: () => stored, set: (t: string | null) => (stored = t) };
    const fetchFn = vi
      .fn()
      .mockResolvedValue(
        Response.json({ error: { code: 'unauthorized', message: 'Sign in' } }, { status: 401 }),
      );
    await expect(new Api('', fetchFn, tokens).me()).rejects.toMatchObject({ status: 401 });
    expect(stored).toBeNull();
  });
});

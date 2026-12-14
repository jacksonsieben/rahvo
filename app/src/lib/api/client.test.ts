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
    const me = { id: 'u1', name: 'Alex', email: 'alex@example.com', initials: 'A', is_admin: true };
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
});

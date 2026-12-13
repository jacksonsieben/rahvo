import { render, screen, fireEvent } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import App from './App.svelte';
import { ApiError, getHealth } from './lib/api/client';

describe('App', () => {
  it('shows the API status when /health answers', async () => {
    render(App, { check: () => Promise.resolve({ status: 'ok' }) });
    expect(await screen.findByText('API: ok')).toBeInTheDocument();
  });

  it('shows the error when the API is down, and checks again on demand', async () => {
    const check = vi
      .fn()
      .mockRejectedValueOnce(new ApiError('API answered 503', 503))
      .mockResolvedValueOnce({ status: 'ok' });
    render(App, { check });
    expect(await screen.findByText('API indisponível (API answered 503)')).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: 'Verificar de novo' }));
    expect(await screen.findByText('API: ok')).toBeInTheDocument();
    expect(check).toHaveBeenCalledTimes(2);
  });
});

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

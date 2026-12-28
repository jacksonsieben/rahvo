import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { Api, ApiError, type AccessToken } from '../api/client';
import { setLocale } from '../i18n/index.svelte';
import AccessTokens from './AccessTokens.svelte';

const HELPER: AccessToken = {
  id: '00000000-0000-4000-8000-00000000000a',
  name: 'Budget helper',
  status: 'active',
  created_at: '2026-12-01T10:00:00Z',
  expires_at: '2026-12-31T10:00:00Z',
  revoked_at: null,
  last_use: { used_at: '2026-12-20T09:30:00Z', method: 'GET', path: '/api/month', refused: false },
  uses: 4,
};

const OLD: AccessToken = {
  ...HELPER,
  id: '00000000-0000-4000-8000-00000000000b',
  name: 'Old script',
  status: 'revoked',
  revoked_at: '2026-12-10T10:00:00Z',
  last_use: null,
  uses: 0,
};

/** A fake secret: invented here, of the shape the server gives. */
const SECRET = 'rahvo_pat_not-a-real-token-only-for-this-test';

function api(tokens: AccessToken[]) {
  const fake = new Api('https://rahvo.example');
  const list = vi.spyOn(fake, 'accessTokens').mockResolvedValue(tokens);
  const create = vi.spyOn(fake, 'createAccessToken').mockResolvedValue({
    token: { ...HELPER, id: 'new', name: 'Support', last_use: null, uses: 0 },
    secret: SECRET,
  });
  const revoke = vi.spyOn(fake, 'revokeAccessToken').mockResolvedValue();
  return { fake, list, create, revoke };
}

describe('access tokens', () => {
  beforeEach(() => setLocale('en'));

  it('lists the tokens with their last use, and only an active one can be revoked', async () => {
    const { fake } = api([HELPER, OLD]);
    render(AccessTokens, { open: true, api: fake });
    expect(await screen.findByText('Budget helper')).toBeTruthy();
    expect(screen.getByText(/Last used .*: GET \/api\/month/)).toBeTruthy();
    expect(screen.getByText('Never used')).toBeTruthy();
    expect(screen.getAllByRole('button', { name: 'Revoke' })).toHaveLength(1);
    expect(screen.getByText('Revoked')).toBeTruthy();
  });

  it('asks a second tap before revoking', async () => {
    const { fake, revoke, list } = api([HELPER]);
    render(AccessTokens, { open: true, api: fake });
    await fireEvent.click(await screen.findByRole('button', { name: 'Revoke' }));
    expect(revoke).not.toHaveBeenCalled();
    await fireEvent.click(screen.getByRole('button', { name: 'Revoke?' }));
    await waitFor(() => expect(revoke).toHaveBeenCalledWith(HELPER.id));
    expect(list).toHaveBeenCalledTimes(2);
  });

  it('makes a token for 30 days by default and shows its secret once', async () => {
    const { fake, create } = api([]);
    render(AccessTokens, { open: true, api: fake });
    expect(await screen.findByText('No tokens yet.')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'New token' }));
    await fireEvent.input(screen.getByLabelText(/Name/), { target: { value: 'Support' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Create token' }));
    await waitFor(() => expect(create).toHaveBeenCalledWith({ name: 'Support', days: 30 }));
    expect(await screen.findByDisplayValue(SECRET)).toBeTruthy();
    expect(screen.getByText(/won’t show it again/)).toBeTruthy();
    expect(
      screen.getByText(`curl -H "Authorization: Bearer ${SECRET}" https://rahvo.example/api/month`),
    ).toBeTruthy();

    await fireEvent.click(screen.getByRole('button', { name: 'Done' }));
    expect(screen.queryByDisplayValue(SECRET)).toBeNull();
  });

  it('says why the server refused a token', async () => {
    const { fake, create } = api([]);
    create.mockRejectedValue(
      new ApiError('A token lasts from 1 to 90 days.', 400, 'token_days_invalid'),
    );
    render(AccessTokens, { open: true, api: fake });
    await fireEvent.click(await screen.findByRole('button', { name: 'New token' }));
    await fireEvent.input(screen.getByLabelText(/Name/), { target: { value: 'Support' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Create token' }));
    expect(await screen.findByText('A token lasts from 1 to 90 days.')).toBeTruthy();
  });
});

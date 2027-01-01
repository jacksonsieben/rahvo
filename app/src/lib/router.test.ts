import { describe, expect, it } from 'vitest';
import { current, currentAccount, go, pathOf, placeOf } from './router.svelte';

describe('router', () => {
  it('maps paths to places and back', () => {
    expect(placeOf('/')).toBe('month');
    expect(placeOf('/accounts/')).toBe('accounts');
    expect(placeOf('/account')).toBe('account');
    expect(placeOf('/meal-card')).toBe('meal-card');
    expect(placeOf('/nope')).toBeNull();
    expect(placeOf('/accounts/a1')).toBe('investment');
    expect(placeOf('/accounts/a1/dividends/')).toBe('dividends');
    expect(placeOf('/accounts/a1/other')).toBeNull();
    expect(pathOf('month')).toBe('/');
    expect(pathOf('sign-up')).toBe('/sign-up');
  });

  it('knows which account the path names', () => {
    go('/accounts/a1/dividends');
    expect(currentAccount()).toBe('a1');
    go('/accounts');
    expect(currentAccount()).toBeNull();
  });

  it('moves with the history API', () => {
    go('/review');
    expect(location.pathname).toBe('/review');
    expect(current()).toBe('review');
    go('/', { replace: true });
    expect(current()).toBe('month');
  });
});

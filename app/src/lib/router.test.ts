import { describe, expect, it } from 'vitest';
import { current, go, pathOf, placeOf } from './router.svelte';

describe('router', () => {
  it('maps paths to places and back', () => {
    expect(placeOf('/')).toBe('month');
    expect(placeOf('/accounts/')).toBe('accounts');
    expect(placeOf('/account')).toBe('account');
    expect(placeOf('/nope')).toBeNull();
    expect(pathOf('month')).toBe('/');
    expect(pathOf('sign-up')).toBe('/sign-up');
  });

  it('moves with the history API', () => {
    go('/review');
    expect(location.pathname).toBe('/review');
    expect(current()).toBe('review');
    go('/', { replace: true });
    expect(current()).toBe('month');
  });
});

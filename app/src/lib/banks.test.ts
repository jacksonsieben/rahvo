import { describe, expect, it } from 'vitest';
import { BANKS, searchBanks } from './banks';

describe('searchBanks', () => {
  it('finds a bank by any part of its name, whatever the case and accents', () => {
    expect(searchBanks('').map((b) => b.name)).toEqual(['BPI', 'ActivoBank', 'Wise']);
    expect(searchBanks('  activo ').map((b) => b.name)).toEqual(['ActivoBank']);
    expect(searchBanks('WÍSE').map((b) => b.name)).toEqual(['Wise']);
    expect(searchBanks('b').map((b) => b.name)).toEqual(['BPI', 'ActivoBank']);
    expect(searchBanks('caixa')).toEqual([]);
  });

  it('does not change the list', () => {
    searchBanks('bpi');
    expect(BANKS).toHaveLength(3);
  });
});

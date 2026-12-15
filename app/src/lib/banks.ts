/**
 * The banks Rahvo connects to first (roadmap M1, spec 02). Until the API lists
 * institutions from Enable Banking (`GET /aspsps`, for the user's country), the
 * "Choose your bank" sheet shows these.
 */
export interface Bank {
  name: string;
  initials: string;
}

export const BANKS: readonly Bank[] = [
  { name: 'BPI', initials: 'BP' },
  { name: 'ActivoBank', initials: 'AB' },
  { name: 'Wise', initials: 'WI' },
];

/** Folds case and accents, so "activo" finds "ActivoBank". */
function fold(text: string): string {
  return text
    .normalize('NFD')
    .replace(/\p{Diacritic}/gu, '')
    .toLocaleLowerCase()
    .trim();
}

/** The banks whose name contains `query`. */
export function searchBanks(query: string, banks: readonly Bank[] = BANKS): Bank[] {
  const wanted = fold(query);
  return banks.filter((bank) => fold(bank.name).includes(wanted));
}

/**
 * The types an account can be given once it exists, whether a bank syncs it or
 * it is kept by hand: what money moved to and from it counts as (spec 04,
 * "Transfers"). Into savings it is saved; back out of them, taken from savings.
 */
import type { AccountKind } from './api/client';
import type { MessageKey } from './i18n/index.svelte';

export const KINDS: readonly { value: AccountKind; label: MessageKey }[] = [
  { value: 'checking', label: 'accounts.type_checking' },
  { value: 'savings', label: 'accounts.type_savings' },
  { value: 'investment', label: 'accounts.type_investment' },
  { value: 'credit_card', label: 'cards.card' },
];

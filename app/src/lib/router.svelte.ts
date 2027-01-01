import { param } from './address';

/**
 * The app's places, one per path. The server answers every HTML request with
 * the app (its SPA fallback), so these paths load directly too.
 */
export const ROUTES = {
  '/': 'month',
  '/analytics': 'analytics',
  '/transactions': 'transactions',
  '/plan': 'plan',
  '/review': 'review',
  '/accounts': 'accounts',
  '/card': 'card',
  '/meal-card': 'meal-card',
  '/settings': 'settings',
  '/categories': 'categories',
  '/category-rules': 'category-rules',
  '/unplanned': 'unplanned',
  '/account': 'account',
  '/sign-in': 'sign-in',
  '/setup': 'setup',
  '/sign-up': 'sign-up',
  '/server': 'server',
  '/privacy': 'privacy',
  '/terms': 'terms',
} as const;

type Fixed = keyof typeof ROUTES;
export type Path = Fixed | `/accounts/${string}`;
/** The two about one investment account have its id in their path. */
export type Place = (typeof ROUTES)[Fixed] | 'investment' | 'dividends';

const INVESTMENT = /^\/accounts\/([^/]+)(\/dividends)?$/;

/** The places anyone may open, signed in or not, even with the server unreachable. */
export const PUBLIC: readonly Place[] = ['privacy', 'terms'];

/** The places that need someone signed in. */
export const PRIVATE: readonly Place[] = [
  'month',
  'analytics',
  'transactions',
  'plan',
  'review',
  'accounts',
  'card',
  'meal-card',
  'investment',
  'dividends',
  'settings',
  'categories',
  'category-rules',
  'unplanned',
  'account',
];

export function placeOf(pathname: string): Place | null {
  const path = pathname.replace(/\/+$/, '') || '/';
  const investment = INVESTMENT.exec(path);
  if (investment) return investment[2] ? 'dividends' : 'investment';
  return path in ROUTES ? ROUTES[path as Fixed] : null;
}

export function pathOf(place: Place): Path {
  const entry = Object.entries(ROUTES).find(([, value]) => value === place);
  return (entry?.[0] ?? '/') as Path;
}

const state = $state({ path: location.pathname, query: location.search });

let mayLeave: () => boolean = () => true;

/** `ask` says whether the place may be left now: a form may hold what was typed. */
export function guard(ask: () => boolean): void {
  mayLeave = ask;
}

addEventListener('popstate', () => {
  const moved = location.pathname !== state.path || location.search !== state.query;
  if (moved && !mayLeave()) {
    history.pushState(null, '', state.path + state.query);
    return;
  }
  state.path = location.pathname;
  state.query = location.search;
});

/** The place on screen; an unknown path shows the month. */
export function current(): Place {
  return placeOf(state.path) ?? 'month';
}

/** What the place on screen is about, from the address: a card, its statement. */
export function query(name: string): string | null {
  return param(state.query, name);
}

/** The investment account the path names, if it names one. */
export function currentAccount(): string | null {
  return INVESTMENT.exec(state.path.replace(/\/+$/, ''))?.[1] ?? null;
}

/**
 * Goes to `path`; `replace` keeps the history entry (redirects). `query` says
 * what the place is about ("?id=…").
 */
export function go(path: Path, { replace = false, query = '' } = {}): void {
  const moves = path !== state.path || query !== state.query;
  if (!replace && moves && !mayLeave()) return;
  if (location.pathname !== path || (query && location.search !== query)) {
    if (replace) history.replaceState(null, '', path + query);
    else history.pushState(null, '', path + query);
  }
  state.path = path;
  state.query = query;
  window.scrollTo?.(0, 0);
}

/**
 * For an `<a href>`: follows the link inside the app unless the click asks for
 * a new tab or window.
 */
export function navigate(event: MouseEvent, path: Path, query = ''): void {
  if (event.defaultPrevented || event.button !== 0) return;
  if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  event.preventDefault();
  go(path, { query });
}

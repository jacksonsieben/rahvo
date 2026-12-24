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
  '/settings': 'settings',
  '/categories': 'categories',
  '/category-rules': 'category-rules',
  '/unplanned': 'unplanned',
  '/account': 'account',
  '/sign-in': 'sign-in',
  '/setup': 'setup',
  '/sign-up': 'sign-up',
  '/server': 'server',
} as const;

export type Path = keyof typeof ROUTES;
export type Place = (typeof ROUTES)[Path];

/** The places that need someone signed in. */
export const PRIVATE: readonly Place[] = [
  'month',
  'analytics',
  'transactions',
  'plan',
  'review',
  'accounts',
  'settings',
  'categories',
  'category-rules',
  'unplanned',
  'account',
];

export function placeOf(pathname: string): Place | null {
  const path = pathname.replace(/\/+$/, '') || '/';
  return path in ROUTES ? ROUTES[path as Path] : null;
}

export function pathOf(place: Place): Path {
  const entry = Object.entries(ROUTES).find(([, value]) => value === place);
  return (entry?.[0] ?? '/') as Path;
}

const state = $state<{ path: string }>({ path: location.pathname });

let mayLeave: () => boolean = () => true;

/** `ask` says whether the place may be left now: a form may hold what was typed. */
export function guard(ask: () => boolean): void {
  mayLeave = ask;
}

addEventListener('popstate', () => {
  if (location.pathname !== state.path && !mayLeave()) {
    history.pushState(null, '', state.path);
    return;
  }
  state.path = location.pathname;
});

/** The place on screen; an unknown path shows the month. */
export function current(): Place {
  return placeOf(state.path) ?? 'month';
}

/** Goes to `path`; `replace` keeps the history entry (redirects). */
export function go(path: Path, { replace = false } = {}): void {
  if (!replace && path !== state.path && !mayLeave()) return;
  if (location.pathname !== path) {
    if (replace) history.replaceState(null, '', path);
    else history.pushState(null, '', path);
  }
  state.path = path;
  window.scrollTo?.(0, 0);
}

/**
 * For an `<a href>`: follows the link inside the app unless the click asks for
 * a new tab or window.
 */
export function navigate(event: MouseEvent, path: Path): void {
  if (event.defaultPrevented || event.button !== 0) return;
  if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  event.preventDefault();
  go(path);
}

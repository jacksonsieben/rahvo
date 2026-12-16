/** Preferences kept on this device: the theme and hiding amounts. */
export type Theme = 'system' | 'light' | 'dark';

const THEME_KEY = 'rahvo-theme';
const HIDE_KEY = 'rahvo-hide-amounts';

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Private mode: the choice lasts until the page closes.
  }
}

function storedTheme(): Theme {
  const value = read(THEME_KEY);
  return value === 'light' || value === 'dark' ? value : 'system';
}

export const prefs = $state<{ theme: Theme; hideAmounts: boolean }>({
  theme: storedTheme(),
  hideAmounts: read(HIDE_KEY) === 'true',
});

/** Sets `data-theme` on `<html>`: none follows the system (`prefers-color-scheme`). */
export function applyTheme(theme: Theme = prefs.theme): void {
  if (theme === 'system') delete document.documentElement.dataset['theme'];
  else document.documentElement.dataset['theme'] = theme;
}

export function setTheme(theme: Theme): void {
  prefs.theme = theme;
  write(THEME_KEY, theme);
  applyTheme(theme);
}

export function setHideAmounts(hide: boolean): void {
  prefs.hideAmounts = hide;
  write(HIDE_KEY, String(hide));
}

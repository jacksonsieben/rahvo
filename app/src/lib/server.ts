import { invoke } from '@tauri-apps/api/core';

/**
 * Which Rahvo server the Android and desktop apps talk to. On the web the
 * server is the page's own address, so none of this applies there.
 */

/** The oldest server this app works with. */
export const MIN_SERVER_VERSION = '0.1.0';

const SERVER_KEY = 'rahvo-server';
const TOKEN_KEY = 'rahvo-token';

/** Rahvo runs as an Android or desktop app (Tauri), not as a page of its server. */
export function isApp(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

/**
 * The address as typed, made into a server URL: `https://` when no scheme is
 * given, no trailing slash, no query. `null` if it is not an http(s) address.
 */
export function normalizeServer(input: string): string | null {
  const typed = input.trim();
  if (!typed) return null;
  const withScheme = /^[a-z][a-z0-9+.-]*:\/\//i.test(typed) ? typed : `https://${typed}`;
  let url: URL;
  try {
    url = new URL(withScheme);
  } catch {
    return null;
  }
  if (url.protocol !== 'https:' && url.protocol !== 'http:') return null;
  if (!url.hostname || url.username || url.password) return null;
  return `${url.origin}${url.pathname}`.replace(/\/+$/, '');
}

/**
 * Whether `server` could not be reached because this device refuses its
 * certificate. `fetch` doesn't tell that from no answer, so the Tauri shell
 * looks; `false` when it can't tell either.
 */
export async function certificateInvalid(server: string): Promise<boolean> {
  if (!isApp() || !server.startsWith('https:')) return false;
  try {
    return await invoke<boolean>('certificate_invalid', { server });
  } catch {
    return false;
  }
}

/** The host to show for a server URL: `rahvo.example.com`. */
export function hostOf(server: string): string {
  try {
    return new URL(server).host;
  } catch {
    return server;
  }
}

/** Whether version `a` is older than `b` (`MAJOR.MINOR.PATCH`, numbers only). */
export function isOlder(a: string, b: string): boolean {
  const parts = (v: string) => v.split(/[.+-]/, 3).map((part) => Number.parseInt(part, 10) || 0);
  const [x, y] = [parts(a), parts(b)];
  for (let i = 0; i < 3; i++) {
    const [p, q] = [x[i] ?? 0, y[i] ?? 0];
    if (p !== q) return p < q;
  }
  return false;
}

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string | null): void {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    // Storage blocked: the app asks again next time.
  }
}

/** The server the app was pointed at, if any. */
export function savedServer(): string | null {
  return read(SERVER_KEY);
}

/** Keeps the server; a new one drops the session of the old one. */
export function saveServer(server: string): void {
  if (savedServer() !== server) write(TOKEN_KEY, null);
  write(SERVER_KEY, server);
}

/** Where an `Api` keeps a session token it was handed (the apps only). */
export interface TokenStore {
  get(): string | null;
  set(token: string | null): void;
}

/** The app's session token, kept on the device like the server address. */
export const savedToken: TokenStore = {
  get: () => read(TOKEN_KEY),
  set: (token) => write(TOKEN_KEY, token),
};

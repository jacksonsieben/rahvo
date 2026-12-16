import type { ErrorBody } from './generated/ErrorBody';
import type { Health } from './generated/Health';
import type { Me } from './generated/Me';
import type { PasswordChange } from './generated/PasswordChange';
import type { ProfileUpdate } from './generated/ProfileUpdate';
import type { SetupRequest } from './generated/SetupRequest';
import type { SetupStatus } from './generated/SetupStatus';
import type { SignInProvider } from './generated/SignInProvider';
import type { SignInRequest } from './generated/SignInRequest';
import type { SignUpRequest } from './generated/SignUpRequest';
import type { TokenStore } from '../server';

export type {
  Health,
  Me,
  PasswordChange,
  ProfileUpdate,
  SetupRequest,
  SetupStatus,
  SignInProvider,
  SignInRequest,
  SignUpRequest,
};

/** Base URL of the API. Empty means the page's own origin (the dev proxy). */
export const apiBaseUrl: string = (import.meta.env.VITE_API_URL ?? '').replace(/\/+$/, '');

/**
 * The API answered an error, or could not be reached (`status` and `code`
 * undefined). `code` is the stable snake_case code of the JSON error body.
 */
export class ApiError extends Error {
  constructor(
    message: string,
    readonly status?: number,
    readonly code?: string,
    /** Seconds to wait, from `Retry-After` on a 429. */
    readonly retryAfter?: number,
  ) {
    super(message);
    this.name = 'ApiError';
  }
}

/** The response header in which the API hands a session token to the apps. */
export const TOKEN_HEADER = 'rahvo-session';

/**
 * Talks to one Rahvo API. On the web the session lives in an HttpOnly cookie
 * the browser sends. The Android and desktop apps pass `tokens`: they ask for
 * the session as a token (`Rahvo-Client: app`), which the API hands them on
 * sign-in and they send back as `Authorization: Bearer`.
 */
export class Api {
  constructor(
    readonly baseUrl: string = apiBaseUrl,
    private readonly fetchFn: typeof fetch = (...args) => fetch(...args),
    private readonly tokens?: TokenStore,
  ) {}

  private async send(method: string, path: string, body?: unknown): Promise<Response> {
    const headers: Record<string, string> = { Accept: 'application/json' };
    if (body !== undefined) headers['Content-Type'] = 'application/json';
    if (this.tokens) headers['Rahvo-Client'] = 'app';
    const token = this.tokens?.get();
    if (token) headers['Authorization'] = `Bearer ${token}`;
    const init: RequestInit = {
      method,
      credentials: this.tokens ? 'omit' : 'include',
      headers,
    };
    if (body !== undefined) init.body = JSON.stringify(body);
    let response: Response;
    try {
      response = await this.fetchFn(`${this.baseUrl}${path}`, init);
    } catch (cause) {
      throw new ApiError(`API unreachable: ${String(cause)}`);
    }
    if (this.tokens) {
      const handed = response.headers.get(TOKEN_HEADER);
      if (handed) this.tokens.set(handed);
      else if (response.status === 401 && token) this.tokens.set(null);
    }
    if (!response.ok) throw await errorFrom(response);
    return response;
  }

  private async json<T>(method: string, path: string, body?: unknown): Promise<T> {
    return (await (await this.send(method, path, body)).json()) as T;
  }

  health(): Promise<Health> {
    return this.json('GET', '/health');
  }

  /** Whether the server needs its first account, and how people get in. */
  setupStatus(): Promise<SetupStatus> {
    return this.json('GET', '/api/setup');
  }

  /** Creates the first account (the admin) with the code from the server log; signs it in. */
  createFirstAccount(body: SetupRequest): Promise<Me> {
    return this.json('POST', '/api/setup', body);
  }

  signIn(body: SignInRequest): Promise<Me> {
    return this.json('POST', '/api/session', body);
  }

  /**
   * Where the browser goes to sign in with a provider: a page to open, not a
   * call. It comes back to `/`, or to `/sign-in?error=<code>&provider=<id>`.
   */
  providerUrl(provider: SignInProvider): string {
    return `${this.baseUrl}/api/oauth/${encodeURIComponent(provider.id)}/start`;
  }

  /** Creates an account and signs it in; only when the server has sign-up open. */
  signUp(body: SignUpRequest): Promise<Me> {
    return this.json('POST', '/api/sign-up', body);
  }

  async signOut(): Promise<void> {
    await this.send('DELETE', '/api/session');
    this.tokens?.set(null);
  }

  /** The signed-in user; rejects with status 401 without a session. */
  me(): Promise<Me> {
    return this.json('GET', '/api/me');
  }

  updateProfile(body: ProfileUpdate): Promise<Me> {
    return this.json('PATCH', '/api/me', body);
  }

  /** Changes the password; signs out the person's other devices, not this one. */
  async changePassword(body: PasswordChange): Promise<void> {
    await this.send('PUT', '/api/me/password', body);
  }
}

async function errorFrom(response: Response): Promise<ApiError> {
  let code: string | undefined;
  let message = `API answered ${response.status}`;
  try {
    const body = (await response.json()) as Partial<ErrorBody>;
    if (body.error) {
      code = body.error.code;
      message = body.error.message;
    }
  } catch {
    // Not JSON (a proxy's page): the status says enough.
  }
  const retry = Number(response.headers.get('Retry-After'));
  return new ApiError(
    message,
    response.status,
    code,
    Number.isFinite(retry) && retry > 0 ? retry : undefined,
  );
}

/** `GET /health`. Throws `ApiError` when the API is unreachable or answers an error. */
export async function getHealth(
  baseUrl: string = apiBaseUrl,
  fetchFn: typeof fetch = fetch,
): Promise<Health> {
  let response: Response;
  try {
    response = await fetchFn(`${baseUrl}/health`, { headers: { Accept: 'application/json' } });
  } catch (cause) {
    throw new ApiError(`API unreachable: ${String(cause)}`);
  }
  if (!response.ok) {
    throw new ApiError(`API answered ${response.status}`, response.status);
  }
  return (await response.json()) as Health;
}

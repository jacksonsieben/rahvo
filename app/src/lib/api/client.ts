import type { Health } from './generated/Health';

export type { Health };

/** Base URL of the API. Empty means the page's own origin (the dev proxy). */
export const apiBaseUrl: string = (import.meta.env.VITE_API_URL ?? '').replace(/\/+$/, '');

export class ApiError extends Error {
  constructor(
    message: string,
    readonly status?: number,
  ) {
    super(message);
    this.name = 'ApiError';
  }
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

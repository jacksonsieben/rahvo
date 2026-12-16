import { ApiError, type SignInProvider } from './api/client';
import { hasMessage, t } from './i18n/index.svelte';

/** What to tell the person when a request failed, in their language. */
export function errorText(error: unknown): string {
  if (!(error instanceof ApiError)) return t('error.generic');
  if (error.status === undefined) return t('app.unreachable');
  switch (error.code) {
    case 'sign_in_failed':
      return t('sign_in.failed');
    case 'too_many_attempts':
      return t('sign_in.wait', { seconds: error.retryAfter ?? 60 });
    case 'setup_code_wrong':
      return t('setup.code_wrong');
  }
  const key = `error.${error.code ?? ''}`;
  return hasMessage(key) ? t(key) : t('error.generic');
}

/** Why signing in with a provider led back to the sign-in screen. */
export function providerErrorText(code: string, provider: SignInProvider | undefined): string {
  const key = `error.${code}`;
  return provider && code.startsWith('oauth_') && hasMessage(key)
    ? t(key, { provider: provider.name })
    : t('error.generic');
}

import { en, type MessageKey, type Messages } from './en';
import { ptBR } from './pt-BR';

export type { MessageKey };

/** The languages Rahvo speaks, in the order the picker shows them. */
export const LOCALES = [
  { code: 'en', name: 'English' },
  { code: 'pt-BR', name: 'Português (Brasil)' },
] as const;

export type Locale = (typeof LOCALES)[number]['code'];

const MESSAGES: Record<Locale, Messages> = { en, 'pt-BR': ptBR };
const STORAGE_KEY = 'rahvo-locale';

function isLocale(value: unknown): value is Locale {
  return LOCALES.some((locale) => locale.code === value);
}

/**
 * The language for someone who has not picked one: the first of the browser's
 * languages Rahvo speaks, matching `pt-PT` to `pt-BR` and `en-GB` to `en`.
 */
export function detectLocale(preferred: readonly string[]): Locale {
  for (const tag of preferred) {
    if (isLocale(tag)) return tag;
    const base = tag.toLowerCase().split('-')[0];
    const match = LOCALES.find((locale) => locale.code.toLowerCase().split('-')[0] === base);
    if (match) return match.code;
  }
  return 'en';
}

function stored(): Locale | null {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    return isLocale(value) ? value : null;
  } catch {
    return null;
  }
}

function initial(): Locale {
  return (
    stored() ??
    detectLocale(
      typeof navigator === 'undefined' ? [] : (navigator.languages ?? [navigator.language]),
    )
  );
}

const state = $state<{ locale: Locale }>({ locale: initial() });

export function locale(): Locale {
  return state.locale;
}

/** Switches the language, remembers it on this device and updates `<html lang>`. */
export function setLocale(next: Locale): void {
  state.locale = next;
  try {
    localStorage.setItem(STORAGE_KEY, next);
  } catch {
    // Private mode: the choice lasts until the page closes.
  }
  document.documentElement.lang = next;
}

/** The message for `key` in the current language, with `{name}` filled from `values`. */
export function t(key: MessageKey, values: Record<string, string | number> = {}): string {
  const template = MESSAGES[state.locale][key];
  return template.replace(/\{(\w+)\}/g, (whole, name: string) =>
    name in values ? String(values[name]) : whole,
  );
}

/** A message with one text for 1 (`…_one`) and one for the rest (`…_other`). */
export type PluralKey = {
  [K in MessageKey]: K extends `${infer Base}_one` ? Base : never;
}[MessageKey];

/** The message for `count` things, with `{count}` filled in. */
export function tn(
  key: PluralKey,
  count: number,
  values: Record<string, string | number> = {},
): string {
  return t(`${key}_${count === 1 ? 'one' : 'other'}`, { count, ...values });
}

/** Whether `key` is a message: for turning an API error code into words. */
export function hasMessage(key: string): key is MessageKey {
  return key in en;
}

/** Every language has exactly the English keys; the tests check this. */
export const ALL_MESSAGES = MESSAGES;

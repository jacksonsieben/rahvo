/*
 * Days as the API sends them ("2026-12-27"): a day has no time nor zone, so
 * everything here works in UTC and never shifts by one.
 */
import { locale } from './i18n/index.svelte';

const DAY_MS = 86_400_000;

function utc(day: string): Date {
  return new Date(`${day}T00:00:00Z`);
}

/** The day it is for the person, where they are. */
export function isoDay(date: Date): string {
  const two = (value: number) => String(value).padStart(2, '0');
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}

export function addDays(day: string, days: number): string {
  return new Date(utc(day).getTime() + days * DAY_MS).toISOString().slice(0, 10);
}

/** Days from `from` to `to`. */
export function daysBetween(from: string, to: string): number {
  return Math.round((utc(to).getTime() - utc(from).getTime()) / DAY_MS);
}

export function dayOfMonth(day: string): number {
  return utc(day).getUTCDate();
}

/** The 1st of the month after the one `month` is in. */
export function nextMonth(month: string): string {
  const date = utc(month);
  return new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth() + 1, 1))
    .toISOString()
    .slice(0, 10);
}

/** "Dec" */
export function shortMonth(day: string): string {
  return new Intl.DateTimeFormat(locale(), { month: 'short', timeZone: 'UTC' })
    .format(utc(day))
    .replace('.', '');
}

/** "27 Dec" */
export function shortDay(day: string): string {
  return `${dayOfMonth(day)} ${shortMonth(day)}`;
}

/** "Wednesday, 16 Dec" */
export function weekDay(day: string): string {
  const name = new Intl.DateTimeFormat(locale(), { weekday: 'long', timeZone: 'UTC' });
  return `${capital(name.format(utc(day)))}, ${shortDay(day)}`;
}

/** "26–28 Dec", or "27 Nov – 26 Dec" across months. */
export function dayRange(from: string, to: string): string {
  if (from === to) return shortDay(to);
  if (from.slice(0, 7) === to.slice(0, 7)) return `${dayOfMonth(from)}–${shortDay(to)}`;
  return `${shortDay(from)} – ${shortDay(to)}`;
}

/** "December", as written inside a sentence ("dezembro"). */
export function monthName(day: string): string {
  return new Intl.DateTimeFormat(locale(), { month: 'long', timeZone: 'UTC' }).format(utc(day));
}

/** "December 2026" ("dezembro de 2026"). */
export function monthYear(day: string): string {
  return new Intl.DateTimeFormat(locale(), {
    month: 'long',
    year: 'numeric',
    timeZone: 'UTC',
  }).format(utc(day));
}

/** For the start of a sentence or a title. */
export function capital(text: string): string {
  return text.charAt(0).toLocaleUpperCase(locale()) + text.slice(1);
}

/** "2 Dec, 2 Nov and 1 Oct" */
export function listOf(items: string[]): string {
  return new Intl.ListFormat(locale(), { type: 'conjunction' }).format(items);
}

/** A day of the month in a sentence: "22nd" in English, "22" in Portuguese. */
export function ordinal(day: number): string {
  if (locale() !== 'en') return day === 1 ? '1º' : String(day);
  const suffix = { one: 'st', two: 'nd', few: 'rd', other: 'th', zero: 'th', many: 'th' };
  return day + suffix[new Intl.PluralRules('en', { type: 'ordinal' }).select(day)];
}

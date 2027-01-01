/*
 * "Repeats" in the form of a plan item: what is chosen and typed, and how it
 * becomes what the API takes.
 */
import type { PlanItemOutlook, PlanItemVersion, PlanOutlook, Repeat } from '../api/client';
import { addDays, capital, monthName } from '../dates';
import { t } from '../i18n/index.svelte';
import { amount } from '../month/text';
import { whenText } from '../rhythm';

export type RepeatChoice = 'month' | 'year' | 'months' | 'weeks' | 'about' | 'once';

export const REPEATS: readonly RepeatChoice[] = [
  'month',
  'year',
  'months',
  'weeks',
  'about',
  'once',
];

export interface RepeatDraft {
  choice: RepeatChoice;
  /** So many months or weeks; of 'about', the fewest. */
  every: string;
  /** Of 'about', the most weeks. */
  to: string;
  /** The next time; of 'about', the last. */
  on: string;
  /** A part every month. Null until it is chosen: the interval decides. */
  spread: boolean | null;
  /** What the item has, and how the form showed it: kept while that is unchanged. */
  kept: { shown: string; repeat: Repeat } | null;
}

/** As the API: from here on, a part is put aside every month by default. */
const SPREAD_FROM = { months: 3, weeks: 13 };
const MOST = { months: 120, weeks: 104 };
const YEAR = 12;
const WEEKS_A_YEAR = 52;

/** What each choice starts from. */
const TYPICAL: Record<RepeatChoice, [every: string, to: string]> = {
  month: ['', ''],
  year: ['', ''],
  months: ['3', ''],
  weeks: ['2', ''],
  about: ['6', '8'],
  once: ['', ''],
};

export function emptyRepeat(choice: RepeatChoice = 'month'): RepeatDraft {
  const [every, to] = TYPICAL[choice];
  return { choice, every, to, on: '', spread: null, kept: null };
}

/** Another interval: the date stays, unless it was the last time and is now the next. */
export function chooseRepeat(draft: RepeatDraft, choice: RepeatChoice): RepeatDraft {
  const turned = (draft.choice === 'about') !== (choice === 'about');
  return { ...emptyRepeat(choice), on: turned ? '' : draft.on, kept: draft.kept };
}

const shown = ({ choice, every, to, on }: RepeatDraft) => JSON.stringify([choice, every, to, on]);

/**
 * An item's rhythm in the form. The date is the one that matters now: the next
 * time, or the last payment for what comes about every few weeks.
 */
export function repeatDraft(
  version: PlanItemVersion | null,
  ahead: PlanItemOutlook | undefined,
): RepeatDraft {
  const repeat = version?.repeat;
  if (!repeat) return emptyRepeat();
  const next = ahead?.next?.due.on ?? repeat.on;
  const base = { ...emptyRepeat(), spread: version.spread ?? null };
  const draft = ((): RepeatDraft => {
    switch (repeat.kind) {
      case 'every_months':
        return repeat.every === YEAR
          ? { ...base, choice: 'year', on: next }
          : { ...base, choice: 'months', every: String(repeat.every), on: next };
      case 'every_weeks':
        return { ...base, choice: 'weeks', every: String(repeat.every), on: next };
      case 'about_weeks':
        return {
          ...base,
          choice: 'about',
          every: String(repeat.every),
          to: String(repeat.to),
          on: ahead?.last_paid_on ?? repeat.on,
        };
      case 'once':
        return { ...base, choice: 'once', on: repeat.on };
    }
  })();
  return { ...draft, kept: { shown: shown(draft), repeat } };
}

/** What a suggestion fills in: how the payments it was found in repeat. */
export function suggestedRepeat(repeat: Repeat | null): RepeatDraft {
  if (!repeat) return emptyRepeat();
  const { on } = repeat;
  switch (repeat.kind) {
    case 'every_months':
      return repeat.every === YEAR
        ? { ...emptyRepeat('year'), on }
        : { ...emptyRepeat('months'), every: String(repeat.every), on };
    case 'every_weeks':
      return { ...emptyRepeat('weeks'), every: String(repeat.every), on };
    case 'about_weeks':
      return { ...emptyRepeat('about'), every: String(repeat.every), to: String(repeat.to), on };
    case 'once':
      return { ...emptyRepeat('once'), on };
  }
}

function whole(text: string): number | null {
  const clean = text.trim();
  return /^\d{1,3}$/.test(clean) ? Number(clean) : null;
}

/** What is wrong with what was typed, by field. */
export function checkRepeat(draft: RepeatDraft, today: string): { every?: string; on?: string } {
  const { choice } = draft;
  if (choice === 'month') return {};
  const errors: { every?: string; on?: string } = {};
  const every = whole(draft.every);
  const to = whole(draft.to);
  if (choice === 'months' && (every === null || every < 2 || every > MOST.months))
    errors.every = t('repeat.months_wrong', { most: MOST.months });
  if (choice === 'weeks' && (every === null || every < 1 || every > MOST.weeks))
    errors.every = t('repeat.weeks_wrong', { most: MOST.weeks });
  if (
    choice === 'about' &&
    (every === null || to === null || every < 1 || to <= every || to > MOST.weeks)
  )
    errors.every = t('repeat.about_wrong', { most: MOST.weeks });
  if (!draft.on) errors.on = t('repeat.on_missing');
  else if (choice === 'about' && draft.on > today) errors.on = t('repeat.last_future');
  return errors;
}

/** What the API takes; null for every month, or while it is not all there. */
export function repeatOf(draft: RepeatDraft): Repeat | null {
  const { choice, on, kept } = draft;
  if (choice === 'month' || !on) return null;
  if (kept && kept.shown === shown(draft)) return kept.repeat;
  const every = whole(draft.every) ?? 0;
  switch (choice) {
    case 'year':
      return { kind: 'every_months', every: YEAR, on };
    case 'months':
      return { kind: 'every_months', every, on };
    case 'weeks':
      return { kind: 'every_weeks', every, on };
    case 'about':
      return { kind: 'about_weeks', every, to: whole(draft.to) ?? 0, on };
    case 'once':
      return { kind: 'once', on };
  }
}

/** Whether what it takes from a month is a choice: not for a saving nor a one-off. */
export function maySpread(draft: RepeatDraft, kind: string): boolean {
  return kind !== 'saving' && draft.choice !== 'month' && draft.choice !== 'once';
}

/** Whether a part is put aside every month, chosen or by default. */
export function spreads(draft: RepeatDraft): boolean {
  if (draft.spread !== null) return draft.spread;
  const every = whole(draft.every) ?? 0;
  if (draft.choice === 'year') return true;
  return every >= (draft.choice === 'months' ? SPREAD_FROM.months : SPREAD_FROM.weeks);
}

/** "Next: between 27 Jan and 10 Feb, counted from each payment." */
export function aboutHint(draft: RepeatDraft): string {
  const every = whole(draft.every);
  const to = whole(draft.to);
  if (!draft.on || every === null || to === null || to <= every) return t('repeat.last_hint');
  const day = (weeks: number) => {
    const on = addDays(draft.on, weeks * 7);
    return whenText({ on, until: on });
  };
  return t('repeat.about_hint', { from: day(every), to: day(to) });
}

/**
 * What each way of counting means, in this item's amounts. `fresh`: nothing was
 * put aside for it yet, so the first parts are known.
 */
export function countTexts(
  draft: RepeatDraft,
  minor: number | null,
  currency: string,
  outlook: PlanOutlook | null,
  fresh: boolean,
): { spread: string; whole: string } {
  const figure = (value: number) => amount(Math.round(value), currency);
  const inMonths = draft.choice === 'year' || draft.choice === 'months';
  const every = draft.choice === 'year' ? YEAR : (whole(draft.every) ?? 0);
  const to = draft.choice === 'about' ? (whole(draft.to) ?? 0) : every;
  if (!minor || every < 1 || to < every) return { spread: '', whole: '' };
  const times = WEEKS_A_YEAR / ((every + to) / 2);
  const share = inMonths ? minor / every : (minor * times) / YEAR;
  // Which of the months ahead the date falls in.
  const months = outlook?.months ?? [];
  const at = draft.on ? months.filter(({ start }) => start <= draft.on).length - 1 : -1;
  const known = inMonths && at >= 0 && at < months.length - 1;
  const first = minor / (at + 1);
  const month = months[at]?.month;
  return {
    spread:
      fresh && known && at > 0 && Math.round(first) !== Math.round(share)
        ? t('repeat.share_first', {
            first: figure(first),
            when: whenText({ on: draft.on, until: draft.on }),
            share: figure(share),
          })
        : t('repeat.share', { share: figure(share) }),
    whole: inMonths
      ? known && draft.choice === 'year' && month
        ? t('repeat.whole_in', { amount: figure(minor), month: capital(monthName(month)) })
        : t('repeat.whole_months', { amount: figure(minor) })
      : t('repeat.whole_weeks', { amount: figure(minor), times: Math.round(times) }),
  };
}

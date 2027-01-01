import { beforeEach, describe, expect, it } from 'vitest';
import { AHEAD, APART, REPEATS } from '../../screens/plan/fixture';
import type { PlanItemVersion } from '../api/client';
import { setLocale } from '../i18n/index.svelte';
import {
  aboutHint,
  checkRepeat,
  chooseRepeat,
  countTexts,
  emptyRepeat,
  maySpread,
  repeatDraft,
  repeatOf,
  spreads,
  type RepeatDraft,
} from './repeat';

const TODAY = '2026-12-18';
const draft = (change: Partial<RepeatDraft>): RepeatDraft => ({ ...emptyRepeat(), ...change });
const versionOf = (name: string) =>
  APART.find(({ id }) => id === name)?.versions[0] as PlanItemVersion;
const aheadOf = (name: string) => AHEAD.items.find(({ id }) => id === name);

beforeEach(() => setLocale('en'));

describe('how often an item comes', () => {
  it('becomes what the API takes', () => {
    const on = '2027-03-14';
    const of = (change: Partial<RepeatDraft>) => repeatOf(draft({ on, ...change }));
    expect(of({ choice: 'month' })).toBeNull();
    expect(of({ choice: 'year' })).toEqual({ kind: 'every_months', every: 12, on });
    expect(of({ choice: 'months', every: '3' })).toEqual({ kind: 'every_months', every: 3, on });
    expect(of({ choice: 'weeks', every: ' 2 ' })).toEqual({ kind: 'every_weeks', every: 2, on });
    expect(of({ choice: 'about', every: '6', to: '8' })).toEqual({
      kind: 'about_weeks',
      every: 6,
      to: 8,
      on,
    });
    expect(of({ choice: 'once' })).toEqual({ kind: 'once', on });
    expect(of({ choice: 'once', on: '' })).toBeNull();
  });

  it('needs a date, and numbers that make sense', () => {
    const wrong = (change: Partial<RepeatDraft>) =>
      Object.keys(checkRepeat(draft({ on: TODAY, ...change }), TODAY));
    expect(wrong({ choice: 'month', on: '' })).toEqual([]);
    expect(wrong({ choice: 'year', on: '' })).toEqual(['on']);
    for (const every of ['', '0', '1', '121', '2.5', 'two'])
      expect(wrong({ choice: 'months', every })).toEqual(['every']);
    expect(wrong({ choice: 'months', every: '2' })).toEqual([]);
    for (const every of ['', '0', '105'])
      expect(wrong({ choice: 'weeks', every })).toEqual(['every']);
    expect(wrong({ choice: 'weeks', every: '1' })).toEqual([]);
    for (const [every, to] of [
      ['6', '6'],
      ['8', '6'],
      ['6', ''],
      ['6', '105'],
    ] as const)
      expect(wrong({ choice: 'about', every, to })).toEqual(['every']);
    expect(wrong({ choice: 'about', every: '6', to: '8' })).toEqual([]);
    // The last time has happened; the next ones haven't.
    expect(wrong({ choice: 'about', every: '6', to: '8', on: '2026-12-19' })).toEqual(['on']);
    expect(wrong({ choice: 'once', on: '2026-12-19' })).toEqual([]);
  });

  it('opens with the date that matters now, and keeps what it had while unchanged', () => {
    const barber = repeatDraft(versionOf('Barber'), aheadOf('Barber'));
    // Filed in October; what counts now is the payment of December.
    expect(barber).toMatchObject({ choice: 'about', every: '6', to: '8', on: '2026-12-16' });
    expect(repeatOf(barber)).toEqual(REPEATS.barber);
    expect(repeatOf({ ...barber, to: '9' })).toEqual({
      kind: 'about_weeks',
      every: 6,
      to: 9,
      on: '2026-12-16',
    });
    const insurance = repeatDraft(versionOf('Car insurance'), aheadOf('Car insurance'));
    expect(insurance).toMatchObject({ choice: 'year', on: '2027-01-12', spread: true });
    expect(repeatDraft(versionOf('Dentist'), undefined)).toMatchObject({
      choice: 'once',
      on: '2026-12-21',
    });
    expect(repeatDraft(null, undefined)).toEqual(emptyRepeat());
  });

  it('puts a part aside from every three months on, until it is chosen', () => {
    expect(spreads(draft({ choice: 'year' }))).toBe(true);
    expect(spreads(draft({ choice: 'months', every: '3' }))).toBe(true);
    expect(spreads(draft({ choice: 'months', every: '2' }))).toBe(false);
    expect(spreads(draft({ choice: 'weeks', every: '13' }))).toBe(true);
    expect(spreads(draft({ choice: 'about', every: '6', to: '8' }))).toBe(false);
    expect(spreads(draft({ choice: 'year', spread: false }))).toBe(false);
    expect(maySpread(draft({ choice: 'year' }), 'fixed')).toBe(true);
    expect(maySpread(draft({ choice: 'year' }), 'saving')).toBe(false);
    expect(maySpread(draft({ choice: 'once' }), 'fixed')).toBe(false);
    expect(maySpread(draft({ choice: 'month' }), 'fixed')).toBe(false);
  });

  it('another interval keeps the next date, but not as the last time', () => {
    const year = draft({ choice: 'year', on: '2027-03-14', spread: false });
    expect(chooseRepeat(year, 'months')).toMatchObject({
      choice: 'months',
      every: '3',
      on: '2027-03-14',
      spread: null,
    });
    expect(chooseRepeat(year, 'about')).toMatchObject({ every: '6', to: '8', on: '' });
  });

  it('says when the next one is, and what each way of counting takes', () => {
    const about = draft({ choice: 'about', every: '6', to: '8', on: '2026-12-16' });
    expect(aboutHint(about)).toBe('Next: between 27 Jan and 10 Feb, counted from each payment.');
    const year = draft({ choice: 'year', on: '2027-03-14' });
    expect(countTexts(year, 1500, 'EUR', AHEAD, true)).toEqual({
      spread: '€3.75 a month until 14 Mar, then €1.25 a month',
      whole: '€15.00 in March, nothing the other months',
    });
    // Something may be put aside already: only the usual part is known.
    expect(countTexts(year, 1500, 'EUR', AHEAD, false).spread).toBe('About €1.25 a month');
    expect(countTexts(about, 2200, 'EUR', AHEAD, true).whole).toBe(
      '€22.00 each time, about 7 times a year',
    );
    expect(countTexts(year, null, 'EUR', AHEAD, true)).toEqual({ spread: '', whole: '' });
  });
});

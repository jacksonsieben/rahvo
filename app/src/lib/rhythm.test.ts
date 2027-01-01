import { beforeEach, describe, expect, it } from 'vitest';
import { december } from '../screens/month/fixture';
import { AHEAD, IN_DECEMBER, REPEATS } from '../screens/plan/fixture';
import type { ComingUp, MonthItem, Repeat } from './api/client';
import type { ItemRhythm } from './api/generated/ItemRhythm';
import { setLocale } from './i18n/index.svelte';
import { lineMeta } from './month/text';
import {
  comingText,
  fallingIn,
  lateText,
  maySkip,
  monthRhythm,
  nextMonthsWith,
  planRhythm,
  rhythmName,
  skipWords,
  whenText,
} from './rhythm';

const TODAY = '2026-12-18';
const named = (name: string) => IN_DECEMBER.find(({ id }) => id === name) as MonthItem;
const aheadOf = (name: string) => AHEAD.items.find(({ id }) => id === name);
const EUR = { currency: 'EUR', today: TODAY };

beforeEach(() => setLocale('en'));

describe('the words of an item that does not come every month', () => {
  it('says how often it comes', () => {
    const on = TODAY;
    const names = (
      [
        { kind: 'every_months', every: 12, on },
        { kind: 'every_months', every: 24, on },
        { kind: 'every_months', every: 3, on },
        { kind: 'every_weeks', every: 1, on },
        { kind: 'every_weeks', every: 2, on },
        { kind: 'about_weeks', every: 6, to: 8, on },
        { kind: 'once', on },
      ] satisfies Repeat[]
    ).map(rhythmName);
    expect(names).toEqual([
      'Every year',
      'Every 2 years',
      'Every 3 months',
      'Every week',
      'Every 2 weeks',
      'About every 6–8 weeks',
      'Just once',
    ]);
    setLocale('pt-BR');
    expect(rhythmName(REPEATS.barber)).toBe('Mais ou menos a cada 6–8 semanas');
  });

  it('adds the year to a date far away', () => {
    expect(whenText({ on: '2027-01-12', until: '2027-01-12' }, TODAY)).toBe('12 Jan');
    expect(whenText({ on: '2027-12-12', until: '2027-12-12' }, TODAY)).toBe('12 Dec 2027');
  });

  it('says in the plan where each stands', () => {
    const said = (name: string, repeat: Repeat, now = named(name)) =>
      planRhythm(repeat, aheadOf(name), now, EUR).join(' · ');
    expect(said('Car insurance', REPEATS.insurance)).toBe(
      'Every year · next 12 Jan · €385.00 of €420.00 put aside',
    );
    expect(said('Barber', REPEATS.barber)).toBe(
      'About every 6–8 weeks · paid 16 Dec · next 27 Jan – 10 Feb',
    );
    expect(said('Dentist', REPEATS.dentist)).toBe('Just once · 21 Dec · to come');
    expect(said('Dentist', REPEATS.dentist, { ...named('Dentist'), status: 'missing' })).toBe(
      'Just once · planned 21 Dec · not paid yet',
    );
  });

  it('says in the month what it did, whatever its status', () => {
    const month = december();
    const said = (change: Partial<MonthItem>, name = 'Dentist') =>
      monthRhythm({ ...named(name), ...change }, month, 'EUR');
    expect(said({}, 'Car insurance')).toBe('A part put aside · €385.00 of €420.00 · due 12 Jan');
    expect(said({}, 'Barber')).toBe('About every 6–8 weeks · paid 16 Dec · next 27 Jan – 10 Feb');
    expect(said({})).toBe('Just once · 21 Dec · to come');
    expect(said({ status: 'missing' })).toBe('Just once · planned 21 Dec · not paid yet');
    expect(said({ status: 'moved' })).toBe('Just once · not paid in December, still expected');
    expect(said({ status: 'skipped' })).toBe('Just once · not this time');
    expect(said({ status: 'ended' })).toMatch(/^No longer in the plan/);
  });

  it('counts the parts apart from what is paid', () => {
    const month = december();
    month.items = [...month.items, ...IN_DECEMBER];
    expect(lineMeta('fixed', month, 'EUR')).toBe(
      '2 of 4 paid · €290.00 to come · 1 part put aside',
    );
  });

  it('says what is late, and what is still reserved', () => {
    const month = december();
    expect(lateText({ ...named('Dentist'), status: 'missing' }, month, 'EUR')).toEqual({
      title: 'Dentist, planned on 21 Dec, isn’t paid yet.',
      text: 'Still reserved: €90.00.',
    });
    const barber = named('Barber');
    const rhythm = { ...(barber.rhythm as ItemRhythm), last_paid_on: '2026-10-16' };
    const late: MonthItem = { ...barber, status: 'missing', rhythm };
    expect(lateText(late, month, 'EUR')).toEqual({
      title: 'Barber: 9 weeks since the last time.',
      text: 'Usually about every 6–8 weeks. Still planned in December.',
    });
    expect(lateText(month.items[0] as MonthItem, month, 'EUR')).toBeNull();
  });

  it('says what falls next month and what is put aside for it', () => {
    const one: ComingUp = {
      id: 'Car insurance',
      type: 'fixed',
      name: 'Car insurance',
      amount_minor: 42000,
      due: { on: '2027-01-12', until: '2027-01-12' },
      put_aside_minor: 38500,
    };
    const said = (change: Partial<ComingUp>) =>
      comingText({ ...one, ...change }, december(), 'EUR');
    expect(said({})).toEqual({
      title: 'Coming up in January: Car insurance, €420.00 on 12 Jan.',
      text: '€385.00 is already put aside; January puts aside the last €35.00.',
    });
    expect(said({ put_aside_minor: 42000 }).text).toBe('All of it is already put aside.');
    expect(said({ put_aside_minor: 0 }).text).toBe(
      'Nothing is put aside for it: it counts in January.',
    );
    expect(said({ due: { on: '2027-01-12', until: '2027-01-26' } }).title).toMatch(
      /around 12–26 Jan\.$/,
    );
  });

  it('only what is expected now can be left out', () => {
    expect(maySkip(named('Dentist'))).toBe(true);
    expect(maySkip(named('Car insurance'))).toBe(false);
    expect(maySkip(named('Barber'))).toBe(false);
    expect(maySkip(undefined)).toBe(false);
    expect(skipWords(named('Dentist'), 'Dentist', 'December').label).toBe('It won’t happen');
    expect(skipWords(named('Barber'), 'Barber', 'December').label).toBe('Not this time');
    expect(skipWords(undefined, 'Phone', 'December').label).toBe('Skip this month');
  });

  it('finds the next months with something in them', () => {
    expect(fallingIn(AHEAD, 0).map(({ item, around }) => [item.name, around])).toEqual([
      ['Barber', false],
      ['Dentist', false],
    ]);
    const months = nextMonthsWith(AHEAD, 2).map(({ month, falling }) => [
      month,
      ...falling.map(({ item }) => item.name),
    ]);
    expect(months).toEqual([
      ['2027-01-01', 'Car insurance'],
      ['2027-02-01', 'Barber'],
    ]);
  });
});

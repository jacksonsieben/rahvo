import { afterEach, describe, expect, it } from 'vitest';
import { ALL_MESSAGES, detectLocale, locale, setLocale, t } from './index.svelte';

const placeholders = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

describe('messages', () => {
  const en = ALL_MESSAGES.en;

  for (const [code, messages] of Object.entries(ALL_MESSAGES)) {
    it(`${code} has every key, with the same placeholders`, () => {
      expect(Object.keys(messages).sort()).toEqual(Object.keys(en).sort());
      for (const [key, text] of Object.entries(messages)) {
        expect(text.trim(), key).not.toBe('');
        expect(placeholders(text), key).toEqual(placeholders(en[key as keyof typeof en]));
      }
    });
  }
});

describe('detectLocale', () => {
  it('takes the first language Rahvo speaks', () => {
    expect(detectLocale(['de-DE', 'pt-BR', 'en'])).toBe('pt-BR');
    expect(detectLocale(['pt-PT'])).toBe('pt-BR');
    expect(detectLocale(['en-GB'])).toBe('en');
  });

  it('falls back to English', () => {
    expect(detectLocale(['fi-FI'])).toBe('en');
    expect(detectLocale([])).toBe('en');
  });
});

describe('t', () => {
  afterEach(() => setLocale('en'));

  it('fills placeholders and follows the chosen language', () => {
    expect(t('month.steps_done', { done: 0, total: 4 })).toBe('0 of 4');
    setLocale('pt-BR');
    expect(locale()).toBe('pt-BR');
    expect(t('month.steps_done', { done: 0, total: 4 })).toBe('0 de 4');
    expect(document.documentElement.lang).toBe('pt-BR');
    expect(localStorage.getItem('rahvo-locale')).toBe('pt-BR');
  });
});

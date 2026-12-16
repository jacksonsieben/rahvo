import { describe, expect, it } from 'vitest';
import { hostOf, isOlder, normalizeServer } from './server';

describe('normalizeServer', () => {
  it.each([
    ['rahvo.example.com', 'https://rahvo.example.com'],
    ['  https://rahvo.example.com/  ', 'https://rahvo.example.com'],
    ['http://localhost:8080', 'http://localhost:8080'],
    ['HTTPS://Rahvo.Example.com/rahvo/', 'https://rahvo.example.com/rahvo'],
    ['rahvo.example.com/?x=1#top', 'https://rahvo.example.com'],
  ])('%s is %s', (typed, server) => {
    expect(normalizeServer(typed)).toBe(server);
  });

  it.each(['', '   ', 'ftp://rahvo.example.com', 'https://', 'https://alex:pw@rahvo.example.com'])(
    'refuses %j',
    (typed) => {
      expect(normalizeServer(typed)).toBeNull();
    },
  );
});

describe('versions', () => {
  it('compares major, minor and patch as numbers', () => {
    expect(isOlder('0.1.0', '0.2.0')).toBe(true);
    expect(isOlder('0.10.0', '0.9.3')).toBe(false);
    expect(isOlder('1.0.0', '1.0.0')).toBe(false);
    expect(isOlder('0.1', '0.1.1')).toBe(true);
    expect(isOlder('0.2.0-rc.1', '0.1.0')).toBe(false);
  });

  it('shows a server by its host', () => {
    expect(hostOf('https://rahvo.example.com/rahvo')).toBe('rahvo.example.com');
    expect(hostOf('http://localhost:8080')).toBe('localhost:8080');
  });
});

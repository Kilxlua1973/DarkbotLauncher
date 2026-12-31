import { describe, expect, it } from 'vitest';
import type { InstanceView } from './game';
import { arrange, byVersion, clock, formatBytes, inGroup, isDarkCraft, ownGroups, timeAgo, type Filter } from './profiles';

const p = (name: string, more: Partial<InstanceView> = {}): InstanceView => ({
  id: name,
  name,
  minecraft: '26.4.1',
  loader: 'vanilla',
  favorite: false,
  group: null,
  lastPlayedAt: null,
  playtimeSecs: 0,
  running: false,
  ...more,
});
const all: Filter = { query: '', sort: 'recent', version: '', loader: '', group: 'all' };
const names = (list: InstanceView[], f: Partial<Filter> = {}) => arrange(list, { ...all, ...f }).map((i) => i.name);

const LIST = [
  p('Zelt', { lastPlayedAt: 100, minecraft: '1.21.10', loader: 'fabric', server: 'MC.dark-bot.eu:25565' }),
  p('alt', { lastPlayedAt: 300, minecraft: '1.8.9', group: 'Bauen' }),
  p('Technik Größer', { lastPlayedAt: 200, minecraft: '1.21.9', loader: 'neo-forge', pack: { platform: 'modrinth', projectId: 'x', versionId: 'y' }, group: 'Bauen' }),
  p('Neu', { createdAt: 9 }),
  p('Lieb', { favorite: true, createdAt: 1, server: 'example.net' }),
];

describe('order', () => {
  it('sorts versions by number, newest first', () => {
    const list = ['1.8.9', '1.21', '26.4.1', '1.21.10', '1.21.9', '1.21.11', '1.20.1'];
    expect([...list].sort(byVersion)).toEqual(['26.4.1', '1.21.11', '1.21.10', '1.21.9', '1.21', '1.20.1', '1.8.9']);
  });

  it('favourites first, then as chosen', () => {
    expect(names(LIST)).toEqual(['Lieb', 'alt', 'Technik Größer', 'Zelt', 'Neu']);
    expect(names(LIST, { sort: 'name' })).toEqual(['Lieb', 'alt', 'Neu', 'Technik Größer', 'Zelt']);
    expect(names(LIST, { sort: 'version' })).toEqual(['Lieb', 'Neu', 'Zelt', 'Technik Größer', 'alt']);
  });

  it('finds every word, with or without accents', () => {
    expect(names(LIST, { query: ' grosser ' })).toEqual([]);
    expect(names(LIST, { query: 'großer tech' })).toEqual(['Technik Größer']);
    expect(names(LIST, { query: 'bauen 1.8' })).toEqual(['alt']);
    expect(names(LIST, { version: '1.21.10' })).toEqual(['Zelt']);
    expect(names(LIST, { loader: 'neo-forge', query: 'zelt' })).toEqual([]);
  });
});

describe('groups', () => {
  it('come from what the profiles really are', () => {
    const count = (group: Filter['group']) => LIST.filter((i) => inGroup(i, group)).length;
    expect([count('all'), count('darkcraft'), count('server'), count('packs'), count('own:Bauen'), count('own:x')]).toEqual([5, 1, 2, 1, 2, 0]);
    expect(ownGroups(LIST)).toEqual([{ name: 'Bauen', count: 2 }]);
  });

  it('knows our server however it is written', () => {
    for (const server of ['mc.dark-bot.eu', 'mc.dark-bot.eu.', ' MC.DARK-BOT.EU:25566']) expect(isDarkCraft({ server }), server).toBe(true);
    for (const server of [null, undefined, 'dark-bot.eu', 'mc.dark-bot.eu.example.net']) expect(isDarkCraft({ server }), String(server)).toBe(false);
  });
});

it('tells the time', () => {
  const now = new Date(2026, 11, 31, 22, 0).getTime() / 1000;
  const ago = (s: number, language = 'de') => timeAgo(now - s, now, language);
  expect(ago(20)).toBeNull();
  expect(ago(-500)).toBeNull();
  expect([ago(120), ago(2 * 3600), ago(26 * 3600), ago(3 * 86400), ago(15 * 86400), ago(40 * 86400), ago(800 * 86400)]).toEqual([
    'vor 2 Minuten',
    'vor 2 Stunden',
    'gestern',
    'vor 3 Tagen',
    'vor 2 Wochen',
    'letzten Monat',
    'vor 2 Jahren',
  ]);
  expect(ago(2 * 3600, 'en')).toBe('2 hours ago');
  // Yesterday evening is yesterday, five minutes before midnight is not.
  const morning = new Date(2026, 11, 31, 8, 0).getTime() / 1000;
  expect(timeAgo(morning - 10 * 3600, morning, 'de')).toBe('gestern');
  const night = new Date(2026, 11, 31, 0, 5).getTime() / 1000;
  expect(timeAgo(night - 600, night, 'de')).toBe('vor 10 Minuten');
  expect([clock(5), clock(768), clock(3725), clock(-3)]).toEqual(['0:05', '12:48', '1:02:05', '0:00']);
  expect([formatBytes(999, 'de'), formatBytes(1500, 'de'), formatBytes(2_500_000, 'de'), formatBytes(48_000_000_000, 'de')]).toEqual(['999 B', '2 KB', '2,5 MB', '48 GB']);
});

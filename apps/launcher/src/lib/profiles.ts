// Ordnen, suchen und gruppieren der Profile. Nur reine Funktionen.
import type { InstanceView } from './game';

/** Unser Server. Ein Klick legt das passende Profil an und startet direkt dorthin. */
export const DARKCRAFT = { name: 'DarkCraft', address: 'mc.dark-bot.eu', minecraft: '1.21.10' } as const;

const hostOf = (address: string) => address.trim().toLowerCase().replace(/:\d+$/, '').replace(/\.$/, '');
export const isDarkCraft = (p: Pick<InstanceView, 'server'>) => p.server != null && hostOf(p.server) === DARKCRAFT.address;

/** Neueste zuerst: 26.4.1, 1.21.11, 1.21.10, 1.21, 1.8.9 */
export function byVersion(a: string, b: string): number {
  const [x, y] = [a, b].map((v) => (v.match(/\d+/g) ?? []).map(Number)) as [number[], number[]];
  for (let i = 0; i < Math.max(x.length, y.length); i += 1) {
    const diff = (y[i] ?? -1) - (x[i] ?? -1);
    if (diff !== 0) return diff;
  }
  return a.localeCompare(b);
}

export const SORTS = ['recent', 'name', 'version'] as const;
export type Sort = (typeof SORTS)[number];

/** `own:<Name>` sind die eigenen Gruppen. */
export type GroupId = 'all' | 'darkcraft' | 'server' | 'packs' | `own:${string}`;
export const ownGroup = (name: string): GroupId => `own:${name}`;

export interface Filter {
  query: string;
  sort: Sort;
  /** Leer: alle. */
  version: string;
  loader: string;
  group: GroupId;
}

const plain = (s: string) => s.normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase();
const byName = (a: InstanceView, b: InstanceView) => a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: 'base' });

const ORDER: Record<Sort, (a: InstanceView, b: InstanceView) => number> = {
  // Noch nie gespielt: das neueste Profil zuerst.
  recent: (a, b) => (b.lastPlayedAt ?? 0) - (a.lastPlayedAt ?? 0) || (b.createdAt ?? 0) - (a.createdAt ?? 0),
  name: () => 0,
  version: (a, b) => byVersion(a.minecraft, b.minecraft),
};

export function inGroup(p: InstanceView, group: GroupId): boolean {
  if (group === 'all') return true;
  if (group === 'darkcraft') return isDarkCraft(p);
  if (group === 'server') return Boolean(p.server);
  if (group === 'packs') return p.pack != null;
  return p.group === group.slice('own:'.length);
}

/** Was in der Liste steht: Favoriten zuerst, darin wie gewählt sortiert. */
export function arrange(all: InstanceView[], f: Filter): InstanceView[] {
  const words = plain(f.query).split(/\s+/).filter(Boolean);
  return all
    .filter((p) => inGroup(p, f.group) && (!f.version || p.minecraft === f.version) && (!f.loader || p.loader === f.loader))
    .filter((p) => {
      const text = plain([p.name, p.minecraft, p.loader, p.group ?? ''].join(' '));
      return words.every((w) => text.includes(w));
    })
    .sort((a, b) => Number(b.favorite) - Number(a.favorite) || ORDER[f.sort](a, b) || byName(a, b));
}

/** Eigene Gruppen mit ihrer Anzahl. */
export function ownGroups(all: InstanceView[]): { name: string; count: number }[] {
  const counts = new Map<string, number>();
  for (const { group } of all) if (group) counts.set(group, (counts.get(group) ?? 0) + 1);
  return [...counts].map(([name, count]) => ({ name, count })).sort((a, b) => a.name.localeCompare(b.name));
}

const STEPS: [Intl.RelativeTimeFormatUnit, number][] = [
  ['year', 365 * 86400],
  ['month', 30 * 86400],
  ['week', 7 * 86400],
  ['day', 86400],
  ['hour', 3600],
  ['minute', 60],
];

/** „vor 2 Stunden“, „gestern“; unter einer Minute null. */
export function timeAgo(seconds: number, now: number, language: string): string | null {
  const past = now - seconds;
  if (past < 60) return null;
  const format = new Intl.RelativeTimeFormat(language, { numeric: 'auto' });
  // Gestern Abend ist „gestern“, auch wenn es erst zehn Stunden her ist.
  const day = (s: number) => {
    const d = new Date(s * 1000);
    return Math.round(new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() / 86_400_000);
  };
  const days = day(now) - day(seconds);
  if (days >= 1 && days < 7 && past >= 6 * 3600) return format.format(-days, 'day');
  const [unit, size] = STEPS.find(([, s]) => past >= s) ?? ['minute', 60];
  return format.format(-Math.floor(past / size), unit);
}

/** 12:48 oder 1:02:05 */
export function clock(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  const two = (n: number) => String(n).padStart(2, '0');
  const [h, m] = [Math.floor(s / 3600), Math.floor(s / 60) % 60];
  return h > 0 ? `${h}:${two(m)}:${two(s % 60)}` : `${m}:${two(s % 60)}`;
}

export function formatBytes(bytes: number, language: string): string {
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let n = bytes;
  let i = 0;
  while (n >= 1000 && i < units.length - 1) {
    n /= 1000;
    i += 1;
  }
  return `${n.toLocaleString(language, { maximumFractionDigits: n < 10 && i > 1 ? 1 : 0 })} ${units[i]}`;
}

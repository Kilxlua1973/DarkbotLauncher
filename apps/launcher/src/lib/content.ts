// Was in einem Profil steckt (Mods, Pakete, Welten, Bilder, Protokolle, Dateien) und die Suche bei
// Modrinth, über das Rust-Backend. Geladen wird nur dort, immer mit Prüfsumme.
import { invoke } from '@tauri-apps/api/core';
import type { CommandError } from './accounts';
import type { InstanceView } from './game';

/** Wie Rust die Arten nennt (`Kind` in dbl-content). */
export type ContentKind = 'mod' | 'resource-pack' | 'shader' | 'data-pack';
/** Dasselbe bei Modrinth; Modpacks werden ein eigenes Profil. */
export type ProjectKind = 'mod' | 'modpack' | 'resourcepack' | 'shader' | 'datapack';
export const PROJECT_OF: Record<ContentKind, ProjectKind> = { mod: 'mod', 'resource-pack': 'resourcepack', shader: 'shader', 'data-pack': 'datapack' };
export const CONTENT_OF: Record<Exclude<ProjectKind, 'modpack'>, ContentKind> = { mod: 'mod', resourcepack: 'resource-pack', shader: 'shader', datapack: 'data-pack' };

export interface Origin {
  projectId: string;
  versionId: string;
  number: string;
  kind: string;
  published: string;
  minecraft: string[];
  needs: string[];
  title: string;
  slug: string;
  iconUrl: string | null;
}

export interface ContentItem {
  file: string;
  enabled: boolean;
  isFolder: boolean;
  bytes: number;
  changed: number;
  wrongLoader: boolean;
  wrongVersion: boolean;
  id: string | null;
  name: string | null;
  version: string | null;
  description: string | null;
  authors: string[];
  loaders: string[];
  icon: string | null;
  needs: string[];
  provides: string[];
  /** null: Modrinth kennt die Datei nicht, oder es wurde noch nicht gefragt. */
  origin: Origin | null;
}

export interface MissingMod {
  id: string;
  neededBy: string[];
  /** Ist da, nur ausgeschaltet: diese Datei. */
  disabled: string | null;
}

export interface ContentView {
  items: ContentItem[];
  missing: MissingMod[];
  unknown: number;
  shaderModMissing: boolean;
  /** Mods hier brauchen einen neueren Fabric Loader, als das Profil hat. */
  loaderTooOld?: { has: string; needs: string; neededBy: string[] } | null;
}

/** Wo etwas liegt. `world` nur bei Datenpaketen. */
export interface Place {
  id: string;
  kind: ContentKind;
  world: string | null;
}

export interface Installed {
  added: string[];
  missing: string[];
  conflicts: [string, string][];
}
export interface ContentUpdate {
  file: string;
  projectId: string;
  versionId: string;
  number: string;
}

export const contentKey = (p: Place) => ['content', p.id, p.kind, p.world] as const;
export const listContent = (p: Place) => invoke<ContentView>('content_list', { ...p });
/** Fragt Modrinth nach Dateien, die noch keiner kennt. Es gehen nur Prüfsummen hin. */
export const identifyContent = (p: Place) => invoke<ContentView>('content_identify', { ...p });
export const setContentEnabled = (p: Place, file: string, on: boolean) => invoke<string>('content_set_enabled', { ...p, file, on });
export const removeContent = (p: Place, file: string) => invoke<string>('content_remove', { ...p, file });
export const restoreContent = (p: Place, key: string) => invoke<string>('content_restore', { ...p, key });
export const addContentFiles = (p: Place, paths: string[]) =>
  invoke<{ files: string[]; failed: { file: string; error: CommandError }[] }>('content_add_files', { ...p, paths });
export const addMissing = (id: string) => invoke<Installed>('content_add_missing', { id });
export const installContent = (p: Place, wanted: { project: string; version?: string }[], optional = false) =>
  invoke<Installed>('content_install', { ...p, wanted, optional });
export interface InstallTarget {
  id: string;
  /** Es ist schon drin. */
  there: boolean;
  /** Es gibt eine Fassung für Minecraft-Version und Loader des Profils. */
  fits: boolean;
}
/** Alle Profile, in die etwas von Modrinth kommen könnte. */
export const installTargets = (project: string, kind: ContentKind) => invoke<InstallTarget[]>('content_targets', { project, kind });
export const contentUpdates = (p: Place) => invoke<ContentUpdate[]>('content_updates', { ...p });

export const TAKE_PARTS = ['mods', 'config', 'resource-packs', 'shaders', 'worlds', 'settings'] as const;
export type TakePart = (typeof TAKE_PARTS)[number];
export const takeContent = (id: string, from: string, parts: TakePart[]) => invoke<{ files: number; kept: number; bytes: number }>('content_take', { id, from, parts });

export type SearchSort = 'relevance' | 'downloads' | 'follows' | 'newest' | 'updated';
export interface SearchQuery {
  kind: ProjectKind;
  text: string;
  loaders: string[];
  versions: string[];
  categories: string[];
  side: 'client' | 'server' | null;
  sort: SearchSort;
  offset: number;
  limit: number;
}
export interface SearchHit {
  projectId: string;
  slug: string;
  title: string;
  author: string;
  description: string;
  categories: string[];
  iconUrl: string | null;
  downloads: number;
  follows: number;
  updated: string;
}
export interface ProjectVersion {
  id: string;
  number: string;
  name: string;
  /** `release`, `beta` oder `alpha` */
  kind: string;
  loaders: string[];
  minecraft: string[];
  published: string;
  size: number;
}
export const searchProjects = (query: SearchQuery) => invoke<{ hits: SearchHit[]; total: number }>('mods_search', { query });
export const projectVersions = (project: string, loaders: string[], minecraft: string[]) => invoke<ProjectVersion[]>('mods_versions', { project, loaders, minecraft });
export const findProjects = (slugs: string[]) => invoke<{ projectId: string; slug: string; title: string; iconUrl: string | null }[]>('mods_projects', { slugs });
export const openProjectPage = (slug: string) => invoke<void>('mods_open_page', { slug });

/** Ist diese Datei ein Modpack? Sonst ist es ein hier exportiertes Profil. */
export const isPack = (path: string) => invoke<boolean>('pack_check', { path });
export const importPack = (path: string) => invoke<InstanceView>('pack_import', { path });
export const installPack = (project: string, version: string | null) => invoke<InstanceView>('pack_install', { project, version });

/** So heißen die Mod-Loader bei Modrinth; Quilt lädt auch Mods für Fabric. */
export function searchLoaders(kind: ProjectKind, loader: string): string[] {
  if (kind !== 'mod') return [];
  return { fabric: ['fabric'], quilt: ['quilt', 'fabric'], forge: ['forge'], 'neo-forge': ['neoforge'] }[loader] ?? [];
}

/** Kategorien, nach denen man bei Modrinth filtern kann. */
export const CATEGORIES: Record<ProjectKind, readonly string[]> = {
  mod: ['adventure', 'cursed', 'decoration', 'economy', 'equipment', 'food', 'game-mechanics', 'library', 'magic', 'management', 'minigame', 'mobs', 'optimization', 'social', 'storage', 'technology', 'transportation', 'utility', 'worldgen'],
  modpack: ['adventure', 'challenging', 'combat', 'kitchen-sink', 'lightweight', 'magic', 'multiplayer', 'optimization', 'quests', 'technology'],
  resourcepack: ['combat', 'cursed', 'decoration', 'modded', 'realistic', 'simplistic', 'themed', 'tweaks', 'utility', 'vanilla-like'],
  shader: ['cartoon', 'cursed', 'fantasy', 'realistic', 'semi-realistic', 'vanilla-like'],
  datapack: ['adventure', 'cursed', 'decoration', 'economy', 'equipment', 'food', 'game-mechanics', 'library', 'magic', 'management', 'minigame', 'mobs', 'optimization', 'social', 'storage', 'technology', 'transportation', 'utility', 'worldgen'],
};

/** Das DarkBot-Paket: freie Mods anderer Entwickler, die in jedem neuen Fabric-Profil dabei sind. Hier stehen nur
 * ihre Nummern bei Modrinth. Jeder Computer lädt sie selbst von dort, unverändert und unter ihrem eigenen Namen:
 * Simple Voice Chat darf niemand weitergeben, und 3D Skin Layers und Wavey Capes dürfen keinen geschäftlichen
 * Vorteil bringen. Bevor der Launcher Geld verdient, braucht es für diese zwei eine Erlaubnis, oder sie fliegen raus. */
export const PACK: Readonly<Record<string, string>> = {
  'fabric-api': 'P7dR8mSH',
  sodium: 'AANobbMI',
  lithium: 'gvQqBUqZ',
  'ferrite-core': 'uXXizFIs',
  immediatelyfast: '5ZwdcRci',
  modmenu: 'mOgUt4GM',
  appleskin: 'EsAfCjCV',
  shulkerboxtooltip: '2M01OLQq',
  'simple-voice-chat': '9eGKb6K1',
  '3dskinlayers': 'zV5r3pPn',
  'wavey-capes': 'kYuIpRLv',
  'cloth-config': '9s6osm5g',
  'fabric-language-kotlin': 'Ha28R6CL',
  // Braucht Mod Menu.
  'placeholder-api': 'eXts2L7r',
};
const PACK_IDS = new Set(Object.values(PACK));
export const inPack = (i: ContentItem) => i.origin != null && PACK_IDS.has(i.origin.projectId);

/** Mods, die fast jedem Profil gut tun: schneller und ruhiger, ohne das Spiel zu verändern. */
export const RECOMMENDED: Record<string, readonly string[]> = {
  fabric: Object.keys(PACK),
  quilt: ['qsl', 'sodium', 'lithium', 'ferrite-core', 'immediatelyfast', 'entityculling', 'modmenu'],
  forge: ['ferrite-core', 'entityculling', 'modernfix'],
  'neo-forge': ['sodium', 'lithium', 'ferrite-core', 'immediatelyfast', 'entityculling'],
};
export const SHADER_MOD: Record<string, string> = { fabric: 'iris', quilt: 'iris', 'neo-forge': 'iris', forge: 'oculus' };

export interface World {
  folder: string;
  name: string;
  lastPlayed: number;
  mode: 'survival' | 'creative' | 'adventure' | 'spectator' | 'hardcore' | null;
  version: string | null;
  bytes: number;
  icon: boolean;
}
export const worldsKey = (id: string) => ['worlds', id] as const;
export const listWorlds = (id: string) => invoke<World[]>('worlds_list', { id });
export const backupWorld = (id: string, folder: string) => invoke<string>('world_backup', { id, folder });
export const deleteWorld = (id: string, folder: string) => invoke<string>('world_delete', { id, folder });
export const restoreWorld = (id: string, key: string) => invoke<string>('world_restore', { id, key });

export interface Shot {
  file: string;
  taken: number;
  bytes: number;
}
export interface GalleryShot extends Shot {
  /** Das Profil, aus dem es ist. */
  id: string;
  profile: string;
}
export const shotsKey = (id: string | null) => ['shots', id] as const;
export const listShots = (id: string) => invoke<Shot[]>('shots_list', { id });
export const allShots = () => invoke<GalleryShot[]>('shots_all');
export const deleteShot = (id: string, file: string) => invoke<string>('shot_delete', { id, file });
export const restoreShot = (id: string, key: string) => invoke<string>('shot_restore', { id, key });

export interface LogFile {
  kind: 'run' | 'crash';
  file: string;
  changed: number;
  bytes: number;
}
export const logsKey = (id: string) => ['logs', id] as const;
export const listLogs = (id: string) => invoke<LogFile[]>('logs_list', { id });
export const readLog = (id: string, { kind, file }: Pick<LogFile, 'kind' | 'file'>) => invoke<string>('log_read', { id, kind, file });

export interface FileEntry {
  name: string;
  folder: boolean;
  bytes: number;
}
export const listFiles = (id: string, path: string) => invoke<FileEntry[]>('files_list', { id, path });
export const openFolder = (id: string, path: string) => invoke<void>('files_open', { id, path });

/** Ein Bild, das ausgesucht wurde, als `data:`-Adresse. */
export const readPicture = (path: string) => invoke<string>('picture_read', { path });
export const setProfilePicture = (id: string, data: string) => invoke<InstanceView>('instance_picture_set', { id, data });

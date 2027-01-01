// Eigene Capes über das Rust-Backend. Sie liegen nur auf diesem Computer, und nur der Spieler selbst
// sieht sie im Spiel (siehe capes.rs). Was dem Minecraft-Konto gehört, steht in skins.ts.
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface OwnCape {
  id: string;
  name: string;
  addedAt: number;
  /** Es hat auch Flügel für die Elytren. */
  wings: boolean;
}
export interface OwnCapes {
  /** Die neuesten zuerst. */
  capes: OwnCape[];
  /** Das angelegte. */
  worn: string | null;
  /** Kennungen, auch von Capes des Minecraft-Kontos. */
  favourites: string[];
}

export const CAPES_KEY = ['capes'] as const;
export const listCapes = () => invoke<OwnCapes>('capes_list');
/** `data`: das gezeichnete Blatt als PNG (base64). Das neue Cape steht danach ganz vorn. */
export const addCape = (name: string, data: string, wings: boolean) => invoke<OwnCapes>('cape_add', { name, data, wings });
export const wearOwnCape = (id: string | null) => invoke<OwnCapes>('own_cape_wear', { id });
export const renameCape = (id: string, name: string) => invoke<OwnCapes>('cape_rename', { id, name });
export const favourCape = (id: string, on: boolean) => invoke<OwnCapes>('cape_favourite', { id, on });
export const deleteCape = (id: string) => invoke<OwnCapes>('cape_delete', { id });
export const restoreCape = (cape: OwnCape, worn: boolean, favourite: boolean) => invoke<OwnCapes>('cape_restore', { cape, worn, favourite });
export const saveCapeTemplate = (path: string, data: string) => invoke<void>('cape_template_save', { path, data });

/** Was ein laufendes Spiel will: Es hat das Cape gewechselt, oder die Seite „Capes“ soll nach vorn. */
export async function listenCapeEvents(h: { changed: (all: OwnCapes) => void; wanted: () => void }): Promise<UnlistenFn> {
  const offs = await Promise.all([listen<OwnCapes>('capes-changed', (e) => h.changed(e.payload)), listen('capes-wanted', () => h.wanted())]);
  return () => offs.forEach((off) => off());
}

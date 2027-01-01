// Skins und die Capes des Kontos über das Rust-Backend. Die Sammlung liegt nur auf diesem Computer. Was das Konto
// trägt, steht bei Minecraft.
import { invoke } from '@tauri-apps/api/core';

export type SkinModel = 'classic' | 'slim';

export interface Cape {
  id: string;
  name: string;
  url: string;
  worn: boolean;
}
export interface Wardrobe {
  skinUrl: string | null;
  skinModel: SkinModel;
  /** Alle Capes, die dem Konto gehören. */
  capes: Cape[];
}
export interface Skin {
  id: string;
  name: string;
  model: SkinModel;
  addedAt: number;
  /** Sein Name auf dem Bilderserver von Minecraft, seit er einmal getragen wurde. */
  texture?: string;
}

export const SKINS_KEY = ['skins'] as const;
export const wardrobeKey = (account: string) => ['wardrobe', account] as const;
export const getWardrobe = (account: string) => invoke<Wardrobe>('wardrobe_get', { account });
export const wearSkin = (account: string, id: string) => invoke<Wardrobe>('skin_wear', { account, id });
/** Zurück zum normalen Aussehen von Minecraft. */
export const resetSkin = (account: string) => invoke<Wardrobe>('skin_reset', { account });
export const wearCape = (account: string, cape: string | null) => invoke<Wardrobe>('cape_wear', { account, cape });
export const listSkins = () => invoke<Skin[]>('skins_list');
export const addSkinFile = (path: string, model: SkinModel) => invoke<Skin>('skin_add_file', { path, model });
export const addWornSkin = (texture: string, name: string, model: SkinModel) => invoke<Skin>('skin_add_worn', { texture, name, model });
export const changeSkin = (id: string, change: { name?: string; model?: SkinModel }) => invoke<void>('skin_change', { id, name: change.name ?? null, model: change.model ?? null });
export const deleteSkin = (id: string) => invoke<void>('skin_delete', { id });
export const restoreSkin = (skin: Skin) => invoke<void>('skin_restore', { skin });

const TEXTURES = 'https://textures.minecraft.net/texture/';
/** Name eines Skins auf dem Bilderserver von Minecraft. */
export const textureOf = (url: string | null) => (url?.startsWith(TEXTURES) ? url.slice(TEXTURES.length) : null);

/** Schmale Arme sind drei Punkte breit: Der vierte ist dann durchsichtig. `source` als `data:`-Adresse. */
export async function modelOf(source: string): Promise<SkinModel> {
  const image = new Image();
  image.src = source;
  await image.decode();
  // Alte Skins (64 × 32) haben immer breite Arme.
  if (image.naturalWidth !== 64 || image.naturalHeight !== 64) return 'classic';
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 64;
  const ctx = canvas.getContext('2d');
  if (!ctx) return 'classic';
  ctx.drawImage(image, 0, 0);
  const { data } = ctx.getImageData(54, 20, 2, 12);
  return data.some((v, n) => n % 4 === 3 && v !== 0) ? 'classic' : 'slim';
}
